import AppKit
import BridgeCore
import Foundation
import Observation

@MainActor @Observable
final class AppModel {
    let service: any BridgeService
    let isDemo: Bool
    var presetEditor = PresetEditor(presets: Preset.builtIns)

    private(set) var status: BridgeStatus?
    private(set) var macSeats: ChannelSeats?
    private(set) var windowsSeatsRead: WindowsSeatsRead = .off
    var windowsSeats: ChannelSeats? { windowsSeatsRead.seats }
    private(set) var macSessions: BackgroundSessionList?
    private(set) var windowsSessions: BackgroundSessionList?

    var macAgents: AgentList? {
        macSessions.map { list in
            AgentList(agents: SessionGroups(list.sessions, on: .mac).agents, problems: list.problem.map { [$0] } ?? [])
        }
    }

    var macTerminalAgents: [Agent] { macSessions.map { SessionGroups($0.sessions, on: .mac).inTerminal } ?? [] }

    var windowsAgents: [Agent] {
        guard mode == .code else { return [] }
        return (windowsSessions?.sessions ?? []).compactMap { Agent(session: $0, on: .windows) }
    }
    private(set) var sessionNotice: String?
    private(set) var models = ModelList.inCode
    private(set) var terminalNotices: [String: String] = [:]
    private var sessionsRead: [Computer: Date] = [:]
    static let sessionsEvery: TimeInterval = 60
    private(set) var history: GameHistory?
    private(set) var isRefreshing = false
    var modeRun: ModeRunState?
    var parkRun: ParkRunState?
    private(set) var parked: [ParkedSession] = []
    private(set) var parkedProblem: String?

    var macPlace: MacPlace?
    var crossingAgents: [String: Result<CrossingAgent, CrossingRefusal>] = [:]
    var arrived: [CrossingRecord] = []
    var crossing: CrossingRun? {
        didSet {
            if crossing != nil, bringNotice != nil { bringNotice = nil }
        }
    }
    var bringAsk: BringConsent?
    var bringNotice: String?
    let ownerCheck: any OwnerCheck
    var recoveryProblems: [String] = []
    var stuckRecords: [CrossingRecord] = []
    var stuckProblems: [String: [String]] = [:]
    var stuckCrossings: [StuckCrossing] {
        stuckRecords.map { StuckCrossing(record: $0, problems: stuckProblems[$0.agent.sessionID] ?? []) }
    }
    var stuckNotice: String?
    var leavingStuck: String?
    var crossingCancel: (@Sendable () -> Void)?
    var resolvedAt: Date?
    let sleepGuard = ponteSleepGuard

    private var pollTask: Task<Void, Never>?
    private(set) var eloState: EloLink.State = .off
    private var eloTask: Task<Void, Never>?
    private(set) var homeMachine: HostMachine?
    let homeComputer: HomeComputer?
    let road = HomeRoad()
    private(set) var hasRecovered = false
    private(set) var isHomeClosed = false
    private(set) var homeKept: HomeRoad.Kept?
    var homeNotice: String?
    private let homeChanges: AsyncStream<HostMachine?>
    let eloKeys: EloKeyStore
    let builds: BuildApprovals?
    let pairings: EloPairings
    let pairChangesStream: AsyncStream<EloPairCard?>
    var pairCard: EloPairCard?
    var registeredKeys: [EloKey] = []
    var eloNotice: String?

    init(demo: Bool, builds: BuildApprovals? = nil, demoOnMac: [BackgroundSession] = DemoService.sampleMacSessions) {
        isDemo = demo
        self.builds = builds
        service = demo ? DemoService(onMac: demoOnMac) : WindowsBridge(config: .live())
        ownerCheck = demo ? DemoOwnerCheck.fromArguments : MacOwnerCheck()
        eloKeys = demo ? Self.demoKeys : EloKeyStore()
        let (changes, changed) = AsyncStream.makeStream(of: EloPairCard?.self)
        pairChangesStream = changes
        pairings = EloPairings(keys: eloKeys, onChange: { changed.yield($0) })
        registeredKeys = eloKeys.load()
        let (heard, hears) = AsyncStream.makeStream(of: HostMachine?.self)
        homeChanges = heard
        homeComputer = demo ? nil : HomeComputer(windowsHost: BridgeConfig.live().windowsHost) { hears.yield($0) }
        homeMachine = homeComputer?.heard
        if !demo { readRoad() }
    }

