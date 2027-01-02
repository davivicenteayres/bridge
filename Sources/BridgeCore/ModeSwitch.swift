import Foundation

public enum ModeTarget: Sendable, Equatable {
    case code
    case game(now: Bool)
    case stopAnyway(knowing: Set<String>)

    public var isFreeingNow: Bool { self != .code && self != .game(now: false) }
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
        case .reachWindows: Words.ModeStep.reach
        case .listSessions: Words.ModeStep.list
        case .waitTurns: Words.ModeStep.wait
        case .stopSessions: Words.ModeStep.stop
        case .stopSupervisor: Words.ModeStep.free
        case .resumeSessions: Words.ModeStep.resume
        }
    }

    public static func plan(for target: ModeTarget) -> [ModeStep] {
        switch target {
        case .code: [.reachWindows, .resumeSessions]
        case .game, .stopAnyway: [.reachWindows, .listSessions, .waitTurns, .stopSessions, .stopSupervisor]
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
    case stillWorking(StillWorking)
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
                    case .game(let now): await run.toGame(now ? .now : .wait)
                    case .stopAnyway(let known): await run.toGame(.stopAnyway(knowing: known))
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
    var sessions: BackgroundSessions {
        var claude = BackgroundSessionsConfig()
        (claude.backWithin, claude.settlesWithin) = (config.backWithin, config.settlesWithin)
        return BackgroundSessions(device: .windows, config: claude, bridge: config, runner: bridge.runner)
    }

    static var cancelled: String { Words.ModeRun.canceled }
    static var resumeOpening: String { Words.ModeRun.isBack }

    func toCode() async -> (Bool, String) {
        guard await reachWindows() else { return (false, Words.ModeRun.notReached) }
        guard let store = config.parkedStore else { return fail(.resumeSessions, Words.ModeRun.noStore) }
        let loaded: ParkedSessions?
        do { loaded = try await store.load() } catch { return fail(.resumeSessions, error.description) }
        guard let parked = loaded, !parked.sessions.isEmpty else {
            emit(.step(.resumeSessions, .skipped(Words.ModeRun.nobodyParked)))
            do { try await store.clear() } catch { return fail(.resumeSessions, error.description) }
            recordHistory { try $0.closeOpen(at: Date()) }
            return (true, Words.ModeRun.back)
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
            switch await sessions.back(session.resume(after: Self.resumeOpening), left: session.left) {
            case .success(let started) where started.isCopy:
                if let error = await sessions.stop(started.shortID) {
                    problems.append("\(label): \(started.copyNotStopped(error))")
                    left.append(session)
                } else {
                    emit(.output(.resumeSessions, Words.ModeRun.already(agent: label)))
                    back.append(session)
                }
            case .success(let started):
                started.left.needsAMessage(label).map { problems.append($0) }
                if session.lostOptions(among: listed) { problems.append("\(label) \(ParkedSession.withoutOptions)") }
                emit(.output(.resumeSessions, Words.ModeRun.resumed(agent: label)))
                back.append(session)
            case .failure(.stillRunning):
                emit(.output(.resumeSessions, Words.ModeRun.already(agent: label)))
                back.append(session)
            case .failure(let error):
                problems.append("\(label): \(error)")
                left.append(session)
            }
        }
        let resumedText = Words.ModeRun.of(back: String(back.count), total: String(parked.sessions.count))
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
        if Task.isCancelled { return (false, Words.ModeRun.justCanceled) }
        if !left.isEmpty { return (false, Words.ModeRun.notBack(total: String(left.count))) }
        return (true, Words.ModeRun.backWith(total: String(back.count)))
    }

    func toGame(_ rule: TurnsRule) async -> (Bool, String) {
        guard await reachWindows() else { return (false, Words.ModeRun.notReached) }
        guard let store = config.parkedStore else { return fail(.listSessions, Words.ModeRun.noStore) }

        emit(.step(.listSessions, .running))
        let list = await sessions.list()
        if let problem = list.problem { return fail(.listSessions, problem) }
        let found = list.sessions.filter(Self.isOpen)
        let alive = found.count(where: \.isAlive)
        emit(.step(.listSessions, .done(Words.ModeRun.counts(running: String(alive), sleeping: String(found.count - alive)))))

        let earlier: ParkedSessions?
        do { earlier = try await store.load() } catch { return fail(.listSessions, error.description) }

        let open: [BackgroundSession]
        switch await waitTurns(of: found, rule: rule) {
        case _ where Task.isCancelled: return (false, Self.cancelled)
        case .over(let ready): open = ready
        case .still(let who):
            emit(.stillWorking(who))
            return (false, who.words(on: .windows))
        }

        var parked = earlier ?? ParkedSessions(sessions: [])
        let kept = await sessions.kept(of: open)
        if Task.isCancelled { return (false, Self.cancelled) }
        for session in open {
            guard let sessionID = session.sessionID else { continue }
            parked.keep(
                ParkedSession(
                    sessionID: sessionID, shortID: session.shortID, name: session.name, cwd: session.cwd, options: kept[sessionID]?.options,
                    left: kept[sessionID]?.left))
        }
        do { try await store.save(parked) } catch { return fail(.listSessions, error.description) }

        let whole = Set(parked.sessions.filter { $0.options != nil }.map(\.sessionID))
        let stopped = await Task { await stop(open, comesBackWhole: whole) }.value

        let done = parked
        recordHistory { try $0.recordPark(done) }

        emit(.step(.stopSupervisor, .running))
        if let error = await sessions.stopAll() { return fail(.stopSupervisor, error.description) }
        emit(.step(.stopSupervisor, .done(nil)))

        if let why = stopped.unread { return (false, Words.ModeRun.unchecked(why: why)) }
        if !stopped.awake.isEmpty {
            return (false, Words.ModeRun.wokenBy(agents: Self.names(stopped.awake)))
        }

        var message = Words.ModeRun.freeWith(total: String(parked.sessions.count))
        if let m = await bridge.status().windowsMemory { message += Words.ModeRun.memory(free: Self.gb(m.freeBytes), total: Self.gb(m.totalBytes)) }
        return (true, message)
    }

    private func waitTurns(of open: [BackgroundSession], rule: TurnsRule) async -> Turns {
        if rule != .wait {
            emit(.step(.waitTurns, .skipped(Words.ModeRun.now)))
        } else if !open.contains(where: \.isAlive) {
            emit(.step(.waitTurns, .skipped(Words.ModeRun.nobodyRuns)))
            return .over(open)
        } else {
            emit(.step(.waitTurns, .running))
        }
        let watch = TurnsWatch(sessions: sessions, limit: config.turnWaitTimeout, pollEvery: config.turnPollInterval, clock: config.waitClock)
        let turns = await watch.follow(open, rule: rule, among: Self.isOpen) { busy in
            if !busy.isEmpty { emit(.output(.waitTurns, Words.ModeRun.busy(agents: Self.names(busy)))) }
        }
        switch turns {
        case .over where rule == .wait: emit(.step(.waitTurns, .done(nil)))
        case .over: break
        case .still: emit(.step(.waitTurns, .skipped(Words.ModeRun.nobodyStopped)))
        }
        return turns
    }

    static func isOpen(_ session: BackgroundSession) -> Bool {
        session.kind == .background && session.sessionID != nil && session.state != .failed && session.state != .stopped
    }

    func stop(_ open: [BackgroundSession], comesBackWhole: Set<String>) async -> Stopped {
        guard !open.isEmpty else {
            emit(.step(.stopSessions, .skipped(Words.ModeRun.nobodyOpen)))
            return Stopped()
        }
        emit(.step(.stopSessions, .running))
        let stopped = await sessions.stopAndTakeOff(open, comesBackWhole: comesBackWhole)
        var problems = open.compactMap { session in
            session.sessionID.flatMap { stopped.problems[$0] }.map { "\(Self.names([session])): \($0)" }
        }
        if !stopped.mayWake.isEmpty { problems.append(Words.ModeRun.mayWake(agents: Self.names(stopped.mayWake))) }
        emit(.step(.stopSessions, problems.isEmpty ? .done(Words.ModeRun.stopped(total: String(open.count))) : .warning(problems.joined(separator: "; "))))
        return stopped
    }

    static func names(_ sessions: [BackgroundSession]) -> String {
        sessions.map { $0.name ?? $0.shortID ?? Words.People.someAgent }.joined(separator: ", ")
    }

    func recordHistory(_ write: (GameHistoryStore) throws -> Void) {
        guard let store = config.historyStore else { return }
        do {
            try write(store)
        } catch {
            // O histórico só mostra o que aconteceu: falhar ao gravá-lo não desfaz nem trava a troca de modo.
            emit(.output(.stopSupervisor, Words.ModeRun.noHistory(why: "\(error)")))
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
        emit(.step(.reachWindows, .failed(Words.ModeRun.unreachable)))
        return false
    }

    static func failure(_ what: String, _ result: CommandResult) -> String {
        if result.timedOut { return Words.ModeRun.tookLong(what: what) }
        var message = Words.ModeRun.exited(what: what, code: "\(result.exitCode)")
        if let detail = WindowsBridge.firstLine(result.stderr) { message += ": \(detail)" }
        return message
    }

    static func gb(_ bytes: UInt64) -> String {
        String(format: "%.1f GB", Double(bytes) / 1_073_741_824).replacingOccurrences(of: ".", with: ",")
    }
}
