import BridgeCore
import Foundation
import Synchronization

protocol BridgeService: Sendable {
    func status() async -> BridgeStatus
    func agents() async -> AgentList
    func macAgents() async -> AgentList
    func macSeats() async -> ChannelSeats?
    func windowsSeats() async -> ChannelSeats?
    func history() async -> GameHistory
    func switchMode(to target: ModeTarget) -> AsyncStream<ModeEvent>
    func openInRex(_ agent: Agent, on computer: Computer) async -> Bool
    func backgroundSessions(on computer: Computer) async -> BackgroundSessionList
    func attachFile(for id: String) -> Result<URL, SessionAttach.Failure>
    func startSession(_ request: SessionStart, on computer: Computer) async -> Result<StartedSession, SessionError>
    func trustFile(folder: String) -> Result<URL, SessionAttach.Failure>
    func leanToolsFile() -> String?
    func startMacAgent(_ launch: MacAgentLaunch) async -> Result<MacLaunched, LaunchFailure>
    var presetStore: PresetStore { get }
    func launchedPresets() -> [String: String]
    func recordLaunch(block: String, presetID: String, alive: Set<String>)
    func parkMac(_ agents: [Agent], now: Bool) -> AsyncStream<ParkEvent>
    func parkedMac() -> Result<[ParkedAgent], ParkedStore.LoadError>
    func resumeMac(presets: [Preset]) async -> [String: LaunchFailure]

    func macPlace(agentPIDs: [Int]) async -> MacPlace
    func resolveCrossing(_ agent: Agent, seat: ChannelSeat?) async -> Result<CrossingAgent, CrossingRefusal>
    var crossingRefusal: String? { get }
    func cross(_ agent: CrossingAgent) -> CrossingHandle
    func sendBack(_ sessionID: String) -> ReturnHandle
    func arrivedCrossings() async -> [CrossingRecord]
    func recoverCrossings() async -> [String]
}

extension BridgeService {
    func presets() -> Result<[Preset], PresetStore.StoreError> {
        Result { () throws(PresetStore.StoreError) in try presetStore.load() }
    }
}

extension WindowsBridge: BridgeService {
    func history() async -> GameHistory { await gameHistory() }

    private var local: LocalAgents { LocalAgents(rexPath: config.rexPath) }

    func macAgents() async -> AgentList { await local.agents() }

    func macSeats() async -> ChannelSeats? { await LocalChannels().seats() }

    func windowsSeats() async -> ChannelSeats? {
        guard case .success(let seats) = await BackgroundSessions(device: .windows, bridge: config).seats() else { return nil }
        return ChannelSeats(seats: seats)
    }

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

    func backgroundSessions(on computer: Computer) async -> BackgroundSessionList {
        await BackgroundSessions(device: computer == .mac ? .mac : .windows, bridge: config).list()
    }

    func attachFile(for id: String) -> Result<URL, SessionAttach.Failure> {
        SessionAttach.write(claudePath: BackgroundSessionsConfig().macClaudePath, id: id)
    }

    func startSession(_ request: SessionStart, on computer: Computer) async -> Result<StartedSession, SessionError> {
        await BackgroundSessions(device: computer == .mac ? .mac : .windows, bridge: config).start(request)
    }

    func trustFile(folder: String) -> Result<URL, SessionAttach.Failure> {
        SessionLaunch.writeTrust(claudePath: BackgroundSessionsConfig().macClaudePath, folder: folder)
    }

    func leanToolsFile() -> String? {
        let file = FileManager.default.homeDirectoryForCurrentUser.appending(path: ".claude/ccd-mcp.json").path
        return FileManager.default.isReadableFile(atPath: file) ? file : nil
    }
}

final class DemoService: BridgeService {
    let state = DemoState()

