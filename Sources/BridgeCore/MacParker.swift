import Foundation

public enum ParkOutcome: Sendable, Equatable {
    case parked
    case parkedButMayWake
    case leftRunning(String)
}

public enum ParkEvent: Sendable, Equatable {
    case found([Agent])
    case waiting(Agent)
    case turnEnded(Agent)
    case stillWorking(StillWorking)
    case stopping(Agent)
    case done(Agent, ParkOutcome)
    case openedMeanwhile([String])
}

public struct MacParker: Sendable {
    public var store: ParkedSessionsStore
    public var waitLimit: Duration
    public var pollEvery: Duration
    public var clock: WaitClock
    let sessions: BackgroundSessions

    public init(
        store: ParkedSessionsStore = ParkedSessionsStore(url: ParkedSessionsStore.macURL),
        waitLimit: Duration = MacParker.defaultWaitLimit,
        pollEvery: Duration = .seconds(2),
        clock: WaitClock = .real,
        config: BackgroundSessionsConfig = BackgroundSessionsConfig(),
        runner: any CommandRunner = ProcessRunner()
    ) {
        self.store = store
        self.waitLimit = waitLimit
        self.pollEvery = pollEvery
        self.clock = clock
        self.sessions = BackgroundSessions(device: .mac, config: config, runner: runner)
    }

    public static let defaultWaitLimit: Duration = .seconds(180)

    public static func waitWords(seconds: Int) -> String {
        if seconds < 60 { return "\(seconds) s" }
        let minutes = seconds / 60
        let rest = seconds % 60
        return rest == 0 ? "\(minutes) min" : Words.OnMac.andSeconds(minutes: String(minutes), seconds: String(rest))
    }

    public static func turnNote(waitSeconds: Int) -> String {
        Words.OnMac.midTask(time: Words.OnMac.upTo(time: waitWords(seconds: waitSeconds)))
    }

    static var resumeOpening: String { Words.Parking.macIsBack }
    static var stillWorking: String { Words.Parking.stillWorking }
    static var waitedForOthers: String { Words.Parking.leftOn }
    static var goneMeanwhile: String { Words.Parking.goneMeanwhile }
    static var cancelled: String { Words.Parking.canceled }

    public static func leftOpenNote(_ inTerminal: Int) -> String? {
        switch inTerminal {
        case ...0: nil
        default: Words.Parking.terminalLeft(count: inTerminal)
        }
    }

    public static func openedNote(_ names: [String]) -> String? {
        switch names.count {
        case 0: nil
        case 1: Words.Parking.openedOne(agent: "\(names[0])")
        default: Words.Parking.openedMany(agents: StillWorking.list(names))
        }
    }

    struct Open: Sendable {
        let agent: Agent
        let session: BackgroundSession
        var parked: ParkedSession
    }

    public func park(_ agents: [Agent], _ rule: TurnsRule, onEvent: @escaping @Sendable (ParkEvent) -> Void = { _ in }) async -> [String: ParkOutcome] {
        onEvent(.found(agents))
        var outcomes: [String: ParkOutcome] = [:]
        func finish(_ agent: Agent, _ outcome: ParkOutcome) {
            outcomes[agent.block] = outcome
            onEvent(.done(agent, outcome))
        }

        let list = await sessions.list()
        if let problem = list.problem {
            for agent in agents { finish(agent, .leftRunning(problem)) }
            return outcomes
        }
        var found: [(agent: Agent, session: BackgroundSession)] = []
        for agent in agents {
            guard
                let session = list.sessions.first(where: {
                    $0.kind == .background && $0.sessionID == agent.claudeSessionID && $0.state != .failed && $0.state != .stopped
                })
            else {
                finish(agent, .leftRunning(Words.Parking.notFound))
                continue
            }
            found.append((agent, session))
        }
        guard !found.isEmpty else { return outcomes }

        let earlier: ParkedSessions?
        do { earlier = try store.load() } catch {
            for item in found { finish(item.agent, .leftRunning(error.description)) }
            return outcomes
        }

        let known = found
        let turns = await waitTurns(of: known.map(\.session), rule) { busy, event in
            for item in known where busy.contains(where: { $0.sessionID == item.session.sessionID }) { onEvent(event(item.agent)) }
        }
        if Task.isCancelled {
            for item in found { finish(item.agent, .leftRunning(Self.cancelled)) }
            return outcomes
        }
        var open: [Open] = []
        switch turns {
        case .still(let who):
            onEvent(.stillWorking(who))
            for item in found {
                let isWorking = item.session.sessionID.map(who.sessionIDs.contains) == true
                finish(item.agent, .leftRunning(isWorking ? Self.stillWorking : Self.waitedForOthers))
            }
            return outcomes
        case .over(let ready):
            for (agent, before) in found {
                guard let session = ready.first(where: { $0.sessionID == before.sessionID }), let sessionID = session.sessionID else {
                    finish(agent, .leftRunning(Self.goneMeanwhile))
                    continue
                }
                let parked = ParkedSession(sessionID: sessionID, shortID: session.shortID, name: session.name, cwd: session.cwd)
                open.append(Open(agent: agent, session: session, parked: parked))
            }
        }

        var journal = earlier ?? ParkedSessions(sessions: [])
        let kept = await sessions.kept(of: open.map(\.session))
        if Task.isCancelled {
            for item in open { finish(item.agent, .leftRunning(Self.cancelled)) }
            return outcomes
        }
        for index in open.indices {
            let kept = kept[open[index].parked.sessionID]
            (open[index].parked.options, open[index].parked.left) = (kept?.options, kept?.left)
        }
        for item in open { journal.keep(item.parked) }
        do { try store.save(journal) } catch {
            for item in open { finish(item.agent, .leftRunning(error.description)) }
            return outcomes
        }

        let toStop = open
        let stopJournal = journal
        for item in toStop { onEvent(.stopping(item.agent)) }
        let stopped = await Task { await stop(toStop, journal: stopJournal) }.value
        for (item, outcome) in stopped { finish(item.agent, outcome) }
        let asked = Set(agents.map(\.claudeSessionID))
        let opened = await sessions.list().sessions.filter { $0.kind == .background && $0.isAlive && $0.sessionID.map(asked.contains) == false }
        if !opened.isEmpty { onEvent(.openedMeanwhile(opened.map { $0.name ?? $0.shortID ?? Words.People.someAgent })) }
        return outcomes
    }

