import Foundation

public enum ModeTarget: Sendable, Equatable {
    case code
    case game(now: Bool)
}

public enum ModeStep: String, Sendable, Codable, CaseIterable {
    case reachWindows
    case listSessions
    case waitTurns
    case stopSessions
    case stopSupervisor
    case resumeSessions

    public var title: String {
        switch self {
        case .reachWindows: "Alcançar o Windows"
        case .listSessions: "Ver os agentes abertos"
        case .waitTurns: "Esperar os turnos acabarem"
        case .stopSessions: "Parar os agentes"
        case .stopSupervisor: "Liberar a memória do Windows"
        case .resumeSessions: "Retomar os agentes"
        }
    }

    public static func plan(for target: ModeTarget) -> [ModeStep] {
        switch target {
        case .code: [.reachWindows, .resumeSessions]
        case .game: [.reachWindows, .listSessions, .waitTurns, .stopSessions, .stopSupervisor]
        }
    }
}

public enum StepState: Sendable, Equatable {
    case running
    case done(String?)
    case skipped(String)
    case warning(String)
    case failed(String)
}

public enum ModeEvent: Sendable, Equatable {
    case plan([ModeStep])
    case step(ModeStep, StepState)
    case output(ModeStep, String)
    case finished(ok: Bool, message: String)
}

extension WindowsBridge {
    public func switchMode(to target: ModeTarget) -> AsyncStream<ModeEvent> {
        AsyncStream { continuation in
            let task = Task {
                let run = ModeRun(bridge: self, emit: { continuation.yield($0) })
                continuation.yield(.plan(ModeStep.plan(for: target)))
                let (ok, message) =
                    switch target {
                    case .code: await run.toCode()
                    case .game(let now): await run.toGame(now: now)
                    }
                continuation.yield(.finished(ok: ok, message: message))
                continuation.finish()
            }
            continuation.onTermination = { _ in task.cancel() }
        }
    }
}

struct ModeRun: Sendable {
    let bridge: WindowsBridge
    let emit: @Sendable (ModeEvent) -> Void
    var config: BridgeConfig { bridge.config }
    var sessions: BackgroundSessions { BackgroundSessions(device: .windows, bridge: config, runner: bridge.runner) }

    static let resumeOpening = "O Windows voltou ao trabalho."

    func toCode() async -> (Bool, String) {
        guard await reachWindows() else { return (false, "Não alcancei o Windows") }
        guard let store = config.parkedStore else { return fail(.resumeSessions, "Esta Bridge não tem onde guardar os agentes estacionados") }
        let loaded: ParkedSessions?
        do { loaded = try await store.load() } catch { return fail(.resumeSessions, error.description) }
        guard let parked = loaded, !parked.sessions.isEmpty else {
            emit(.step(.resumeSessions, .skipped("Nenhum agente estava estacionado")))
            do { try await store.clear() } catch { return fail(.resumeSessions, error.description) }
            recordHistory { try $0.closeOpen(at: Date()) }
            return (true, "O Windows voltou ao trabalho")
        }

        emit(.step(.resumeSessions, .running))
        var back: [ParkedSession] = []
        var left: [ParkedSession] = []
        var problems: [String] = []
        let listed = await sessions.list().sessions
        for session in parked.sessions {
            if Task.isCancelled {
                left.append(session)
                continue
            }
            let label = Self.label(session)
            switch await sessions.resume(session.resume(after: Self.resumeOpening)) {
            case .success(let started) where started.isCopy:
                if let error = await sessions.stop(started.shortID) {
                    problems.append("\(label): \(started.copyNotStopped(error))")
                    left.append(session)
                } else {
                    emit(.output(.resumeSessions, "já estava rodando: \(label)"))
                    back.append(session)
                }
            case .success:
                if session.lostOptions(among: listed) { problems.append("\(label) \(ParkedSession.withoutOptions)") }
                emit(.output(.resumeSessions, "retomado: \(label)"))
                back.append(session)
            case .failure(.stillRunning):
                emit(.output(.resumeSessions, "já estava rodando: \(label)"))
                back.append(session)
            case .failure(let error):
                problems.append("\(label): \(error)")
                left.append(session)
            }
        }
        let resumedText = "\(back.count) de \(parked.sessions.count)"
        emit(.step(.resumeSessions, problems.isEmpty ? .done(resumedText) : .warning(problems.joined(separator: "; "))))

        let returned = back
        let stillHeld = await Task { await sessions.giveOldSeatsBack(to: returned) }.value

        recordHistory { try $0.recordReturn(parkedAt: parked.parkedAt, back: Set(back.map(\.sessionID)), everyoneBack: left.isEmpty) }
        let remaining = left + stillHeld
        do {
            if remaining.isEmpty { try await store.clear() } else { try await store.save(ParkedSessions(parkedAt: parked.parkedAt, sessions: remaining)) }
        } catch {
            return (false, error.description)
        }
        if Task.isCancelled { return (false, "Cancelado") }
        if !left.isEmpty { return (false, "\(left.count) agente(s) não voltaram; ficam guardados pra tentar de novo") }
        return (true, "O Windows voltou ao trabalho: \(back.count) agente(s) retomados")
    }

