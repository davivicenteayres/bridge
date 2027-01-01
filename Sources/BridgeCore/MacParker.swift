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
    case stopping(Agent)
    case done(Agent, ParkOutcome)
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
        return rest == 0 ? "\(minutes) min" : "\(minutes) min e \(rest) s"
    }

    public static func turnNote(waitSeconds: Int) -> String {
        "Quem está no meio de um turno tem até \(waitWords(seconds: waitSeconds)) pra terminar; quem não terminar fica ligado. Com \"agora\", todos param na hora."
    }

    static let resumeOpening = "O Mac voltou do \"Desligar tudo\"."
    static let stillWorking = "Não terminou o turno a tempo. Ficou ligado: use \"Desligar agora\" pra parar mesmo assim."
    static let cancelled = "Cancelado. Ficou ligado."

    public static func leftOpenNote(_ inTerminal: Int) -> String? {
        switch inTerminal {
        case ...0: nil
        case 1: "1 agente aberto num terminal ficou ligado."
        default: "\(inTerminal) agentes abertos num terminal ficaram ligados."
        }
    }

    struct Open: Sendable {
        let agent: Agent
        let session: BackgroundSession
        var parked: ParkedSession
    }

    public func park(_ agents: [Agent], now: Bool, onEvent: @escaping @Sendable (ParkEvent) -> Void = { _ in }) async -> [String: ParkOutcome] {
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
        var open: [Open] = []
        for agent in agents {
            guard
                let session = list.sessions.first(where: {
                    $0.kind == .background && $0.sessionID == agent.claudeSessionID && $0.state != .failed && $0.state != .stopped
                }),
                let sessionID = session.sessionID
            else {
                finish(agent, .leftRunning("Não achei o agente em segundo plano dele. Ficou como estava."))
                continue
            }
            open.append(
                Open(
                    agent: agent, session: session, parked: ParkedSession(sessionID: sessionID, shortID: session.shortID, name: session.name, cwd: session.cwd))
            )
        }
        guard !open.isEmpty else { return outcomes }

        let earlier: ParkedSessions?
        do { earlier = try store.load() } catch {
            for item in open { finish(item.agent, .leftRunning(error.description)) }
            return outcomes
        }
        var journal = earlier ?? ParkedSessions(sessions: [])
        let options = await sessions.keptOptions(of: open.map(\.session))
        for index in open.indices { open[index].parked.options = options[open[index].parked.sessionID] }
        for item in open where !journal.sessions.contains(where: { $0.sessionID == item.parked.sessionID }) {
            journal.sessions.append(item.parked)
        }
        do { try store.save(journal) } catch {
            for item in open { finish(item.agent, .leftRunning(error.description)) }
            return outcomes
        }

        var ready = open
        if !now {
            let busy = await waitTurns(of: open, onEvent: onEvent)
            if Task.isCancelled {
                restore(earlier)
                for item in open { finish(item.agent, .leftRunning(Self.cancelled)) }
                return outcomes
            }
            for item in busy { finish(item.agent, .leftRunning(Self.stillWorking)) }
            ready = open.filter { item in !busy.contains { $0.parked.sessionID == item.parked.sessionID } }
            journal.sessions.removeAll { parked in busy.contains { $0.parked.sessionID == parked.sessionID } }
            try? store.save(journal)
        }

        if Task.isCancelled {
            restore(earlier)
            for item in ready { finish(item.agent, .leftRunning(Self.cancelled)) }
            return outcomes
        }

        let toStop = ready
        let stopJournal = journal
        for item in toStop { onEvent(.stopping(item.agent)) }
        let stopped = await Task { await stop(toStop, journal: stopJournal) }.value
        for (item, outcome) in stopped { finish(item.agent, outcome) }
        return outcomes
    }

    func waitTurns(of open: [Open], onEvent: @Sendable (ParkEvent) -> Void) async -> [Open] {
        var busy = open.filter { $0.session.status == .busy }
        for item in busy { onEvent(.waiting(item.agent)) }
        let deadline = clock.now() + waitLimit
        while !busy.isEmpty, !Task.isCancelled, clock.now() < deadline {
            await clock.sleep(pollEvery)
            let fresh = await sessions.list()
            guard fresh.problem == nil else { continue }
            let still = busy.filter { item in fresh.sessions.first { $0.sessionID == item.parked.sessionID }?.status == .busy }
            for item in busy where !still.contains(where: { $0.agent.id == item.agent.id }) { onEvent(.turnEnded(item.agent)) }
            busy = still
        }
        return busy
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
        if let error = stopped.problems[sessionID] { return .leftRunning("Não consegui parar (\(error)). Ficou ligado.") }
        if let why = stopped.unread { return .leftRunning("Parei, mas não consegui conferir se ficou parado: \(why)") }
        if stopped.awake.contains(where: { $0.sessionID == sessionID }) { return .leftRunning("Outro programa voltou a ligar. Ficou ligado.") }
        return stopped.mayWake.contains { $0.sessionID == sessionID } ? .parkedButMayWake : .parked
    }

    func restore(_ earlier: ParkedSessions?) {
        do {
            if let earlier { try store.save(earlier) } else { try store.clear() }
        } catch {
            // Ninguém foi parado nem teve o assento segurado: um diário que sobrou só lista agentes vivos, e o Retomar pula as que estão rodando.
        }
    }

    public func parked() throws(ParkedSessionsError) -> [ParkedSession] { try store.load()?.sessions ?? [] }

    public func resume() async -> [String: String] {
        let loaded: ParkedSessions?
        do { loaded = try store.load() } catch { return ["": error.description] }
        guard let journal = loaded, !journal.sessions.isEmpty else { return [:] }
        var failures: [String: String] = [:]
        var back: [ParkedSession] = []
        var left: [ParkedSession] = []
        let listed = await sessions.list().sessions
        for session in journal.sessions {
            switch await sessions.resume(session.resume(after: Self.resumeOpening)) {
            case .success(let started) where started.isCopy:
                if let error = await sessions.stop(started.shortID) {
                    failures[session.sessionID] = started.copyNotStopped(error)
                    left.append(session)
                } else {
                    back.append(session)
                }
            case .success:
                if session.lostOptions(among: listed) { failures[session.sessionID] = "Ele \(ParkedSession.withoutOptions)." }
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
        return failures
    }
}
