import BridgeCore
import Foundation
import Synchronization

protocol BridgeService: Sendable {
    func status() async -> BridgeStatus
    func history() async -> GameHistory
    func switchMode(to target: ModeTarget) -> AsyncStream<ModeEvent>
    func backgroundSessions(on computer: Computer) async -> BackgroundSessionList
    func attachFile(for id: String) -> Result<URL, SessionAttach.Failure>
    func focusTerminal(pid: Int) async -> TerminalFocus.Outcome
    func startSession(_ request: SessionStart, on computer: Computer, accepting: Set<SessionLaunch.PersonStep>) async -> Result<StartedSession, SessionError>
    func endSession(_ session: BackgroundSession, on computer: Computer) async -> SessionEnd.Outcome
    func folderChoices(on computer: Computer, sessions: [BackgroundSession]) async -> FolderChoices
    func standardFolder(on computer: Computer) async -> Result<String, DefaultFolderProblem>
    func rememberFolder(_ folder: String, on computer: Computer)
    func send(_ text: String, to sessionID: String, on computer: Computer) async -> MessageOutcome
    func wake(_ session: BackgroundSession, on computer: Computer) async -> BackgroundSessions.Woken
    func stepFile(_ step: SessionLaunch.PersonStep, folder: String) -> Result<URL, SessionAttach.Failure>
    func leanToolsFile() -> String?
    var presetStore: PresetStore { get }
    func parkMac(_ agents: [Agent], _ rule: TurnsRule) -> AsyncStream<ParkEvent>
    func parkedMac() -> Result<[ParkedSession], ParkedSessionsError>
    func parkedWindows() async -> Result<[ParkedSession], ParkedSessionsError>
    func resumeMac() async -> [String: String]

    func macPlace() async -> MacPlace
    func resolveCrossing(_ agent: Agent) async -> Result<CrossingAgent, CrossingRefusal>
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

    var presetStore: PresetStore { PresetStore() }

    func parkMac(_ agents: [Agent], _ rule: TurnsRule) -> AsyncStream<ParkEvent> {
        let parker = MacParker()
        return AsyncStream { continuation in
            let task = Task {
                _ = await parker.park(agents, rule) { continuation.yield($0) }
                continuation.finish()
            }
            continuation.onTermination = { _ in task.cancel() }
        }
    }

    func parkedMac() -> Result<[ParkedSession], ParkedSessionsError> {
        Result { () throws(ParkedSessionsError) in try MacParker().parked() }
    }

    func parkedWindows() async -> Result<[ParkedSession], ParkedSessionsError> { await config.parkedOnWindows() }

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

    func send(_ text: String, to sessionID: String, on computer: Computer) async -> MessageOutcome {
        await BackgroundSessions(device: computer.device, bridge: config).send(text, to: sessionID)
    }

    func wake(_ session: BackgroundSession, on computer: Computer) async -> BackgroundSessions.Woken {
        await BackgroundSessions(device: computer.device, bridge: config).wake(session)
    }

    func endSession(_ session: BackgroundSession, on computer: Computer) async -> SessionEnd.Outcome {
        await BackgroundSessions(device: computer.device, bridge: config).end(session)
    }

    func folderChoices(on computer: Computer, sessions: [BackgroundSession]) async -> FolderChoices {
        let remembered = OpenedFolders().load(computer.device)
        switch computer {
        case .mac: return .onTheMac(remembered: remembered, sessions: sessions)
        case .windows: return await WindowsDefaultFolder(config: config).choices(remembered: remembered, sessions: sessions)
        }
    }

    func standardFolder(on computer: Computer) async -> Result<String, DefaultFolderProblem> {
        switch computer {
        case .mac: Result { () throws(DefaultFolderProblem) in try DefaultFolderStore().ready() }
        case .windows: await WindowsDefaultFolder(config: config).ready()
        }
    }

    func rememberFolder(_ folder: String, on computer: Computer) { OpenedFolders().remember(folder, on: computer.device) }

    func stepFile(_ step: SessionLaunch.PersonStep, folder: String) -> Result<URL, SessionAttach.Failure> {
        SessionLaunch.write(step, claudePath: BackgroundSessionsConfig().macClaudePath, folder: folder)
    }