    func toGame(now: Bool) async -> (Bool, String) {
        guard await reachWindows() else { return (false, "Não alcancei o Windows") }
        guard let store = config.parkedStore else { return fail(.listSessions, "Esta Bridge não tem onde guardar os agentes estacionados") }

        emit(.step(.listSessions, .running))
        let list = await sessions.list()
        if let problem = list.problem { return fail(.listSessions, problem) }
        let open = list.sessions.filter { $0.kind == .background && $0.sessionID != nil && $0.state != .failed && $0.state != .stopped }
        let alive = open.filter(\.isAlive)
        emit(.step(.listSessions, .done("\(alive.count) rodando, \(open.count - alive.count) dormindo")))

        let earlier: ParkedSessions?
        do { earlier = try await store.load() } catch { return fail(.listSessions, error.description) }
        var parked = earlier ?? ParkedSessions(sessions: [])
        let options = await sessions.keptOptions(of: open)
        for session in open {
            guard let sessionID = session.sessionID, !parked.sessions.contains(where: { $0.sessionID == sessionID }) else { continue }
            parked.sessions.append(
                ParkedSession(sessionID: sessionID, shortID: session.shortID, name: session.name, cwd: session.cwd, options: options[sessionID]))
        }
        do { try await store.save(parked) } catch { return fail(.listSessions, error.description) }

        await waitTurns(of: alive, now: now)
        if Task.isCancelled { return await Task { await undoPark(earlier: earlier, store: store) }.value }

        let whole = Set(parked.sessions.filter { $0.options != nil }.map(\.sessionID))
        let stopped = await Task { await stop(open, comesBackWhole: whole) }.value

        let done = parked
        recordHistory { try $0.recordPark(done) }

        emit(.step(.stopSupervisor, .running))
        if let error = await sessions.stopAll() { return fail(.stopSupervisor, error.description) }
        emit(.step(.stopSupervisor, .done(nil)))

        if let why = stopped.unread { return (false, "Parei os agentes, mas não consegui conferir se ficaram parados: \(why)") }
        if !stopped.awake.isEmpty {
            return (false, "O Windows não ficou livre: outro programa voltou a ligar \(Self.names(stopped.awake))")
        }

        var message = "O Windows está livre · \(parked.sessions.count) agente(s) guardados"
        if let m = await bridge.status().windowsMemory { message += " · \(Self.gb(m.freeBytes)) livres de \(Self.gb(m.totalBytes))" }
        return (true, message)
    }

