import BridgeCore
import Foundation
import Synchronization

protocol BridgeService: Sendable {
    func status() async -> BridgeStatus
    func macSeats() async -> ChannelSeats?
    func windowsSeats() async -> WindowsSeatsRead
    func history() async -> GameHistory
    func switchMode(to target: ModeTarget) -> AsyncStream<ModeEvent>
    func backgroundSessions(on computer: Computer) async -> BackgroundSessionList
    func attachFile(for id: String) -> Result<URL, SessionAttach.Failure>
    func focusTerminal(pid: Int) async -> TerminalFocus.Outcome
    func startSession(_ request: SessionStart, on computer: Computer, accepting: Set<SessionLaunch.PersonStep>) async -> Result<StartedSession, SessionError>
    func endSession(_ session: BackgroundSession, on computer: Computer) async -> SessionEnd.Outcome
    func stepFile(_ step: SessionLaunch.PersonStep, folder: String) -> Result<URL, SessionAttach.Failure>
    func leanToolsFile() -> String?
    var presetStore: PresetStore { get }
    func parkMac(_ agents: [Agent], now: Bool) -> AsyncStream<ParkEvent>
    func parkedMac() -> Result<[ParkedSession], ParkedSessionsError>
    func resumeMac() async -> [String: String]

    func macPlace() async -> MacPlace
    func resolveCrossing(_ agent: Agent, seat: ChannelSeat?) async -> Result<CrossingAgent, CrossingRefusal>
    var crossingRefusal: String? { get }
    func cross(_ agent: CrossingAgent) -> CrossingHandle
    func sendBack(_ sessionID: String) -> ReturnHandle
    func arrivedCrossings() async -> [CrossingRecord]
    func recoverCrossings() async -> CrossingRecovery
    func stuckCrossings() async -> [CrossingRecord]
    func leaveOnWindows(_ sessionID: String) async -> LeftOnWindows
    var leftoversFolder: String { get }
}

struct CrossingRecovery: Sendable {
    var problems: [String]
    var stuck: [StuckCrossing]
}

extension BridgeService {
    func presets() -> Result<[Preset], PresetStore.StoreError> {
        Result { () throws(PresetStore.StoreError) in try presetStore.load() }
    }
}

extension WindowsBridge: BridgeService {
    func history() async -> GameHistory { await gameHistory() }

    func macSeats() async -> ChannelSeats? { await LocalChannels().seats() }

    func windowsSeats() async -> WindowsSeatsRead {
        .from(await BackgroundSessions(device: .windows, bridge: config).seats())
    }

    var presetStore: PresetStore { PresetStore() }

    func parkMac(_ agents: [Agent], now: Bool) -> AsyncStream<ParkEvent> {
        let parker = MacParker()
        return AsyncStream { continuation in
            let task = Task {
                _ = await parker.park(agents, now: now) { continuation.yield($0) }
                continuation.finish()
            }
            continuation.onTermination = { _ in task.cancel() }
        }
    }

    func parkedMac() -> Result<[ParkedSession], ParkedSessionsError> {
        Result { () throws(ParkedSessionsError) in try MacParker().parked() }
    }

    func resumeMac() async -> [String: String] { await MacParker().resume() }

    func backgroundSessions(on computer: Computer) async -> BackgroundSessionList {
        await BackgroundSessions(device: computer.device, bridge: config).list()
    }

    func attachFile(for id: String) -> Result<URL, SessionAttach.Failure> {
        SessionAttach.write(claudePath: BackgroundSessionsConfig().macClaudePath, id: id)
    }

    func focusTerminal(pid: Int) async -> TerminalFocus.Outcome { await TerminalFocuser().focus(pid: pid) }

    func startSession(_ request: SessionStart, on computer: Computer, accepting: Set<SessionLaunch.PersonStep>) async -> Result<StartedSession, SessionError> {
        var sessions = BackgroundSessionsConfig()
        sessions.accepts.formUnion(accepting)
        return await BackgroundSessions(device: computer.device, config: sessions, bridge: config).start(request)
    }

    func endSession(_ session: BackgroundSession, on computer: Computer) async -> SessionEnd.Outcome {
        await BackgroundSessions(device: computer.device, bridge: config).end(session)
    }