    func leanToolsFile() -> String? {
        let file = FileManager.default.homeDirectoryForCurrentUser.appending(path: ".claude/ccd-mcp.json").path
        return FileManager.default.isReadableFile(atPath: file) ? file : nil
    }
}

final class DemoService: BridgeService {
    private let onMac: [BackgroundSession]

    private let onWindows: [BackgroundSession]
    let stops: [Int: CrossingError]
    let pace: Double

    init(
        onMac: [BackgroundSession] = DemoService.sampleMacSessions, onWindows: [BackgroundSession] = DemoService.sampleWindowsSessions,
        stops: [Int: CrossingError]? = nil, pace: Double = 1
    ) {
        self.onMac = onMac
        self.onWindows = onWindows
        self.stops = stops ?? (CommandLine.arguments.contains("--demo-fail") ? [2: Self.demoFailure] : [:])
        self.pace = pace
    }

    private static let demoFailure = CrossingError.failed(
        .bringCode, Words.DemoSays.dirtyRepo)

    let state = DemoState()

    func status() async -> BridgeStatus {
        let on = await state.working
        try? await Task.sleep(for: await state.readingTakes)
        if CommandLine.arguments.contains("--demo-offline") {
            return BridgeStatus(windows: .unreachable, elapsedSeconds: 4.5)
        }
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
                    if step == .waitTurns, target == .game(now: false) {
                        continuation.yield(.output(step, Words.DemoSays.stillWorking))
                        try? await Task.sleep(for: .seconds(2))
                        if Self.stillWorks {
                            let who = StillWorking(why: .slow, names: ["side-project-b1"], sessionIDs: ["demo"], waited: "3 min")
                            continuation.yield(.step(step, .skipped(Words.DemoSays.nobodyStopped)))
                            continuation.yield(.stillWorking(who))
                            continuation.yield(.finished(ok: false, message: who.words(on: .windows)))
                            continuation.finish()
                            return
                        }
                    }
                    if step == .resumeSessions {
                        for a in Self.sampleAgents {
                            try? await Task.sleep(for: .milliseconds(400))
                            continuation.yield(.output(step, Words.ModeRun.resumed(agent: a.sessionName ?? a.name)))
                        }
                    }
                    try? await Task.sleep(for: .milliseconds(700))
                    if Task.isCancelled { break }
                    let state: StepState =
                        switch step {
                        case .listSessions: .done(Words.ModeRun.counts(running: "4", sleeping: "1"))
                        case .stopSessions: .done(Words.ModeRun.stopped(total: "4"))
                        case .resumeSessions: .done(Words.ModeRun.of(back: "5", total: "5"))
                        default: .done(nil)
                        }
                    continuation.yield(.step(step, state))
                }
                let on = target == .code
                await self.state.setWorking(on)
                continuation.yield(
                    .finished(
                        ok: true,
                        message: on ? Words.DemoSays.back : Words.DemoSays.free))
                continuation.finish()
            }
            continuation.onTermination = { _ in task.cancel() }
        }
    }

    private static let stillWorks = CommandLine.arguments.contains("--demo-still-working")

    func parkMac(_ agents: [Agent], _ rule: TurnsRule) -> AsyncStream<ParkEvent> {
        let now = rule != .wait
        return AsyncStream { continuation in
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

    func parkedWindows() async -> Result<[ParkedSession], ParkedSessionsError> { .success([]) }

    func resumeMac() async -> [String: String] {
        try? await Task.sleep(for: .milliseconds(1200))
        await state.unparkAll()
        return [:]
    }

    var presetStore: PresetStore { Self.demoPresets }
    private static let demoPresets = PresetStore(
        url: FileManager.default.temporaryDirectory
            .appending(path: "kiwibridge-demo-\(ProcessInfo.processInfo.processIdentifier)/presets.json"))

    func backgroundSessions(on computer: Computer) async -> BackgroundSessionList {
        switch computer {
        case .mac:
            let parked = Set(await state.parked.map(\.sessionID))
            let here = onMac + ((await state.crossed).map(\.here) + (await state.joined)).map(Self.macSession)
            let ended = await state.ended
            return BackgroundSessionList(
                device: .mac,
                sessions: here.filter { !parked.contains("demo-\(Agent.macSessionPrefix)\($0.shortID ?? "")") && !ended.contains($0.rowID) })
        case .windows:
            guard await state.working else { return BackgroundSessionList(device: .windows) }
            let gone = await state.crossedPIDs
            let ended = await state.ended
            return BackgroundSessionList(
                device: .windows, sessions: onWindows.filter { !gone.contains($0.pid ?? 0) && !ended.contains($0.rowID) })
        }
    }

    func attachFile(for id: String) -> Result<URL, SessionAttach.Failure> { .failure(.notASession) }
    func focusTerminal(pid: Int) async -> TerminalFocus.Outcome { .invalid }

    func startSession(_ request: SessionStart, on computer: Computer, accepting: Set<SessionLaunch.PersonStep>) async -> Result<StartedSession, SessionError> {
        try? await Task.sleep(for: .milliseconds(900))
        return .success(StartedSession(shortID: "0a1b2c3d", name: request.name))
    }

    func send(_ text: String, to sessionID: String, on computer: Computer) async -> MessageOutcome {
        try? await Task.sleep(for: .seconds(1))
        return .delivered
    }

    func wake(_ session: BackgroundSession, on computer: Computer) async -> BackgroundSessions.Woken {
        try? await Task.sleep(for: .milliseconds(900))
        return .back
    }

    func endSession(_ session: BackgroundSession, on computer: Computer) async -> SessionEnd.Outcome {
        try? await Task.sleep(for: .milliseconds(600))
        await state.end(session.rowID)
        return .removed
    }

    func folderChoices(on computer: Computer, sessions: [BackgroundSession]) async -> FolderChoices {
        let device = computer.device
        let standard = Self.standard(on: device)
        return FolderChoices(standard: standard, used: OpenedFolders.offered(remembered: [], sessions: sessions, standard: standard, home: nil, on: device))
    }

    func standardFolder(on computer: Computer) async -> Result<String, DefaultFolderProblem> { .success(Self.standard(on: computer.device)) }

    func rememberFolder(_ folder: String, on computer: Computer) {}

    static func standard(on device: SessionDevice) -> String { device == .mac ? "/Users/dev/Bridge" : #"C:\Users\dev\Bridge"# }

    func stepFile(_ step: SessionLaunch.PersonStep, folder: String) -> Result<URL, SessionAttach.Failure> { .failure(.notASession) }

    func leanToolsFile() -> String? { nil }

    func history() async -> GameHistory {
        GameHistory(sessions: Self.story.freeings(now: Date()))
    }

    static let story = DemoStory.load(Bundle.main.url(forResource: DemoStory.fileName, withExtension: "json"))
        .told(by: CommandLine.arguments)

    static let sampleAgents: [Agent] = story.agents(on: .windows, now: Date())
}

extension DemoService {
    static let sampleMacSessions: [BackgroundSession] = story.sessions(on: .mac, now: Date())

    static func join(_ agent: HostAgentList.Agent, _ landing: HostLanding) {
        let here = Agent(
            pid: 5200, block: Agent.macSessionPrefix + "f11a0001", claudeSessionID: "f11a0001-0000-4000-8000-00000000c001",
            cwd: "/Users/dev/code/\(agent.project)", args: "", source: "claude --bg", runningSeconds: 0, sessionName: landing.name)
        demoJoined.withLock { $0 = [here] }
    }

    static func macSession(_ agent: Agent) -> BackgroundSession {
        BackgroundSession(
            shortID: String(agent.claudeSessionID.prefix(8)), sessionID: agent.claudeSessionID, name: agent.sessionName ?? agent.name,
            cwd: agent.cwd, kind: .background, state: .working, pid: agent.pid, status: .busy, startedAt: Date())
    }

    static let sampleWindowsSessions: [BackgroundSession] = story.sessions(on: .windows, now: Date())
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
    var readingTakes: Duration = .milliseconds(300)
    func read(in time: Duration) { readingTakes = time }
    var parked: [ParkedSession] { demoParked.withLock { $0 } }
    func park(_ session: ParkedSession) { demoParked.withLock { $0.append(session) } }
    func unparkAll() { demoParked.withLock { $0 = [] } }
    var joined: [Agent] { demoJoined.withLock { $0 } }
}

private let demoParked = Mutex<[ParkedSession]>([])
private let demoJoined = Mutex<[Agent]>([])
