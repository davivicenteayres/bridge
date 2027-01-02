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
    private(set) var sessionNotice: String? {
        didSet { noticeWaits = nil }
    }
    private var noticeWaits: (shortID: String, seen: StartedSession.Seen, computer: Computer, stays: String?)?
    private(set) var models = ModelList.inCode
    private(set) var terminalNotices: [String: String] = [:]
    private(set) var goingToTerminal: Set<String> = []
    private(set) var waking: Set<String> = []
    private var sessionsRead: [Computer: Date] = [:]
    static let sessionsEvery: TimeInterval = 60
    private(set) var history: GameHistory?
    private(set) var isRefreshing = false
    private var readsBegun = 0
    private var readsEnded = 0
    private var windowsForgotten = false
    var modeRun: ModeRunState?
    var parkRun: ParkRunState?
    private(set) var parked: [ParkedSession] = []
    private(set) var parkedProblem: String?

    var macPlace: MacPlace?
    var crossingAgents: [String: Result<CrossingAgent, CrossingRefusal>] = [:]
    var arrived: [CrossingRecord] = []
    var homeGuests = 0
    var crossing: CrossingRun? {
        didSet {
            if crossing != nil, bringNotice != nil { bringNotice = nil }
        }
    }
    var bringAsk: BringConsent?
    var bringNotice: String?
    let ownerCheck: any OwnerCheck
    @ObservationIgnored var pairingCheck: any OwnerCheck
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
    let pairings: EloPairings
    let pairChangesStream: AsyncStream<EloPairCard?>
    var pairCard: EloPairCard?
    var registeredKeys: [EloKey] = []
    var eloNotice: String?

    init(demo: Bool, demoOnMac: [BackgroundSession] = DemoService.sampleMacSessions, demoService: DemoService? = nil) {
        isDemo = demo
        askedNames = AskedNames(suite: demo ? "kiwibridge-demo-\(ProcessInfo.processInfo.processIdentifier)" : nil)
        service = demo ? demoService ?? DemoService(onMac: demoOnMac) : WindowsBridge(config: .live())
        ownerCheck = demo ? DemoOwnerCheck.fromArguments : MacOwnerCheck()
        pairingCheck = demo ? YesOwnerCheck() : FingerFirstCheck()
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
        UserDefaults.standard.removeObject(forKey: HomeWindows.answered)
        homeComputer?.forget()
    }

    func followHome() async {
        for await machine in homeChanges { homeMachine = machine }
    }

    var isDemoNew = CommandLine.arguments.contains("hubNew") || CommandLine.arguments.contains("film")

    var isHomeNew: Bool {
        guard !isDemo else { return isDemoNew }
        return HomeWindows.isNew(
            keys: registeredKeys, kept: homeKept, answersNow: status?.windows == .reachable, hasItsAgents: !migratedAgents.isEmpty || homeMachine != nil)
    }

    var hasHomeAccess: Bool {
        !registeredKeys.isEmpty || status?.windows == .reachable || (!isDemo && UserDefaults.standard.bool(forKey: HomeWindows.answered))
    }

    var mode: BridgeStatus.Mode? { status?.mode }
    private var isSettling = false
    var isSwitching: Bool { modeRun?.isRunning == true || isSettling }

    func setElo(_ on: Bool) {
        guard on, !isDemo, !isHomeClosed else {
            eloTask?.cancel()
            eloTask = nil
            eloState = .off
            return
        }
        guard eloTask == nil else { return }
        let mac = LiveEloMac(bridgeVersion: BridgeVersion.ours, stuck: { [service] in await service.stuckCrossings() })
        let moves = EloMoves(target: AppEloMoves(model: self))
        let sessions = LiveEloSessions(
            renewModels: { [weak self] in await self?.refreshModels(for: .link) }, messageHold: { [weak self] in await self?.messageHold($0) })
        let (states, changed) = AsyncStream.makeStream(of: EloLink.State.self)
        let link = EloLink(
            transport: ProcessEloTransport.ssh(.live()),
            conversation: { [keys = eloKeys, pairings, homeComputer] in
                EloConversation(mac: mac, moves: moves, sessions: sessions, keys: keys, pairings: pairings, computer: homeComputer)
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
        readsBegun += 1
        defer {
            isRefreshing = false
            readsEnded = readsBegun
        }
        if windowsForgotten { sessionsRead[.windows] = nil }
        windowsForgotten = false
        async let mac: Void = refreshMacAgents()
        let status = await service.status()
        self.status = status
        if status.windows == .reachable, !isDemo { UserDefaults.standard.set(true, forKey: HomeWindows.answered) }
        switch status.mode {
        case .code:
            windowsSessions = await freshSessions(on: .windows, kept: noticeWaits?.computer == .windows ? nil : windowsSessions)
            settleNotice()
        case .game:
            windowsSessions = nil
            sessionsRead[.windows] = nil
        case .offline, .unknown:
            windowsSessions = nil
            sessionsRead[.windows] = nil
        }
        await mac
        await refreshPonte()
    }

    private func refreshMacAgents() async {
        let fresh = await service.backgroundSessions(on: .mac)
        macSessions = fresh
        settleNotice()
        let shown = Set(SessionGroups(fresh.sessions, on: .mac).inTerminal.map(\.id))
        terminalNotices = terminalNotices.filter { shown.contains($0.key) }
        switch service.parkedMac() {
        case .success(let list): (parked, parkedProblem) = (list, nil)
        case .failure(let error): (parked, parkedProblem) = ([], error.description)
        }
    }

    var isParking: Bool { parkRun?.isRunning == true }

    private(set) var eloMove: EloMove?
    let askedNames: AskedNames

    var busy: MacBusy {
        MacBusy(switching: isSwitching, parking: isParking, crossing: crossing?.isRunning == true || bringAsk != nil, elo: eloMove)
    }

    func beginEloMove(_ move: EloMove) -> Bool {
        guard busy.canStartElo else { return false }
        eloMove = move
        return true
    }

    func endEloMove() { eloMove = nil }

    func shutdownAll(_ rule: TurnsRule, onlyMac: Bool) {
        guard busy.canPark else { return }
        if mode == .code, !onlyMac { switchMode(to: .game(now: rule == .now)) }
        let mac = macAgents?.agents ?? []
        parkRun = ParkRunState(kind: .park, leftOpen: macTerminalAgents.count)
        let stream = service.parkMac(mac, rule)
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
                id: $0.sessionID, tab: $0.name ?? $0.shortID ?? Words.OpeningRefused.nameless, project: URL(fileURLWithPath: $0.cwd).lastPathComponent,
                state: .working)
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
        CrossingAgentBuilder.preset(for: agent, among: presets, opened: isDemo ? [:] : OpenedPresets().load())
    }

    func switchMode(to target: ModeTarget) {
        guard busy.canSwitchMode else { return }
        Task { await runSwitch(to: target) }
    }

    @discardableResult
    func runSwitch(to target: ModeTarget) async -> Bool {
        guard busy.canSwitchMode else { return false }
        modeRun = ModeRunState(target: target)
        isSettling = true
        for await event in service.switchMode(to: target) {
            modeRun?.apply(event)
        }
        await refreshAfterMove()
        isSettling = false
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
        if let hold = await hold(sessionID, on: computer) { return .notDelivered(hold) }
        return await service.send(text, to: sessionID, on: computer)
    }

    func wake(_ session: BackgroundSession, on computer: Computer) async {
        guard canWake(session, on: computer), let sessionID = session.sessionID, waking.insert(session.rowID).inserted else { return }
        defer { waking.remove(session.rowID) }
        if let hold = await hold(sessionID, on: computer) {
            sessionNotice = hold
            return
        }
        sessionNotice = Self.said(of: await service.wake(session, on: computer), session.label, on: computer)
        await readAgain(computer)
    }

    static func said(of woken: BackgroundSessions.Woken, _ agent: String, on computer: Computer) -> String {
        switch woken {
        case .back: Words.Frame.resumed(agent: agent, computer: computer.name)
        case .backUnasked: Words.SessionErrors.backUnasked(agent: agent)
        case .copied(let copy): Words.SessionErrors.copyOpened(agent: agent, id: copy)
        case .notBack(let error): error.description
        }
    }

    func canWake(_ session: BackgroundSession, on computer: Computer) -> Bool {
        guard session.canResume, let id = session.sessionID else { return false }
        let elsewhere = sessions(on: computer == .mac ? .windows : .mac)?.sessions ?? []
        let isThere = elsewhere.contains { $0.isAlive && $0.sessionID == id }
        let crossed = computer == .windows && (arrived + stuckRecords).contains { $0.agent.sessionID == id }
        return !isThere && !crossed
    }

    static func stillTrue(_ shortID: String, _ seen: StartedSession.Seen, in list: BackgroundSessionList) -> Bool {
        guard list.problem == nil else { return true }
        guard let found = list.sessions.first(where: { $0.shortID == shortID }) else { return seen == .unseen }
        return !found.isAlive && found.state != .done && found.state != .stopped
    }

    private func settleNotice() {
        guard let (shortID, seen, computer, stays) = noticeWaits, let list = sessions(on: computer) else { return }
        if !Self.stillTrue(shortID, seen, in: list) { sessionNotice = stays }
    }

    private func hold(_ sessionID: String, on computer: Computer) async -> String? {
        switch computer {
        case .mac: messageHold(sessionID)
        case .windows: busy.messageHold(sessionID, parked: await service.parkedWindows(), by: Words.Pausing.all)
        }
    }

    func messageHold(_ sessionID: String) -> String? { busy.messageHold(sessionID, parked: service.parkedMac(), by: Words.Parking.all) }

    func endSession(_ session: BackgroundSession, on computer: Computer) async {
        let outcome = await service.endSession(session, on: computer)
        sessionNotice = SessionEnd.notice(outcome, session: session, on: computer.device)
        await readAgain(computer)
    }

    private func readAgain(_ computer: Computer) async {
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

    func refreshAfterMove() async {
        windowsForgotten = true
        let before = readsBegun
        while true {
            await refresh()
            guard readsEnded <= before else { return }
            try? await Task.sleep(for: .milliseconds(50))
        }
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
            sessionNotice = Words.Frame.copied(command: command, agent: session.label)
        case .mac:
            guard !isDemo else {
                sessionNotice = Words.Frame.demoOpens(agent: session.label)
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
            terminalNotices[agent.id] = Words.Frame.demoFocus
            return
        }
        await goToTerminal(agent) { await service.focusTerminal(pid: $0) }
    }

    func goToTerminal(_ agent: Agent, _ focus: (Int) async -> TerminalFocus.Outcome) async {
        guard goingToTerminal.insert(agent.id).inserted else { return }
        defer { goingToTerminal.remove(agent.id) }
        terminalNotices[agent.id] = nil
        terminalNotices[agent.id] = await focus(agent.pid).says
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
                let name = started.name ?? started.shortID
                let notOpened = started.notOpened(name: name, there: computer.name)
                let opened = notOpened ?? Words.Frame.started(agent: name, computer: computer.name)
                sessionNotice = [opened, started.withoutReading].compactMap(\.self).joined(separator: " ")
                if notOpened != nil { noticeWaits = (started.shortID, started.seen, computer, started.withoutReading) }
                if computer == .mac { await refreshMacAgents() }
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
            guard !isDemo else { return Words.Frame.demoNothing }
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
    var question: StillWorking?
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
        case .stillWorking(let who): question = who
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
