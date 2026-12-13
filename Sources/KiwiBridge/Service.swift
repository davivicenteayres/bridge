import BridgeCore
import Foundation
import Synchronization

/// What the screens need from the Windows. The live one is `WindowsBridge`; the demo one fakes it,
/// for screenshots and for working on the design while the Windows is in game mode.
protocol BridgeService: Sendable {
    func status() async -> BridgeStatus
    func agents() async -> AgentList
    /// The agents running on this Mac.
    func macAgents() async -> AgentList
    /// Who each agent is in Kiwi Channels and what it's doing. Nil without Channels on that computer.
    func macSeats() async -> ChannelSeats?
    func windowsSeats() async -> ChannelSeats?
    func history() async -> GameHistory
    func switchMode(to target: ModeTarget) -> AsyncStream<ModeEvent>
    func openInRex(_ agent: Agent, on computer: Computer) async -> Bool
    /// "+ Agente" on this Mac: a preset in a new Rex tab (or Terminal).
    func startMacAgent(_ launch: MacAgentLaunch) async -> Result<MacLaunched, LaunchFailure>
    /// Where the presets live: `presets.json` on this Mac, or the demo's temporary copy. The Presets
    /// tab edits it and "+ Agente" picks from it, so both always see the same list.
    var presetStore: PresetStore { get }
    /// Rex pane → preset id, for the agents the Bridge started here.
    func launchedPresets() -> [String: String]
    func recordLaunch(block: String, presetID: String, alive: Set<String>)
    /// "Desligar tudo" on this Mac: parks these agents at a safe point (`MacParker`).
    func parkMac(_ agents: [Agent], now: Bool) -> AsyncStream<ParkEvent>
    /// The agents parked on this Mac, waiting for "Retomar".
    func parkedMac() -> Result<[ParkedAgent], ParkedStore.LoadError>
    /// Brings the parked agents back with `--resume`. What failed, by Claude session.
    func resumeMac(presets: [Preset]) async -> [String: LaunchFailure]

    // The Ponte (T1037): see PonteService.swift.

    /// This Mac as a place for agents: charger, lid and how many more fit.
    func macPlace(agentPIDs: [Int]) async -> MacPlace
    /// What the engine needs to move this Windows agent here, or why it can't move. Reads only.
    func resolveCrossing(_ agent: Agent, seat: ChannelSeat?) async -> Result<CrossingAgent, CrossingRefusal>
    /// Why agents can't move now (the live switch of Ajustes is off), or nil when they can.
    var crossingRefusal: String? { get }
    /// Moves one agent here. The events end with `.arrived` or `.returned`.
    func cross(_ agent: CrossingAgent) -> CrossingHandle
    /// Sends back to the Windows an agent that came from there (by its Claude session). The events
    /// end with `.back` or `.stayed`.
    func sendBack(_ sessionID: String) -> ReturnHandle
    /// The agents that came from the Windows and run here now.
    func arrivedCrossings() async -> [CrossingRecord]
    /// On launch: undoes the crossings the app left halfway. Returns what a person has to look at.
    func recoverCrossings() async -> [String]
}

extension BridgeService {
    /// The presets to pick from.
    func presets() -> Result<[Preset], PresetStore.StoreError> {
        Result { () throws(PresetStore.StoreError) in try presetStore.load() }
    }
}

extension WindowsBridge: BridgeService {
    func history() async -> GameHistory { await gameHistory() }

    private var local: LocalAgents { LocalAgents(rexPath: config.rexPath) }

    func macAgents() async -> AgentList { await local.agents() }

    func macSeats() async -> ChannelSeats? { await LocalChannels().seats() }

    func windowsSeats() async -> ChannelSeats? { await channelSeats() }

    func startMacAgent(_ launch: MacAgentLaunch) async -> Result<MacLaunched, LaunchFailure> {
        await MacLauncher(rexPath: config.rexPath).start(launch)
    }

    var presetStore: PresetStore { PresetStore() }

    func parkMac(_ agents: [Agent], now: Bool) -> AsyncStream<ParkEvent> {
        let parker = MacParker(rexPath: config.rexPath)
        return AsyncStream { continuation in
            let task = Task {
                _ = await parker.park(agents, now: now) { continuation.yield($0) }
                continuation.finish()
            }
            continuation.onTermination = { _ in task.cancel() }
        }
    }

    func parkedMac() -> Result<[ParkedAgent], ParkedStore.LoadError> {
        Result { () throws(ParkedStore.LoadError) in try ParkedStore().load() }
    }

    func resumeMac(presets: [Preset]) async -> [String: LaunchFailure] {
        await MacParker(rexPath: config.rexPath).resume(presets: presets)
    }

    func launchedPresets() -> [String: String] { LaunchedAgentsStore().load() }