    func waitTurns(of alive: [BackgroundSession], now: Bool) async {
        if now {
            emit(.step(.waitTurns, .skipped("Desligando agora, sem esperar")))
            return
        }
        let watched = Set(alive.compactMap(\.sessionID))
        guard !watched.isEmpty else {
            emit(.step(.waitTurns, .skipped("Nenhum agente rodando")))
            return
        }
        emit(.step(.waitTurns, .running))
        let clock = config.waitClock
        let deadline = clock.now() + config.turnWaitTimeout
        var busy: [BackgroundSession] = []
        repeat {
            busy = await sessions.list().sessions.filter { $0.status == .busy && $0.sessionID.map(watched.contains) == true }
            if busy.isEmpty || Task.isCancelled { break }
            emit(.output(.waitTurns, "ainda trabalhando: " + busy.map { $0.name ?? $0.shortID ?? "?" }.joined(separator: ", ")))
            await clock.sleep(config.turnPollInterval)
        } while clock.now() < deadline
        if busy.isEmpty {
            emit(.step(.waitTurns, .done(nil)))
        } else {
            emit(.step(.waitTurns, .warning("\(busy.count) ainda trabalhando depois de \(config.turnWaitMinutes) min: parando assim mesmo")))
        }
    }

    func stop(_ open: [BackgroundSession], comesBackWhole: Set<String>) async -> Stopped {
        guard !open.isEmpty else {
            emit(.step(.stopSessions, .skipped("Nenhum agente aberto")))
            return Stopped()
        }
        emit(.step(.stopSessions, .running))
        let stopped = await sessions.stopAndTakeOff(open, comesBackWhole: comesBackWhole)
        var problems = open.compactMap { session in
            session.sessionID.flatMap { stopped.problems[$0] }.map { "\(Self.names([session])): \($0)" }
        }
        if !stopped.mayWake.isEmpty { problems.append("\(Self.names(stopped.mayWake)) na lista do Claude: outro programa ainda pode acordar") }
        emit(.step(.stopSessions, problems.isEmpty ? .done("\(open.count) parados") : .warning(problems.joined(separator: "; "))))
        return stopped
    }

    static func names(_ sessions: [BackgroundSession]) -> String {
        sessions.map { $0.name ?? $0.shortID ?? "um agente" }.joined(separator: ", ")
    }

    func undoPark(earlier: ParkedSessions?, store: any ParkedJournal) async -> (Bool, String) {
        do {
            if let earlier { try await store.save(earlier) } else { try await store.clear() }
        } catch {
            return (false, "Cancelado, mas não regravei o diário de quem está estacionado: \(error)")
        }
        return (false, "Cancelado: nenhum agente foi parado")
    }

    func recordHistory(_ write: (GameHistoryStore) throws -> Void) {
        guard let store = config.historyStore else { return }
        do {
            try write(store)
        } catch {
            // O histórico só mostra o que aconteceu: falhar ao gravá-lo não desfaz nem trava a troca de modo.
            emit(.output(.stopSupervisor, "não gravei o histórico: \(error)"))
        }
    }

    func fail(_ step: ModeStep, _ message: String) -> (Bool, String) {
        emit(.step(step, .failed(message)))
        return (false, message)
    }

    static func label(_ session: ParkedSession) -> String { session.name ?? session.shortID ?? session.sessionID }

    func reachWindows() async -> Bool {
        emit(.step(.reachWindows, .running))
        let result = await bridge.ssh(config.windowsHost, "exit")
        if result.succeeded {
            emit(.step(.reachWindows, .done(nil)))
            return true
        }
        emit(.step(.reachWindows, .failed("Não alcancei o Windows. Ele está ligado e na mesma rede de casa?")))
        return false
    }

    static func failure(_ what: String, _ result: CommandResult) -> String {
        if result.timedOut { return "\(what) passou do tempo" }
        var message = "\(what) saiu com erro \(result.exitCode)"
        if let detail = WindowsBridge.firstLine(result.stderr) { message += ": \(detail)" }
        return message
    }

    static func gb(_ bytes: UInt64) -> String {
        String(format: "%.1f GB", Double(bytes) / 1_073_741_824).replacingOccurrences(of: ".", with: ",")
    }
}
