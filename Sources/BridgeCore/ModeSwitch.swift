import Foundation

public enum ModeTarget: Sendable, Equatable {
    case code
    case game(now: Bool)
}

public enum ModeStep: String, Sendable, Codable, CaseIterable {
    case reachWindows
    case listSessions
    case warnAgents
    case waitTurns
    case holdSeats
    case stopSessions
    case stopSupervisor
    case resumeSessions
    case releaseSeats

    public var title: String {
        switch self {
        case .reachWindows: "Alcançar o Windows"
        case .listSessions: "Ver as sessões abertas"
        case .warnAgents: "Avisar os agentes"
        case .waitTurns: "Esperar os turnos acabarem"
        case .holdSeats: "Segurar os assentos no canal"
        case .stopSessions: "Parar as sessões"
        case .stopSupervisor: "Liberar a memória do Windows"
        case .resumeSessions: "Retomar as sessões"
        case .releaseSeats: "Devolver os assentos no canal"
        }
    }

    public static let demoNoWarning = ModeRun.noWarning

    public static func plan(for target: ModeTarget) -> [ModeStep] {
        switch target {
        case .code: [.reachWindows, .resumeSessions, .releaseSeats]
        case .game: [.reachWindows, .listSessions, .warnAgents, .waitTurns, .holdSeats, .stopSessions, .stopSupervisor]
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

    static let resumeMessage =
        "O Windows voltou do modo jogo. O seu assento no canal volta em instantes: espere um pouco antes de usar o kiwi e depois confira o canal e a sua tarefa."
    static let noWarning = "O aviso pelo canal ainda não existe: a Bridge espera cada agente terminar o turno."
    static let noKiwi = "Sem kiwi no Windows: nada acorda as sessões paradas."

    func toCode() async -> (Bool, String) {
        guard await reachWindows() else { return (false, "Não alcancei o Windows") }
        guard let store = config.parkedStore else { return fail(.resumeSessions, "Esta Bridge não tem onde guardar o modo jogo") }
        let loaded: ParkedWindows?
        do { loaded = try store.load() } catch { return fail(.resumeSessions, error.description) }
        guard let parked = loaded, !parked.sessions.isEmpty else {
            emit(.step(.resumeSessions, .skipped("Nada guardado do modo jogo")))
            emit(.step(.releaseSeats, .skipped("Nada guardado do modo jogo")))
            do { try store.clear() } catch { return fail(.releaseSeats, error.description) }
            return (true, "O Windows voltou ao trabalho")
        }

        emit(.step(.resumeSessions, .running))
        var back: [ParkedSession] = []
        var left: [ParkedSession] = []
        var problems: [String] = []
        for session in parked.sessions {
            if Task.isCancelled {
                left.append(session)
                continue
            }
            let label = Self.label(session)
            switch await sessions.resume(SessionResume(sessionID: session.sessionID, folder: session.cwd, message: Self.resumeMessage)) {
            case .success(let started):
                emit(.output(.resumeSessions, "retomada: \(label)" + (started.note.map { " (\($0))" } ?? "")))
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

        let seated = back.filter { $0.seat?.token != nil }
        var stillHeld: [ParkedSession] = []
        if seated.isEmpty {
            emit(.step(.releaseSeats, .skipped("Nenhum assento segurado")))
        } else {
            emit(.step(.releaseSeats, .running))
            let (failed, seatProblems) = await Task { await releaseSeats(of: seated) }.value
            stillHeld = failed
            emit(.step(.releaseSeats, seatProblems.isEmpty ? .done(nil) : .warning(seatProblems.joined(separator: "; "))))
        }

        recordHistory { try $0.recordReturn(parkedAt: parked.parkedAt, back: Set(back.map(\.sessionID)), everyoneBack: left.isEmpty) }
        let remaining = left + stillHeld
        do {
            if remaining.isEmpty { try store.clear() } else { try store.save(ParkedWindows(parkedAt: parked.parkedAt, sessions: remaining)) }
        } catch {
            return (false, error.description)
        }
        if Task.isCancelled { return (false, "Cancelado") }
        if !left.isEmpty { return (false, "\(left.count) sessão(ões) não voltaram; ficam guardadas pra tentar de novo") }
        return (true, "O Windows voltou ao trabalho: \(back.count) sessão(ões) retomadas")
    }

    func toGame(now: Bool) async -> (Bool, String) {
        guard await reachWindows() else { return (false, "Não alcancei o Windows") }
        guard let store = config.parkedStore else { return fail(.listSessions, "Esta Bridge não tem onde guardar o modo jogo") }

        emit(.step(.listSessions, .running))
        let list = await sessions.list()
        if let problem = list.problem { return fail(.listSessions, problem) }
        let open = list.sessions.filter { $0.kind == .background && $0.sessionID != nil && $0.state != .failed && $0.state != .stopped }
        let alive = open.filter(\.isAlive)
        emit(.step(.listSessions, .done("\(alive.count) rodando, \(open.count - alive.count) dormindo")))

        let earlier: ParkedWindows?
        do { earlier = try store.load() } catch { return fail(.listSessions, error.description) }
        var parked = earlier ?? ParkedWindows(sessions: [])
        for session in open {
            guard let sessionID = session.sessionID, !parked.sessions.contains(where: { $0.sessionID == sessionID }) else { continue }
            parked.sessions.append(ParkedSession(sessionID: sessionID, shortID: session.shortID, name: session.name, cwd: session.cwd))
        }
        do { try store.save(parked) } catch { return fail(.listSessions, error.description) }

        emit(.step(.warnAgents, .skipped(Self.noWarning)))
        await waitTurns(of: alive, now: now)
        if Task.isCancelled { return await Task { await undoPark(parked, earlier: earlier, store: store) }.value }

        let start = parked
        parked = await Task { await holdSeats(of: open, in: start, store: store) }.value
        if Task.isCancelled { return await Task { await undoPark(parked, earlier: earlier, store: store) }.value }

        if alive.isEmpty {
            emit(.step(.stopSessions, .skipped("Nenhuma sessão rodando")))
        } else {
            emit(.step(.stopSessions, .running))
            var problems: [String] = []
            for session in alive {
                guard let shortID = session.shortID else { continue }
                if let error = await sessions.stop(shortID) { problems.append("\(session.name ?? shortID): \(error)") }
            }
            emit(.step(.stopSessions, problems.isEmpty ? .done("\(alive.count) paradas") : .warning(problems.joined(separator: "; "))))
        }

        let done = parked
        recordHistory { try $0.recordPark(done) }

        emit(.step(.stopSupervisor, .running))
        if let error = await sessions.stopAll() { return fail(.stopSupervisor, error.description) }
        emit(.step(.stopSupervisor, .done(nil)))

        var message = "O Windows está livre · \(parked.sessions.count) sessão(ões) guardadas"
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
            emit(.step(.waitTurns, .skipped("Nenhuma sessão rodando")))
            return
        }
        emit(.step(.waitTurns, .running))
        let clock = ContinuousClock()
        let deadline = clock.now + config.turnWaitTimeout
        var busy: [BackgroundSession] = []
        repeat {
            busy = await sessions.list().sessions.filter { $0.status == .busy && $0.sessionID.map(watched.contains) == true }
            if busy.isEmpty || Task.isCancelled { break }
            emit(.output(.waitTurns, "ainda trabalhando: " + busy.map { $0.name ?? $0.shortID ?? "?" }.joined(separator: ", ")))
            try? await Task.sleep(for: config.turnPollInterval)
        } while clock.now < deadline
        if busy.isEmpty {
            emit(.step(.waitTurns, .done(nil)))
        } else {
            let minutes = Int((config.turnWaitTimeout.seconds / 60).rounded())
            emit(.step(.waitTurns, .warning("\(busy.count) ainda trabalhando depois de \(minutes) min: parando assim mesmo")))
        }
    }

    func holdSeats(of open: [BackgroundSession], in start: ParkedWindows, store: WindowsParkedStore) async -> ParkedWindows {
        var parked = start
        guard !open.isEmpty else {
            emit(.step(.holdSeats, .skipped("Nenhuma sessão aberta")))
            return parked
        }
        emit(.step(.holdSeats, .running))
        let seats: [ChannelSeat]
        switch await sessions.seats() {
        case .success(let found): seats = found
        case .failure(.claudeMissing):
            emit(.step(.holdSeats, .skipped(Self.noKiwi)))
            return parked
        case .failure(let error):
            emit(.step(.holdSeats, .warning("Não li os assentos (\(error)): o canal pode acordar as sessões paradas.")))
            return parked
        }
        var held = 0
        var problems: [String] = []
        for index in parked.sessions.indices where parked.sessions[index].seat?.token == nil {
            let session = parked.sessions[index]
            guard open.contains(where: { $0.sessionID == session.sessionID }),
                let seat = seats.first(where: { $0.session == session.sessionID })
            else { continue }
            var parkedSeat = ParkedSeat(channel: seat.channel, handle: seat.handle)
            switch await sessions.holdSeat(parkedSeat, in: session.cwd) {
            case .success(let token):
                parkedSeat.token = token
                parked.sessions[index].seat = parkedSeat
                do { try store.save(parked) } catch { problems.append(error.description) }
                held += 1
            case .failure(let error):
                problems.append("@\(seat.handle): \(error)")
            }
        }
        if !problems.isEmpty {
            emit(.step(.holdSeats, .warning(problems.joined(separator: "; ") + " (o canal pode acordar essas sessões)")))
        } else {
            emit(.step(.holdSeats, held == 0 ? .skipped("Nenhuma sessão com assento no canal") : .done("\(held) segurados")))
        }
        return parked
    }

    func releaseSeats(of seated: [ParkedSession]) async -> (failed: [ParkedSession], problems: [String]) {
        var failed: [ParkedSession] = []
        var problems: [String] = []
        for session in seated {
            guard let seat = session.seat else { continue }
            if let error = await sessions.bindSeat(seat, sessionID: session.sessionID, in: session.cwd) {
                problems.append("@\(seat.handle): \(error)")
                failed.append(session)
            }
        }
        return (failed, problems)
    }

    func undoPark(_ parked: ParkedWindows, earlier: ParkedWindows?, store: WindowsParkedStore) async -> (Bool, String) {
        let keep = Set((earlier?.sessions ?? []).map(\.sessionID))
        let heldNow = parked.sessions.filter { !keep.contains($0.sessionID) && $0.seat?.token != nil }
        let (failed, problems) = await releaseSeats(of: heldNow)
        for session in heldNow where !failed.contains(where: { $0.sessionID == session.sessionID }) {
            emit(.output(.holdSeats, "devolvido: @\(session.seat?.handle ?? Self.label(session))"))
        }
        let restored = (earlier?.sessions ?? []) + failed
        do {
            if restored.isEmpty && earlier == nil {
                try store.clear()
            } else {
                try store.save(ParkedWindows(parkedAt: earlier?.parkedAt ?? parked.parkedAt, sessions: restored))
            }
        } catch {
            return (false, "Cancelado, mas não regravei o diário do modo jogo: \(error)")
        }
        guard problems.isEmpty else {
            emit(.step(.holdSeats, .warning(problems.joined(separator: "; "))))
            return (false, "Cancelado, mas \(failed.count) assento(s) ficaram segurados: o modo código devolve")
        }
        return (false, "Cancelado: nenhuma sessão foi parada")
    }

    func recordHistory(_ write: (GameHistoryStore) throws -> Void) {
        guard let store = config.historyStore else { return }
        do {
            try write(store)
        } catch {
            // O histórico só mostra o que aconteceu: falhar ao gravá-lo não desfaz nem trava a troca de modo.
            emit(.output(.stopSupervisor, "não gravei o histórico do modo jogo: \(error)"))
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

    static func rexAppClients(_ json: String) -> [String] {
        struct Info: Decodable { let kind: String? }
        struct Client: Decodable {
            let clientID: String?
            let info: Lenient<Info>?
            enum CodingKeys: String, CodingKey {
                case clientID = "client_id"
                case info
            }
        }
        struct Root: Decodable { let clients: [Lenient<Client>] }
        guard let root = JSONDecoder.lenient(Root.self, from: Data(json.utf8)) else { return [] }
        return root.clients.values().compactMap { $0.info?.value?.kind == "app" ? $0.clientID : nil }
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