    func readRoad() { (isHomeClosed, homeKept) = (!road.isOpen, road.kept) }

    func showHome(isClosed: Bool, kept: HomeRoad.Kept? = nil) { (isHomeClosed, homeKept) = (isClosed, kept) }

    func forgetHomeAnswers() {
        UserDefaults.standard.removeObject(forKey: Self.homeAnswered)
        homeComputer?.forget()
    }

    func followHome() async {
        for await machine in homeChanges { homeMachine = machine }
    }

    private static let homeAnswered = "homeWindowsAnswered"
    var hasHomeAccess: Bool {
        !registeredKeys.isEmpty || status?.windows == .reachable || (!isDemo && UserDefaults.standard.bool(forKey: Self.homeAnswered))
    }

    var mode: BridgeStatus.Mode? { status?.mode }
    var isSwitching: Bool { modeRun?.isRunning == true }

    func setElo(_ on: Bool) {
        guard on, !isDemo, !isHomeClosed else {
            eloTask?.cancel()
            eloTask = nil
            eloState = .off
            return
        }
        guard eloTask == nil else { return }
        let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "dev"
        let mac = LiveEloMac(bridgeVersion: version, stuck: { [service] in await service.stuckCrossings() })
        let moves = EloMoves(target: AppEloMoves(model: self))
        let sessions = LiveEloSessions(
            renewModels: { [weak self] in await self?.refreshModels(for: .link) }, messageHold: { [weak self] in await self?.messageHold($0) })
        let (states, changed) = AsyncStream.makeStream(of: EloLink.State.self)
        let link = EloLink(
            transport: ProcessEloTransport.ssh(.live()),
            conversation: { [keys = eloKeys, pairings, builds, homeComputer] in
                EloConversation(mac: mac, moves: moves, sessions: sessions, keys: keys, pairings: pairings, builds: builds, computer: homeComputer)
            },
            onState: { changed.yield($0) })
        eloTask = Task { [weak self] in
            async let running: Void = link.run()
            for await state in states {
                self?.eloState = state
                if state == .off { break }
            }
            await running
        }
    }

    func startPolling(every interval: Duration = .seconds(10)) {
        guard pollTask == nil else { return }
        setElo(EloSwitch.isOn())
        watchPairings()
        if !isDemo {
            ClaudeModels.shared.restore()
            models = ClaudeModels.shared.list
            Task { [weak self] in await self?.refreshModels() }
        }
        pollTask = Task { [weak self] in
            if let self {
                let recovery = await self.service.recoverCrossings()
                self.recoveryProblems = recovery.problems
                self.stuckProblems = Dictionary(recovery.stuck.map { ($0.id, $0.problems) }, uniquingKeysWith: { a, _ in a })
                self.stuckRecords = recovery.stuck.map(\.record)
                self.hasRecovered = true
            }
            while !Task.isCancelled {
                await BridgeLog.$routine.withValue(true) { await self?.refresh() }
                try? await Task.sleep(for: interval)
            }
        }
    }

    func refreshHistory() async {
        history = await service.history()
    }

    func refresh() async {
        if history == nil { Task { await refreshHistory() } }
        await settleHome()
        guard !isRefreshing else { return }
        isRefreshing = true
        defer { isRefreshing = false }
        async let mac: Void = refreshMacAgents()
        let status = await service.status()
        self.status = status
        if status.windows == .reachable, !isDemo { UserDefaults.standard.set(true, forKey: Self.homeAnswered) }
        switch status.mode {
        case .code:
            async let seats = service.windowsSeats()
            async let sessions = freshSessions(on: .windows, kept: windowsSessions)
            let fresh = await sessions
            windowsSeatsRead = (await seats).live(among: fresh.sessions)
            windowsSessions = fresh
        case .game:
            windowsSeatsRead = .off
            windowsSessions = nil
            sessionsRead[.windows] = nil
        case .offline, .unknown:
            windowsSeatsRead = .off
            windowsSessions = nil
            sessionsRead[.windows] = nil
        }
        await mac
        await refreshPonte()
    }