    func status() async -> BridgeStatus {
        try? await Task.sleep(for: .milliseconds(300))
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
                    if step == .waitTurns, case .game(let now) = target, !now {
                        continuation.yield(.output(step, "ainda trabalhando: side-project-b1"))
                        try? await Task.sleep(for: .seconds(2))
                    }
                    if step == .resumeSessions {
                        for a in Self.sampleAgents {
                            try? await Task.sleep(for: .milliseconds(400))
                            continuation.yield(.output(step, "retomada: \(a.rexSession ?? "")-\(a.rexWindow ?? "")"))
                        }
                    }
                    try? await Task.sleep(for: .milliseconds(700))
                    if Task.isCancelled { break }
                    let state: StepState =
                        switch step {
                        case .listSessions: .done("4 rodando, 1 dormindo")
                        case .warnAgents: .skipped(ModeStep.demoNoWarning)
                        case .holdSeats: .done("5 segurados")
                        case .stopSessions: .done("4 paradas")
                        case .resumeSessions: .done("5 de 5")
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

    var presetStore: PresetStore { Self.demoPresets }
    private static let demoPresets = PresetStore(
        url: FileManager.default.temporaryDirectory
            .appending(path: "kiwibridge-demo-\(ProcessInfo.processInfo.processIdentifier)/presets.json"))

    func launchedPresets() -> [String: String] { demoLaunched.withLock { $0 } }

    func recordLaunch(block: String, presetID: String, alive: Set<String>) {}

    func openInRex(_ agent: Agent, on computer: Computer) async -> Bool { true }

    func backgroundSessions(on computer: Computer) async -> BackgroundSessionList {
        switch computer {
        case .mac: return BackgroundSessionList(device: .mac, sessions: Self.sampleMacSessions)
        case .windows:
            guard await state.wslOn else { return BackgroundSessionList(device: .windows) }
            let gone = await state.crossedPIDs
            return BackgroundSessionList(device: .windows, sessions: Self.sampleWindowsSessions.filter { !gone.contains($0.pid ?? 0) })
        }
    }

    func attachFile(for id: String) -> Result<URL, SessionAttach.Failure> { .failure(.notASession) }

    func startSession(_ request: SessionStart, on computer: Computer) async -> Result<StartedSession, SessionError> {
        try? await Task.sleep(for: .milliseconds(900))
        return .success(StartedSession(shortID: "0a1b2c3d", name: request.name))
    }

    func trustFile(folder: String) -> Result<URL, SessionAttach.Failure> { .failure(.notASession) }

    func leanToolsFile() -> String? { nil }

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
    static let sampleSeats: [ChannelSeat] = [
        ChannelSeat(
            channel: "kiwinotes", handle: "wren", folder: "/home/dev/code/kiwinotes", pid: 2101, role: "builder",
            state: .working, task: .init(id: "T12", title: "Busca nas notas"),
            link: "kiwi://open/0a1b2c3d4e5f60718293a4b5c6d7e8f9?task=T12"),
        ChannelSeat(
            channel: "kiwinotes", handle: "owl", folder: "/home/dev/code/kiwinotes", pid: 2188, role: "reviewer",
            state: .working, task: .init(id: "T14", title: "Revisão do PR #88")),
        ChannelSeat(
            channel: "kiwi-channels", handle: "finch", folder: "/home/dev/code/kiwi-channels", pid: 2290, role: "builder",
            state: .waiting, task: .init(id: "T31", title: "Exportar em PDF"),
            gate: .init(kind: "decision", ask: 57, by: "owner", text: "a decision from owner (#57)"),
            link: "kiwi://open/9f8e7d6c5b4a39281706f5e4d3c2b1a0?ask=57"),
        ChannelSeat(
            channel: "kiwi-channels", handle: "heron", folder: "/home/dev/code/kiwi-channels", pid: 2302, role: "explorer",
            state: .idle),
    ]

    static let sampleMacSessions: [BackgroundSession] = [
        BackgroundSession(
            shortID: "5af853de", name: "b2-kiwibridge", cwd: "/Users/dev/code/kiwibridge", kind: .background, state: .working, pid: 915,
            status: .busy, startedAt: Date(timeIntervalSinceNow: -22 * 60)),
        BackgroundSession(
            shortID: "72264f7c", name: "rev-kiwibridge", cwd: "/Users/dev/code/kiwibridge", kind: .background, state: .done,
            startedAt: Date(timeIntervalSinceNow: -3 * 3600)),
    ]

    static let sampleWindowsSessions: [BackgroundSession] = [
        windowsSample("4c86d518", "b1-kiwinotes", "kiwinotes", pid: 2101, state: .working, status: .busy, minutes: 48),
        windowsSample("8d1e0a27", "rev-kiwinotes", "kiwinotes", pid: 2188, state: .working, status: .busy, minutes: 35),
        windowsSample("e2674301", "b2-kiwi-channels", "kiwi-channels", pid: 2290, state: .blocked, status: .waiting, minutes: 22),
        windowsSample("b7f3c912", "exp-kiwi-channels", "kiwi-channels", pid: 2302, state: .done, status: .idle, minutes: 9),
    ]

    static func windowsSample(
        _ id: String, _ name: String, _ project: String, pid: Int, state: BackgroundSession.State, status: BackgroundSession.Status,
        minutes: Double
    ) -> BackgroundSession {
        BackgroundSession(
            shortID: id, sessionID: "\(id)-0000-4000-8000-000000000000", name: name, cwd: #"C:\Users\dev\code\"# + project,
            kind: .background, state: state, pid: pid, status: status, startedAt: Date(timeIntervalSinceNow: -minutes * 60))
    }

    static let sampleMacSeats: [ChannelSeat] = [
        ChannelSeat(
            channel: "kiwibridge", handle: "robin", folder: "/Users/dev/code/kiwibridge", pid: 801, role: "lead",
            state: .waiting, task: .init(id: "T40", title: "Ponte: travessia"),
            gate: .init(kind: "check", text: "a run, step gate ci (2m left)")),
        ChannelSeat(
            channel: "kiwibridge", handle: "swift", folder: "/Users/dev/code/kiwibridge", pid: 815, role: "releaser",
            state: .idle),
    ]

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
    var crossed: [(record: CrossingRecord, here: Agent)] = []
    var crossedPIDs: Set<Int> { Set(crossed.map(\.record.agent.pid)) }
    var crossings = 0
    func nextCrossing() -> Int { crossings += 1; return crossings }
    func arrive(_ record: CrossingRecord, here: Agent) { crossed.append((record, here)) }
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

private let demoParked = Mutex<[ParkedAgent]>([])

private let demoLaunched = Mutex<[String: String]>([:])