    func recordLaunch(block: String, presetID: String, alive: Set<String>) {
        LaunchedAgentsStore().record(block: block, presetID: presetID, alive: alive)
    }

    func openInRex(_ agent: Agent, on computer: Computer) async -> Bool {
        switch computer {
        case .mac: await local.openInRex(agent)
        case .windows: await openInRex(agent)
        }
    }
}

/// Fake Windows in code mode with four agents, and two more on the Mac. Switching modes plays the steps with pauses.
final class DemoService: BridgeService {
    let state = DemoState()

    func status() async -> BridgeStatus {
        try? await Task.sleep(for: .milliseconds(300))
        // `--demo-offline`: the Windows doesn't answer.
        if CommandLine.arguments.contains("--demo-offline") {
            return BridgeStatus(windows: .unreachable, wsl: .unknown, elapsedSeconds: 4.5)
        }
        let on = await state.wslOn
        return BridgeStatus(
            windows: .reachable,
            wsl: on ? .running : .stopped,
            windowsMemory: Memory(usedBytes: on ? 9_200_000_000 : 6_100_000_000, totalBytes: 34_115_350_528),
            wslMemory: on ? Memory(usedBytes: 3_330_000_000, totalBytes: 25_769_803_776) : nil,
            linuxReachable: on ? true : nil,
            elapsedSeconds: 0.3)
    }

    func agents() async -> AgentList {
        guard await state.wslOn else { return AgentList(agents: []) }
        let gone = await state.crossedPIDs
        return AgentList(agents: Self.sampleAgents.filter { !gone.contains($0.pid) })
    }

    func switchMode(to target: ModeTarget) -> AsyncStream<ModeEvent> {
        AsyncStream { continuation in
            let task = Task {
                let steps = ModeStep.plan(for: target)
                continuation.yield(.plan(steps))
                for step in steps {
                    continuation.yield(.step(step, .running))
                    if step == .stopAgents, case .game(let now) = target, !now {
                        continuation.yield(.output(step, "avisei 4 agente(s); esperando 20s…"))
                        try? await Task.sleep(for: .seconds(2))
                        continuation.yield(.output(step, "snapshot: 4 agente(s) em ~/.local/state/pc-agents/snapshot.json"))
                    }
                    if step == .restoreAgents {
                        for a in Self.sampleAgents {
                            try? await Task.sleep(for: .milliseconds(400))
                            continuation.yield(
                                .output(step, "retomado: \(a.rexSession ?? "")/\(a.rexWindow ?? "")  ccd \(a.args) --resume \(a.claudeSessionID)"))
                        }
                    }
                    try? await Task.sleep(for: .milliseconds(700))
                    if Task.isCancelled { break }
                    let state: StepState =
                        switch step {
                        case .waitLinux: .done("respondeu em 6 s")
                        case .shutdownWSL: .done("memória livre em 3 s")
                        case .connectRex: .done("Rex: Windows conectado")
                        case .disconnectRex: .done("Rex: Windows desconectado")
                        default: .done(nil)
                        }
                    continuation.yield(.step(step, state))
                }
                let on = target == .code
                await self.state.setWSL(on)
                continuation.yield(
                    .finished(
                        ok: true,
                        message: on ? "O Windows voltou ao trabalho: agentes retomados" : "O Windows está livre · 26,6 GB livres de 31,8 GB"))
                continuation.finish()
            }
            continuation.onTermination = { _ in task.cancel() }
        }
    }

    func macAgents() async -> AgentList {
        let parked = Set(await state.parked.map(\.claudeSessionID))
        let here = Self.sampleMacAgents + (await state.started) + (await state.crossed).map(\.here)
        return AgentList(agents: here.filter { !parked.contains("demo-\($0.block)") })
    }

    /// Plays a park: the first agent is idle and stops at once, the others are busy, get the warning
    /// and stop a moment later. Nothing runs.
    func parkMac(_ agents: [Agent], now: Bool) -> AsyncStream<ParkEvent> {
        AsyncStream { continuation in
            let task = Task {
                continuation.yield(.found(agents))
                if !now { for a in agents.dropFirst() { continuation.yield(.waiting(a)) } }
                for (i, a) in agents.enumerated() {
                    try? await Task.sleep(for: .milliseconds(i == 0 || now ? 500 : 1500))
                    if Task.isCancelled { break }
                    continuation.yield(.stopping(a))
                    try? await Task.sleep(for: .milliseconds(400))
                    await self.state.park(
                        ParkedAgent(
                            claudeSessionID: "demo-\(a.block)", folder: a.cwd, rexSession: a.rexSession, tab: a.rexWindow))
                    continuation.yield(.done(a, .parked))
                }
                continuation.finish()
            }
            continuation.onTermination = { _ in task.cancel() }
        }
    }