    private func refreshMacAgents() async {
        async let seats = service.macSeats()
        async let sessions = service.backgroundSessions(on: .mac)
        let fresh = await sessions
        macSeats = (await seats)?.live(among: fresh.sessions)
        macSessions = fresh
        let shown = Set(SessionGroups(fresh.sessions, on: .mac).inTerminal.map(\.id))
        terminalNotices = terminalNotices.filter { shown.contains($0.key) }
        switch service.parkedMac() {
        case .success(let list): (parked, parkedProblem) = (list, nil)
        case .failure(let error): (parked, parkedProblem) = ([], error.description)
        }
    }

    var isParking: Bool { parkRun?.isRunning == true }

    private(set) var eloMove: EloMove?

    var busy: MacBusy {
        MacBusy(switching: isSwitching, parking: isParking, crossing: crossing?.isRunning == true || bringAsk != nil, elo: eloMove)
    }

    func beginEloMove(_ move: EloMove) -> Bool {
        guard busy.canStartElo else { return false }
        eloMove = move
        return true
    }

    func endEloMove() { eloMove = nil }

    func shutdownAll(now: Bool, onlyMac: Bool) {
        guard busy.canPark else { return }
        if mode == .code, !onlyMac { switchMode(to: .game(now: now)) }
        let mac = macAgents?.agents ?? []
        parkRun = ParkRunState(kind: .park(now: now), leftOpen: macTerminalAgents.count)
        let stream = service.parkMac(mac, now: now)
        Task {
            for await event in stream { parkRun?.apply(event) }
            parkRun?.finish()
            await refreshMacAgents()
        }
    }

    func resumeAll() {
        guard busy.canPark else { return }
        if mode == .game { switchMode(to: .code) }
        guard !parked.isEmpty else { return }
        var run = ParkRunState(kind: .resume)
        run.rows = parked.map {
            ParkRunState.Row(
                id: $0.sessionID, tab: $0.name ?? $0.shortID ?? "agente", project: URL(fileURLWithPath: $0.cwd).lastPathComponent, state: .working)
        }
        parkRun = run
        Task {
            let failures = await service.resumeMac()
            parkRun?.finishResume(failures: failures)
            if let problem = failures[""] { parkedProblem = problem }
            await refreshMacAgents()
            try? await Task.sleep(for: .seconds(3))
            await refreshMacAgents()
        }
    }

    func seat(of agent: Agent, on computer: Computer) -> ChannelSeat? {
        switch computer {
        case .mac: macSeats?.seat(of: agent)
        case .windows: windowsSeats?.seat(of: agent)
        }
    }

    func seat(of session: BackgroundSession, on computer: Computer) -> ChannelSeat? {
        switch computer {
        case .mac: macSeats?.seat(of: session)
        case .windows: windowsSeats?.seat(of: session)
        }
    }

    var channelsConnected: Bool { macSeats != nil || windowsSeats != nil }

    func openChannels(at link: ChannelsLink? = nil) {
        guard !isDemo, let app = NSWorkspace.shared.urlForApplication(withBundleIdentifier: "com.kiwiinit.channels") else { return }
        let configuration = NSWorkspace.OpenConfiguration()
        if let link {
            NSWorkspace.shared.open([link.url], withApplicationAt: app, configuration: configuration)
        } else {
            NSWorkspace.shared.openApplication(at: app, configuration: configuration)
        }
    }

    func refreshModels(for asker: ClaudeModels.Asker = .person) async {
        guard !isDemo else { return }
        models = await ClaudeModels.shared.refresh(from: BackgroundSessions(device: .mac), for: asker)
    }

    func loadPresets() -> (presets: [Preset], problem: String?) {
        switch service.presets() {
        case .success(let all): (all, nil)
        case .failure(let error): (Preset.builtIns, error.description)
        }
    }

    func preset(of agent: Agent, on computer: Computer, among presets: [Preset]) -> Preset? {
        CrossingAgentBuilder.preset(for: agent, seat: seat(of: agent, on: computer), among: presets, opened: isDemo ? [:] : OpenedPresets().load())
    }

