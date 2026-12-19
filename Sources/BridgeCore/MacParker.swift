import Foundation

public enum ParkOutcome: Sendable, Equatable {
    case parked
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
        case 1: "1 sessão aberta num terminal ficou ligada."
        default: "\(inTerminal) sessões abertas num terminal ficaram ligadas."
        }
    }

    struct Open: Sendable {
        let agent: Agent
        let session: BackgroundSession
        let parked: ParkedSession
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
                finish(agent, .leftRunning("Não achei a sessão em segundo plano dele. Ficou como estava."))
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

        let start = journal
        let toHold = ready
        let held = await Task { await holdSeats(of: toHold, in: start) }.value
        journal = held.journal
        for (item, why) in held.refused { finish(item.agent, .leftRunning(why)) }
        ready = held.ready
        if Task.isCancelled {
            let heldJournal = journal
            let back = await Task { await undoPark(heldJournal, earlier: earlier) }.value
            for item in ready { finish(item.agent, .leftRunning(back ?? Self.cancelled)) }
            return outcomes
        }

        let toStop = ready
        let stopJournal = journal
        let stopped = await Task { await stop(toStop, journal: stopJournal, onEvent: onEvent) }.value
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

    struct Held: Sendable {
        var journal: ParkedSessions
        var ready: [Open]
        var refused: [(Open, String)]
    }

    func holdSeats(of ready: [Open], in start: ParkedSessions) async -> Held {
        var held = Held(journal: start, ready: [], refused: [])
        guard !ready.isEmpty else { return held }
        let seats: [ChannelSeat]
        switch await sessions.seats() {
        case .success(let found): seats = found
        case .failure(.claudeMissing): seats = []
        case .failure(let error):
            held.refused = ready.map { ($0, "Não li os assentos do canal (\(error)). Ficou ligado, pra o canal não acordar uma sessão parada.") }
            held.journal.sessions.removeAll { parked in ready.contains { $0.parked.sessionID == parked.sessionID } }
            try? store.save(held.journal)
            return held
        }
        for item in ready {
            guard let seat = seats.first(where: { $0.session == item.parked.sessionID }) else {
                held.ready.append(item)
                continue
            }
            var parkedSeat = ParkedSeat(channel: seat.channel, handle: seat.handle)
            switch await sessions.holdSeat(parkedSeat, in: item.parked.cwd) {
            case .success(let token):
                parkedSeat.token = token
                if let index = held.journal.sessions.firstIndex(where: { $0.sessionID == item.parked.sessionID }) {
                    held.journal.sessions[index].seat = parkedSeat
                }
                do {
                    try store.save(held.journal)
                    held.ready.append(item)
                } catch {
                    _ = await sessions.bindSeat(parkedSeat, sessionID: item.parked.sessionID, in: item.parked.cwd)
                    held.refused.append((item, error.description))
                }
            case .failure(let error):
                held.journal.sessions.removeAll { $0.sessionID == item.parked.sessionID }
                try? store.save(held.journal)
                held.refused.append((item, "Não consegui segurar o assento de @\(seat.handle) (\(error)). Ficou ligado."))
            }
        }
        return held
    }

    func stop(_ ready: [Open], journal start: ParkedSessions, onEvent: @Sendable (ParkEvent) -> Void) async -> [(Open, ParkOutcome)] {
        var journal = start
        var outcomes: [(Open, ParkOutcome)] = []
        for item in ready {
            onEvent(.stopping(item.agent))
            guard item.session.isAlive, let shortID = item.session.shortID else {
                outcomes.append((item, .parked))
                continue
            }
            guard let error = await sessions.stop(shortID) else {
                outcomes.append((item, .parked))
                continue
            }
            let seat = journal.sessions.first { $0.sessionID == item.parked.sessionID }?.seat
            if let seat { _ = await sessions.bindSeat(seat, sessionID: item.parked.sessionID, in: item.parked.cwd) }
            journal.sessions.removeAll { $0.sessionID == item.parked.sessionID }
            try? store.save(journal)
            outcomes.append((item, .leftRunning("Não consegui parar (\(error)). Ficou ligado.")))
        }
        if journal.sessions.isEmpty { try? store.clear() }
        return outcomes
    }

    func undoPark(_ journal: ParkedSessions, earlier: ParkedSessions?) async -> String? {
        let keep = Set((earlier?.sessions ?? []).map(\.sessionID))
        var failed: [ParkedSession] = []
        for session in journal.sessions where !keep.contains(session.sessionID) {
            guard let seat = session.seat, seat.token != nil else { continue }
            if await sessions.bindSeat(seat, sessionID: session.sessionID, in: session.cwd) != nil { failed.append(session) }
        }
        let restored = (earlier?.sessions ?? []) + failed
        do {
            if restored.isEmpty, earlier == nil {
                try store.clear()
            } else {
                try store.save(ParkedSessions(parkedAt: earlier?.parkedAt ?? journal.parkedAt, sessions: restored))
            }
        } catch {
            return "Cancelado, mas não regravei o diário: \(error)"
        }
        return failed.isEmpty ? nil : "Cancelado, mas \(failed.count) assento(s) ficaram segurados: o Retomar devolve."
    }

    func restore(_ earlier: ParkedSessions?) {
        do {
            if let earlier { try store.save(earlier) } else { try store.clear() }
        } catch {
            // Ninguém foi parado nem teve o assento segurado: um diário que sobrou só lista sessões vivas, e o Retomar pula as que estão rodando.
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
        for session in journal.sessions {
            let message = session.resumeMessage(after: Self.resumeOpening)
            switch await sessions.resume(SessionResume(sessionID: session.sessionID, folder: session.cwd, message: message, name: session.resumableName)) {
            case .success(let started) where started.isCopy:
                if let error = await sessions.stop(started.shortID) {
                    failures[session.sessionID] = started.copyNotStopped(error)
                    left.append(session)
                } else {
                    back.append(session)
                }
            case .success, .failure(.stillRunning): back.append(session)
            case .failure(let error):
                failures[session.sessionID] = error.description
                left.append(session)
            }
        }
        let seated = back.filter { $0.seat?.token != nil }
        let stillHeld = await Task { await bindSeats(of: seated) }.value
        for (session, error) in stillHeld { failures[session.sessionID] = "Voltou, mas o assento não: \(error)" }
        let remaining = left + stillHeld.map(\.0)
        do {
            if remaining.isEmpty { try store.clear() } else { try store.save(ParkedSessions(parkedAt: journal.parkedAt, sessions: remaining)) }
        } catch {
            failures[""] = error.description
        }
        return failures
    }

    func bindSeats(of seated: [ParkedSession]) async -> [(ParkedSession, SessionError)] {
        var failed: [(ParkedSession, SessionError)] = []
        for session in seated {
            guard let seat = session.seat else { continue }
            if let error = await sessions.bindSeat(seat, sessionID: session.sessionID, in: session.cwd) { failed.append((session, error)) }
        }
        return failed
    }
}