    func parkedMac() -> Result<[ParkedAgent], ParkedStore.LoadError> { .success(demoParked.withLock { $0 }) }

    func resumeMac(presets: [Preset]) async -> [String: LaunchFailure] {
        try? await Task.sleep(for: .milliseconds(1200))
        await state.unparkAll()
        return [:]
    }

    /// `--demo-no-channels` shows the app as it is on a computer without Kiwi Channels.
    static let hasChannels = !CommandLine.arguments.contains("--demo-no-channels")

    func macSeats() async -> ChannelSeats? {
        guard Self.hasChannels else { return nil }
        let gone = await state.crossedPIDs
        return ChannelSeats(seats: Self.sampleMacSeats + Self.sampleSeats.filter { gone.contains($0.pid ?? 0) })
    }

    func windowsSeats() async -> ChannelSeats? {
        guard Self.hasChannels, await state.wslOn else { return nil }
        let gone = await state.crossedPIDs
        return ChannelSeats(seats: Self.sampleSeats.filter { !gone.contains($0.pid ?? 0) })
    }

    /// Plays a start: a pause, then the agent shows up in the Mac's list. Nothing runs.
    func startMacAgent(_ launch: MacAgentLaunch) async -> Result<MacLaunched, LaunchFailure> {
        try? await Task.sleep(for: .milliseconds(900))
        let taken = (Self.sampleMacAgents + (await state.started)).compactMap(\.rexWindow)
        let tab = launch.tab ?? MacLauncher.suggestTab(for: launch.preset, taken: taken)
        let block = "block:demo-\(UUID().uuidString.prefix(6))"
        await state.add(
            Agent(
                pid: Int.random(in: 900...999), block: block, claudeSessionID: "", cwd: launch.folder, args: "",
                runningSeconds: 0, rexSessionID: "session:demo", rexSession: launch.sessionLabel,
                rexWindowID: "window:\(tab)", rexWindow: tab))
        await state.remember(block: block, presetID: launch.preset.id)
        return .success(MacLaunched(place: .rex(session: "session:demo", window: "window:\(tab)", block: block), tab: tab, shown: true))
    }

    /// The demo never touches the presets saved on this Mac: it edits a copy that lives as long as the app.
    var presetStore: PresetStore { Self.demoPresets }
    private static let demoPresets = PresetStore(
        url: FileManager.default.temporaryDirectory
            .appending(path: "kiwibridge-demo-\(ProcessInfo.processInfo.processIdentifier)/presets.json"))

    func launchedPresets() -> [String: String] { demoLaunched.withLock { $0 } }

    func recordLaunch(block: String, presetID: String, alive: Set<String>) {}

    func openInRex(_ agent: Agent, on computer: Computer) async -> Bool { true }

    func history() async -> GameHistory {
        let now = Date()
        func ago(_ hours: Double) -> Date { now.addingTimeInterval(-hours * 3600) }
        func gm(_ i: Int, _ state: ReturnState) -> GameModeAgent {
            var a = Self.sampleAgents[i]
            a.runningSeconds = nil
            return GameModeAgent(agent: a, state: state)
        }
        let on = await state.wslOn
        var sessions = [
            GameModeSession(id: "3", startedAt: ago(21.5), endedAt: ago(14), agents: [gm(0, .returned), gm(1, .returned), gm(2, .returned), gm(3, .notSeen)]),
            GameModeSession(id: "2", startedAt: ago(46), endedAt: ago(40), agents: [gm(0, .returned), gm(1, .returned)]),
            GameModeSession(id: "1", startedAt: ago(70), endedAt: ago(69), agents: []),
        ]
        if !on {
            sessions.insert(GameModeSession(id: "4", startedAt: ago(0.01), endedAt: nil, agents: (0..<4).map { gm($0, .pending) }), at: 0)
        }
        return GameHistory(sessions: sessions, fromCache: !on)
    }

    static let sampleAgents: [Agent] = [
        Agent(
            pid: 2101, block: "block:a1", claudeSessionID: "7f3c…b1", cwd: "/home/dev/code/kiwinotes", args: "b1",
            source: "startup", runningSeconds: 42 * 60, rexSessionID: "session:kn", rexSession: "kiwinotes",
            rexWindowID: "window:kn1", rexWindow: "b1"),
        Agent(
            pid: 2188, block: "block:a2", claudeSessionID: "91aa…rv", cwd: "/home/dev/code/kiwinotes", args: "rev",
            source: "resume", runningSeconds: 18 * 60, rexSessionID: "session:kn", rexSession: "kiwinotes",
            rexWindowID: "window:kn2", rexWindow: "rev"),
        Agent(
            pid: 2290, block: "block:a3", claudeSessionID: "c02e…b1", cwd: "/home/dev/code/kiwi-channels", args: "b1",
            source: "startup", runningSeconds: 65 * 60, rexSessionID: "session:kc", rexSession: "kiwi-channels",
            rexWindowID: "window:kc1", rexWindow: "b1"),
        Agent(
            pid: 2302, block: "block:a4", claudeSessionID: "5d17…ex", cwd: "/home/dev/code/kiwi-channels", args: "exp",
            source: "startup", runningSeconds: 61 * 60, rexSessionID: "session:kc", rexSession: "kiwi-channels",
            rexWindowID: "window:kc2", rexWindow: "exp"),
    ]
}