    func switchMode(to target: ModeTarget) {
        guard busy.canSwitchMode else { return }
        Task { await runSwitch(to: target) }
    }

    @discardableResult
    func runSwitch(to target: ModeTarget) async -> Bool {
        guard busy.canSwitchMode else { return false }
        modeRun = ModeRunState(target: target)
        for await event in service.switchMode(to: target) {
            modeRun?.apply(event)
        }
        await refresh()
        await refreshHistory()
        return modeRun?.result?.ok == true
    }

    func session(of agent: Agent, on computer: Computer) -> BackgroundSession? {
        guard !agent.isInTerminal, !agent.claudeSessionID.isEmpty else { return nil }
        return sessions(on: computer)?.sessions.first { $0.sessionID == agent.claudeSessionID }
    }

    func send(_ text: String, to session: BackgroundSession, on computer: Computer) async -> MessageOutcome {
        if let problem = session.messageProblem { return .notDelivered(problem) }
        let sessionID = session.sessionID ?? ""
        let hold: String?
        switch computer {
        case .mac: hold = messageHold(sessionID)
        case .windows:
            let parked = await service.parkedWindows()
            hold = busy.messageHold(sessionID, parked: parked, by: "Liberar o Windows")
        }
        if let hold { return .notDelivered(hold) }
        return await service.send(text, to: sessionID, on: computer)
    }

    func messageHold(_ sessionID: String) -> String? { busy.messageHold(sessionID, parked: service.parkedMac(), by: "Desligar tudo") }

    func endSession(_ session: BackgroundSession, on computer: Computer) async {
        let outcome = await service.endSession(session, on: computer)
        sessionNotice = SessionEnd.notice(outcome, session: session, on: computer.device)
        let fresh = await service.backgroundSessions(on: computer)
        sessionsRead[computer] = Date()
        switch computer {
        case .mac: macSessions = fresh
        case .windows where mode == .code: windowsSessions = fresh
        case .windows: break
        }
    }

    func openAgent(_ agent: Agent, on computer: Computer) {
        guard let session = session(of: agent, on: computer) else {
            sessionNotice = SessionAttach.Failure.notASession.description
            return
        }
        openSession(session, on: computer)
    }

    private func freshSessions(on computer: Computer, kept: BackgroundSessionList?) async -> BackgroundSessionList {
        if let kept, let read = sessionsRead[computer], Date().timeIntervalSince(read) < Self.sessionsEvery { return kept }
        sessionsRead[computer] = Date()
        return await service.backgroundSessions(on: computer)
    }

    func sessions(on computer: Computer) -> BackgroundSessionList? {
        switch computer {
        case .mac: macSessions
        case .windows: windowsSessions
        }
    }

    func openSession(_ session: BackgroundSession, on computer: Computer) {
        guard let id = session.attachID, let command = SessionAttach.command(id: id) else {
            sessionNotice = SessionAttach.Failure.notASession.description
            return
        }
        switch computer {
        case .windows:
            NSPasteboard.general.clearContents()
            NSPasteboard.general.setString(command, forType: .string)
            sessionNotice = "Copiei o comando \(command). Cole no terminal do Windows pra ver o agente \(session.label)."
        case .mac:
            guard !isDemo else {
                sessionNotice = "Na demonstração nada abre. No app de verdade, o agente \(session.label) abriria no terminal padrão."
                return
            }
            switch service.attachFile(for: id) {
            case .success(let file):
                NSWorkspace.shared.open(file)
                sessionNotice = nil
            case .failure(let failure):
                sessionNotice = failure.description
            }
        }
    }

    func dismissSessionNotice() { sessionNotice = nil }

    func goToTerminal(_ agent: Agent) async {
        guard agent.isInTerminal else { return }
        guard !isDemo else {
            terminalNotices[agent.id] = "Na demonstração nenhuma janela muda. No app de verdade, o terminal desse agente viria pra frente."
            return
        }
        terminalNotices[agent.id] = await service.focusTerminal(pid: agent.pid).says
    }