    private func waitTurns(
        of found: [BackgroundSession], _ rule: TurnsRule, tell: @Sendable ([BackgroundSession], (Agent) -> ParkEvent) -> Void
    ) async -> Turns {
        let watched = Set(found.compactMap(\.sessionID))
        let watch = TurnsWatch(sessions: sessions, limit: waitLimit, pollEvery: pollEvery, clock: clock)
        var waiting: [BackgroundSession] = []
        return await watch.follow(found, rule: rule, among: { ModeRun.isOpen($0) && $0.sessionID.map(watched.contains) == true }) { busy in
            tell(busy.filter { now in !waiting.contains { $0.sessionID == now.sessionID } }, ParkEvent.waiting)
            tell(waiting.filter { was in !busy.contains { $0.sessionID == was.sessionID } }, ParkEvent.turnEnded)
            waiting = busy
        }
    }

    func stop(_ ready: [Open], journal start: ParkedSessions) async -> [(Open, ParkOutcome)] {
        var journal = start
        let whole = Set(journal.sessions.filter { $0.options != nil }.map(\.sessionID))
        let stopped = await sessions.stopAndTakeOff(ready.map(\.session), comesBackWhole: whole)
        let outcomes = ready.map { item in (item, outcome(of: item.parked.sessionID, in: stopped)) }
        for (item, outcome) in outcomes {
            if case .leftRunning = outcome, stopped.unread == nil { journal.sessions.removeAll { $0.sessionID == item.parked.sessionID } }
        }
        do {
            if journal.sessions.isEmpty { try store.clear() } else { try store.save(journal) }
        } catch {
            // The journal saved before the stop still names everyone; Retomar skips whoever is running.
        }
        return outcomes
    }

    private func outcome(of sessionID: String, in stopped: Stopped) -> ParkOutcome {
        if let error = stopped.problems[sessionID] { return .leftRunning(Words.Parking.notStopped(why: "\(error)")) }
        if let why = stopped.unread { return .leftRunning(Words.Parking.unchecked(why: why)) }
        if stopped.awake.contains(where: { $0.sessionID == sessionID }) { return .leftRunning(Words.Parking.woken) }
        return stopped.mayWake.contains { $0.sessionID == sessionID } ? .parkedButMayWake : .parked
    }

    public func parked() throws(ParkedSessionsError) -> [ParkedSession] { try store.load()?.sessions ?? [] }

    public func resume() async -> MacReturn {
        let loaded: ParkedSessions?
        do { loaded = try store.load() } catch { return MacReturn(failures: ["": error.description]) }
        guard let journal = loaded, !journal.sessions.isEmpty else { return MacReturn() }
        var failures: [String: String] = [:]
        var needs: [String: String] = [:]
        var back: [ParkedSession] = []
        var left: [ParkedSession] = []
        let listed = await sessions.list().sessions
        for session in journal.sessions {
            switch await sessions.back(session.resume(after: Self.resumeOpening), left: session.left) {
            case .success(let started) where started.isCopy:
                if let error = await sessions.stop(started.shortID) {
                    failures[session.sessionID] = started.copyNotStopped(error)
                    left.append(session)
                } else {
                    back.append(session)
                }
            case .success(let started):
                if session.lostOptions(among: listed) { failures[session.sessionID] = Words.Parking.it(what: ParkedSession.withoutOptions) }
                needs[session.sessionID] = started.left.needsAMessage(session.name ?? session.shortID ?? session.sessionID)
                back.append(session)
            case .failure(.stillRunning): back.append(session)
            case .failure(let error):
                failures[session.sessionID] = error.description
                left.append(session)
            }
        }
        let returned = back
        let remaining = left + (await Task { await sessions.giveOldSeatsBack(to: returned) }.value)
        do {
            if remaining.isEmpty { try store.clear() } else { try store.save(ParkedSessions(parkedAt: journal.parkedAt, sessions: remaining)) }
        } catch {
            failures[""] = error.description
        }
        return MacReturn(failures: failures, needs: needs)
    }
}

public struct MacReturn: Sendable, Equatable {
    public var failures: [String: String]
    public var needs: [String: String]

    public init(failures: [String: String] = [:], needs: [String: String] = [:]) {
        self.failures = failures
        self.needs = needs
    }
}