extension DemoService {
    /// What Channels says of the sample agents, by process: one of each state of the design.
    static let sampleSeats: [ChannelSeat] = [
        ChannelSeat(
            channel: "kiwinotes", handle: "wren", folder: "/home/dev/code/kiwinotes", pid: 2101, role: "builder",
            state: .working, task: .init(id: "T12", title: "Busca nas notas")),
        ChannelSeat(
            channel: "kiwinotes", handle: "owl", folder: "/home/dev/code/kiwinotes", pid: 2188, role: "reviewer",
            state: .working, task: .init(id: "T14", title: "Revisão do PR #88")),
        ChannelSeat(
            channel: "kiwi-channels", handle: "finch", folder: "/home/dev/code/kiwi-channels", pid: 2290, role: "builder",
            state: .waiting, task: .init(id: "T31", title: "Exportar em PDF"),
            gate: .init(kind: "decision", ask: 57, by: "owner", text: "a decision from owner (#57)")),
        ChannelSeat(
            channel: "kiwi-channels", handle: "heron", folder: "/home/dev/code/kiwi-channels", pid: 2302, role: "explorer",
            state: .idle),
    ]

    static let sampleMacSeats: [ChannelSeat] = [
        ChannelSeat(
            channel: "kiwibridge", handle: "robin", folder: "/Users/dev/code/kiwibridge", pid: 801, role: "lead",
            state: .waiting, task: .init(id: "T40", title: "Ponte: travessia"),
            gate: .init(kind: "check", text: "a run, step gate ci (2m left)")),
        ChannelSeat(
            channel: "kiwibridge", handle: "swift", folder: "/Users/dev/code/kiwibridge", pid: 815, role: "releaser",
            state: .idle),
    ]

    /// On the Mac the words after `ccd` and the Claude session aren't known: the tab name says the role.
    static let sampleMacAgents: [Agent] = [
        Agent(
            pid: 801, block: "block:m1", claudeSessionID: "", cwd: "/Users/dev/code/kiwibridge", args: "",
            runningSeconds: 3 * 3600 + 12 * 60, rexSessionID: "session:kb", rexSession: "Kiwi Bridge",
            rexWindowID: "window:kb1", rexWindow: "lead"),
        Agent(
            pid: 815, block: "block:m2", claudeSessionID: "", cwd: "/Users/dev/code/kiwibridge", args: "",
            runningSeconds: 47 * 60, rexSessionID: "session:kb", rexSession: "Kiwi Bridge",
            rexWindowID: "window:kb2", rexWindow: "rel"),
    ]
}

actor DemoState {
    var wslOn = true
    var started: [Agent] = []
    /// The sample agents that crossed to the Mac in this demo: the journal and the agent as it runs here.
    var crossed: [(record: CrossingRecord, here: Agent)] = []
    var crossedPIDs: Set<Int> { Set(crossed.map(\.record.agent.pid)) }
    /// How many crossings this demo started, to make the n-th one stall or fail.
    var crossings = 0
    func nextCrossing() -> Int { crossings += 1; return crossings }
    func arrive(_ record: CrossingRecord, here: Agent) { crossed.append((record, here)) }
    /// The agent goes back to the Windows' list.
    func leave(_ sessionID: String) -> CrossingRecord? {
        guard let i = crossed.firstIndex(where: { $0.record.agent.sessionID == sessionID }) else { return nil }
        return crossed.remove(at: i).record
    }
    func setWSL(_ on: Bool) { wslOn = on }
    func add(_ agent: Agent) { started.append(agent) }
    func remember(block: String, presetID: String) { demoLaunched.withLock { $0[block] = presetID } }
    var parked: [ParkedAgent] { demoParked.withLock { $0 } }
    func park(_ agent: ParkedAgent) { demoParked.withLock { $0.append(agent) } }
    func unparkAll() { demoParked.withLock { $0 = [] } }
}

/// The demo's "parked.json", in memory.
private let demoParked = Mutex<[ParkedAgent]>([])

/// The demo's "launched.json", in memory.
private let demoLaunched = Mutex<[String: String]>([:])