    func stepFile(_ step: SessionLaunch.PersonStep, folder: String) -> Result<URL, SessionAttach.Failure> {
        SessionLaunch.write(step, claudePath: BackgroundSessionsConfig().macClaudePath, folder: folder)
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
            return BridgeStatus(windows: .unreachable, elapsedSeconds: 4.5)
        }
        let on = await state.working
        return BridgeStatus(
            windows: .reachable,
            windowsMemory: Memory(usedBytes: on ? 9_200_000_000 : 6_100_000_000, totalBytes: 34_115_350_528),
            parked: !on,
            elapsedSeconds: 0.3)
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
                            continuation.yield(.output(step, "retomada: \(a.project)-\(a.sessionName ?? a.args)"))
                        }
                    }
                    try? await Task.sleep(for: .milliseconds(700))
                    if Task.isCancelled { break }
                    let state: StepState =
                        switch step {
                        case .listSessions: .done("4 rodando, 1 dormindo")
                        case .holdSeats: .done("5 segurados")
                        case .stopSessions: .done("4 paradas")
                        case .resumeSessions: .done("5 de 5")
                        default: .done(nil)
                        }
                    continuation.yield(.step(step, state))
                }
                let on = target == .code
                await self.state.setWorking(on)
                continuation.yield(
                    .finished(
                        ok: true,
                        message: on ? "O Windows voltou ao trabalho: agentes retomados" : "O Windows está livre · 26,6 GB livres de 31,8 GB"))
                continuation.finish()
            }
            continuation.onTermination = { _ in task.cancel() }
        }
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
                    await self.state.park(ParkedSession(sessionID: "demo-\(a.block)", name: a.sessionName, cwd: a.cwd))
                    continuation.yield(.done(a, .parked))
                }
                continuation.finish()
            }
            continuation.onTermination = { _ in task.cancel() }
        }
    }

    func parkedMac() -> Result<[ParkedSession], ParkedSessionsError> { .success(demoParked.withLock { $0 }) }

    func resumeMac() async -> [String: String] {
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

    func windowsSeats() async -> WindowsSeatsRead {
        guard Self.hasChannels, await state.working else { return .off }
        let gone = await state.crossedPIDs
        return .read(ChannelSeats(seats: Self.sampleSeats.filter { !gone.contains($0.pid ?? 0) }))
    }

    var presetStore: PresetStore { Self.demoPresets }
    private static let demoPresets = PresetStore(
        url: FileManager.default.temporaryDirectory
            .appending(path: "kiwibridge-demo-\(ProcessInfo.processInfo.processIdentifier)/presets.json"))

    func backgroundSessions(on computer: Computer) async -> BackgroundSessionList {
        switch computer {
        case .mac:
            let parked = Set(await state.parked.map(\.sessionID))
            let here = Self.sampleMacSessions + (await state.crossed).map(\.here).map(Self.macSession)
            let ended = await state.ended
            return BackgroundSessionList(
                device: .mac,
                sessions: here.filter { !parked.contains("demo-\(Agent.macSessionPrefix)\($0.shortID ?? "")") && !ended.contains($0.rowID) })
        case .windows:
            guard await state.working else { return BackgroundSessionList(device: .windows) }
            let gone = await state.crossedPIDs
            let ended = await state.ended
            return BackgroundSessionList(
                device: .windows, sessions: Self.sampleWindowsSessions.filter { !gone.contains($0.pid ?? 0) && !ended.contains($0.rowID) })
        }
    }

    func attachFile(for id: String) -> Result<URL, SessionAttach.Failure> { .failure(.notASession) }
    func focusTerminal(pid: Int) async -> TerminalFocus.Outcome { .invalid }

    func startSession(_ request: SessionStart, on computer: Computer, accepting: Set<SessionLaunch.PersonStep>) async -> Result<StartedSession, SessionError> {
        try? await Task.sleep(for: .milliseconds(900))
        return .success(StartedSession(shortID: "0a1b2c3d", name: request.name))
    }

    func endSession(_ session: BackgroundSession, on computer: Computer) async -> SessionEnd.Outcome {
        try? await Task.sleep(for: .milliseconds(600))
        await state.end(session.rowID)
        return .removed
    }

    func stepFile(_ step: SessionLaunch.PersonStep, folder: String) -> Result<URL, SessionAttach.Failure> { .failure(.notASession) }

    func leanToolsFile() -> String? { nil }

    func history() async -> GameHistory {
        let now = Date()
        func ago(_ hours: Double) -> Date { now.addingTimeInterval(-hours * 3600) }
        func gm(_ i: Int, _ state: ReturnState) -> GameModeAgent {
            var a = Self.sampleAgents[i]
            a.runningSeconds = nil
            return GameModeAgent(agent: a, state: state)
        }
        let on = await state.working
        var sessions = [
            GameModeSession(id: "3", startedAt: ago(21.5), endedAt: ago(14), agents: [gm(0, .returned), gm(1, .returned), gm(2, .returned), gm(3, .notSeen)]),
            GameModeSession(id: "2", startedAt: ago(46), endedAt: ago(40), agents: [gm(0, .returned), gm(1, .returned)]),
            GameModeSession(id: "1", startedAt: ago(70), endedAt: ago(69), agents: []),
        ]
        if !on {
            sessions.insert(GameModeSession(id: "4", startedAt: ago(0.01), endedAt: nil, agents: (0..<4).map { gm($0, .pending) }), at: 0)
        }
        return GameHistory(sessions: sessions)
    }

    static let sampleAgents: [Agent] = [
        Agent(
            pid: 2101, block: "block:a1", claudeSessionID: "7f3c…b1", cwd: "/home/dev/code/kiwinotes", args: "b1",
            source: "startup", runningSeconds: 42 * 60, sessionName: "b1"),
        Agent(
            pid: 2188, block: "block:a2", claudeSessionID: "91aa…rv", cwd: "/home/dev/code/kiwinotes", args: "rev",
            source: "resume", runningSeconds: 18 * 60, sessionName: "rev"),
        Agent(
            pid: 2290, block: "block:a3", claudeSessionID: "c02e…b1", cwd: "/home/dev/code/kiwi-channels", args: "b1",
            source: "startup", runningSeconds: 65 * 60, sessionName: "b1"),
        Agent(
            pid: 2302, block: "block:a4", claudeSessionID: "5d17…ex", cwd: "/home/dev/code/kiwi-channels", args: "exp",
            source: "startup", runningSeconds: 61 * 60, sessionName: "exp"),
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
        macSample("1d0e5a80", "lead-kiwibridge", pid: 801, state: .blocked, status: .waiting, minutes: 192),
        macSample("6b2f9c41", "rel-kiwibridge", pid: 815, state: .done, status: .idle, minutes: 47),
        macSample("72264f7c", "rev-kiwibridge", pid: nil, state: .done, status: nil, minutes: 180),
        BackgroundSession(
            shortID: "9a3e7b12", sessionID: "9a3e7b12-0000-4000-8000-000000000000", name: "b1-kiwibridge", cwd: "/Users/dev/code/kiwibridge",
            kind: .interactive, state: .working, pid: 822, status: .busy, startedAt: Date(timeIntervalSinceNow: -95 * 60)),
        BackgroundSession(
            shortID: "3c5d8e21", sessionID: "3c5d8e21-0000-4000-8000-000000000000", name: "exp-kiwibridge", cwd: "/Users/dev/code/kiwibridge",
            kind: .interactive, state: .done, pid: 836, status: .idle, startedAt: Date(timeIntervalSinceNow: -40 * 60)),
    ]

    static func macSample(
        _ id: String, _ name: String, pid: Int?, state: BackgroundSession.State, status: BackgroundSession.Status?, minutes: Double
    ) -> BackgroundSession {
        BackgroundSession(
            shortID: id, sessionID: "\(id)-0000-4000-8000-000000000000", name: name, cwd: "/Users/dev/code/kiwibridge",
            kind: .background, state: state, pid: pid, status: status, startedAt: Date(timeIntervalSinceNow: -minutes * 60))
    }

    static func macSession(_ agent: Agent) -> BackgroundSession {
        BackgroundSession(
            shortID: String(agent.claudeSessionID.prefix(8)), sessionID: agent.claudeSessionID, name: agent.sessionName ?? agent.name,
            cwd: agent.cwd, kind: .background, state: .working, pid: agent.pid, status: .busy, startedAt: Date())
    }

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
        ChannelSeat(
            channel: "kiwibridge", handle: "otter", folder: "/Users/dev/code/kiwibridge", pid: 822, role: "builder",
            state: .working, task: .init(id: "T41", title: "Agentes: sessões do Mac")),
    ]
}

actor DemoState {
    var working = true
    var crossed: [(record: CrossingRecord, here: Agent)] = []
    var crossedPIDs: Set<Int> { Set(crossed.map(\.record.agent.pid)) }
    var crossings = 0
    var ended: Set<String> = []
    var leftStuck = false
    func end(_ rowID: String) { ended.insert(rowID) }
    func leaveStuck() { leftStuck = true }
    func nextCrossing() -> Int { crossings += 1; return crossings }
    func arrive(_ record: CrossingRecord, here: Agent) { crossed.append((record, here)) }
    func leave(_ sessionID: String) -> CrossingRecord? {
        guard let i = crossed.firstIndex(where: { $0.record.agent.sessionID == sessionID }) else { return nil }
        return crossed.remove(at: i).record
    }
    func setWorking(_ on: Bool) { working = on }
    var parked: [ParkedSession] { demoParked.withLock { $0 } }
    func park(_ session: ParkedSession) { demoParked.withLock { $0.append(session) } }
    func unparkAll() { demoParked.withLock { $0 = [] } }
}

private let demoParked = Mutex<[ParkedSession]>([])