    enum SessionStartOutcome: Equatable {
        case started
        case refused(String)
        case needsPerson(SessionLaunch.PersonStep, folder: String)
        case failed(String)
    }

    func runningFolders(on computer: Computer) -> [String] {
        Set((sessions(on: computer)?.sessions ?? []).filter { $0.kind == .background }.map(\.cwd)).sorted()
    }

    func folderChoices(on computer: Computer) async -> FolderChoices {
        await service.folderChoices(on: computer, sessions: sessions(on: computer)?.sessions ?? [])
    }

    func startSession(_ asked: NewSession, onStandard: Bool, trusting trusted: String?, bypass: Bool) async -> SessionStartOutcome {
        let computer: Computer = asked.device == .mac ? .mac : .windows
        var new = asked
        if onStandard {
            switch await service.standardFolder(on: computer) {
            case .success(let folder): new.folder = folder
            case .failure(let problem): return .refused(problem.description)
            }
        }
        let accepting = Set<SessionLaunch.PersonStep>((trusted == new.folder ? [.trustFolder] : []) + (bypass ? [.acceptBypass] : []))
        let listed = await service.backgroundSessions(on: computer)
        let tools = new.device == .mac ? service.leanToolsFile() : nil
        switch SessionLaunch.request(new, among: listed, mcpConfig: tools, models: models) {
        case .failure(let refusal): return .refused(refusal.description)
        case .success(let request):
            switch await service.startSession(request, on: computer, accepting: accepting) {
            case .success(let started):
                if !isDemo { OpenedPresets().remember(started, preset: new.preset) }
                if !onStandard { service.rememberFolder(new.folder, on: computer) }
                sessionsRead[computer] = nil
                let opened = "O agente \(started.name ?? started.shortID) abriu em segundo plano no \(computer.name)."
                sessionNotice = [opened, started.withoutReading].compactMap(\.self).joined(separator: " ")
                Task { await refresh() }
                return .started
            case .failure(let error):
                return SessionLaunch.personStep(for: error).map { .needsPerson($0, folder: new.folder) }
                    ?? .failed(SessionLaunch.explain(error, on: new.device))
            }
        }
    }

    func open(_ step: SessionLaunch.PersonStep, folder: String, on computer: Computer) -> String {
        guard let command = SessionLaunch.command(for: step, device: computer.device, folder: folder) else { return SessionLaunch.badFolder }
        switch computer {
        case .windows:
            NSPasteboard.general.clearContents()
            NSPasteboard.general.setString(command, forType: .string)
            return step.copied()
        case .mac:
            guard !isDemo else { return "Na demonstração nada abre." }
            switch service.stepFile(step, folder: folder) {
            case .success(let file):
                NSWorkspace.shared.open(file)
                return step.opened()
            case .failure(let failure):
                return failure.description
            }
        }
    }
}

struct ModeRunState: Equatable {
    let target: ModeTarget
    var steps: [ModeStep] = []
    var states: [ModeStep: StepState] = [:]
    var output: [ModeStep: [String]] = [:]
    var result: (ok: Bool, message: String)?
    var startedAt: [ModeStep: Date] = [:]
    var durations: [ModeStep: TimeInterval] = [:]
    let began = Date()
    var finishedAt: Date?

    init(target: ModeTarget) {
        self.target = target
        steps = ModeStep.plan(for: target)
    }

    var isRunning: Bool { result == nil }

    var warnings: [String] {
        steps.compactMap { if case .warning(let w)? = states[$0] { w } else { nil } }
    }

    mutating func apply(_ event: ModeEvent) {
        switch event {
        case .plan(let s): steps = s
        case .step(let step, let state):
            states[step] = state
            if state == .running {
                startedAt[step] = Date()
            } else if let start = startedAt[step] {
                durations[step] = Date().timeIntervalSince(start)
            }
        case .output(let step, let line): output[step, default: []].append(line)
        case .finished(let ok, let message):
            result = (ok, message)
            finishedAt = Date()
        }
    }

    static func == (a: Self, b: Self) -> Bool {
        a.target == b.target && a.steps == b.steps && a.states == b.states && a.output == b.output
            && a.result?.ok == b.result?.ok && a.result?.message == b.result?.message
    }
}
