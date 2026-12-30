import Foundation

public protocol CrossingOps: Sendable {
    func kiwiVersions() async throws(CrossingError) -> (windows: String, mac: String)
    func preflight(_ agent: CrossingAgent) async throws(CrossingError) -> [CrossingFile]
    func seatProblem(_ agent: CrossingAgent) async -> String?

    func holdSeat(_ agent: CrossingAgent) async throws(CrossingError) -> String
    func giveSeatBack(_ agent: CrossingAgent, token: String) async throws(CrossingError)

    func stopAgent(_ agent: CrossingAgent) async throws(CrossingError)
    func restartAgent(_ agent: CrossingAgent) async throws(CrossingError)

    func commitWork(_ agent: CrossingAgent) async throws(CrossingError) -> CodeSnapshot
    func undoCommit(_ agent: CrossingAgent, _ code: CodeSnapshot) async throws(CrossingError) -> String?
    func undoUnnotedCommit(_ agent: CrossingAgent) async throws(CrossingError) -> String?

    func bringCode(_ agent: CrossingAgent, _ code: CodeSnapshot) async throws(CrossingError) -> MacCheckout
    func undoBringCode(_ agent: CrossingAgent, _ code: CodeSnapshot, _ was: MacCheckout) async throws(CrossingError)

    func moveToMac(_ file: CrossingFile) async throws(CrossingError) -> Bool
    func moveToWindows(_ file: CrossingFile) async throws(CrossingError) -> Bool
    func sendToWindows(_ file: CrossingFile) async throws(CrossingError) -> Bool

    func startOnMac(_ agent: CrossingAgent, prompt: String) async throws(CrossingError) -> String
    func stopOnMac(_ handle: String) async

    func seatBound(_ agent: CrossingAgent) async -> Bool
    func aliveOnMac(_ agent: CrossingAgent) async -> Bool?
    func conversationRelation(_ file: CrossingFile) async throws(CrossingError) -> ConversationRelation?

    func releaseWindows(_ agent: CrossingAgent, _ code: CodeSnapshot) async -> [String]
    func leaveResults(_ file: CrossingFile, onWindows: Bool) async -> String?

    func freeOldSeatOnMac(_ agent: CrossingAgent) async
    func joinedSeat(_ agent: CrossingAgent) async throws(CrossingError) -> JoinedSeat?
    func seatBoundOnWindows(_ agent: CrossingAgent) async -> Bool
    func returnPreflight(_ record: CrossingRecord) async throws(CrossingError)
    func holdSeatOnMac(_ agent: CrossingAgent) async throws(CrossingError) -> String?
    func bindSeatOnMac(_ agent: CrossingAgent, token: String) async throws(CrossingError)
    func pauseOnMac(_ record: CrossingRecord) async throws(CrossingError)
    func commitOnMac(_ agent: CrossingAgent) async throws(CrossingError) -> CodeSnapshot
    func undoCommitOnMac(_ agent: CrossingAgent, _ code: CodeSnapshot) async throws(CrossingError)
    func undoUnnotedCommitOnMac(_ agent: CrossingAgent) async throws(CrossingError) -> String?
    func sendCode(_ agent: CrossingAgent, _ code: CodeSnapshot) async throws(CrossingError) -> MacCheckout
    func undoSendCode(_ agent: CrossingAgent, _ code: CodeSnapshot, _ was: MacCheckout) async throws(CrossingError)
    func startOnWindows(_ agent: CrossingAgent) async throws(CrossingError)
    func stopOnWindows(_ agent: CrossingAgent) async throws(CrossingError)
    func finishReturn(_ agent: CrossingAgent, _ code: CodeSnapshot) async -> [String]
}

extension CrossingOps {
    public func sendToWindows(_ file: CrossingFile) async throws(CrossingError) -> Bool { try await moveToWindows(file) }
    public func leaveResults(_ file: CrossingFile, onWindows: Bool) async -> String? { nil }
    public func freeOldSeatOnMac(_ agent: CrossingAgent) async {}
    public func holdSeatOnMac(_ agent: CrossingAgent) async throws(CrossingError) -> String? { nil }
    public func bindSeatOnMac(_ agent: CrossingAgent, token: String) async throws(CrossingError) {}
}

public actor CrossingEngine {
    let ops: any CrossingOps
    let store: CrossingStore
    let seatTimeout: Duration
    let seatPoll: Duration
    let clock: WaitClock
    let now: @Sendable () -> Date
    let sleepGuard: SleepGuard?
    let stayHere: @Sendable () throws -> StayHereList
    let leftovers: URL
    var busy: Set<String> = []

    public static let minimumKiwi = KiwiVersion(2026, 12, 9)

    public static var defaultLeftovers: URL { URL.applicationSupportDirectory.appending(path: "KiwiBridge/sobras") }

    public init(
        ops: any CrossingOps, store: CrossingStore = CrossingStore(),
        seatTimeout: Duration = .seconds(180), seatPoll: Duration = .seconds(2), clock: WaitClock = .real,
        now: @escaping @Sendable () -> Date = { Date() }, sleepGuard: SleepGuard? = nil,
        stayHere: @escaping @Sendable () throws -> StayHereList = { try StayHereStore().load() },
        leftovers: URL = CrossingEngine.defaultLeftovers
    ) {
        self.leftovers = leftovers
        self.sleepGuard = sleepGuard
        self.stayHere = stayHere
        self.ops = ops
        self.store = store
        self.seatTimeout = seatTimeout
        self.seatPoll = seatPoll
        self.clock = clock
        self.now = now
    }

    public func cross(_ agent: CrossingAgent, onEvent: (@Sendable (CrossingEvent) -> Void)? = nil) async -> Result<CrossingRecord, CrossingError> {
        let onEvent = CrossingLog.logged(agent.handle, onEvent)
        var record = CrossingRecord(agent: agent, startedAt: now())
        guard !busy.contains(agent.sessionID), store.load(agent.sessionID) == nil else {
            let error = CrossingError.refused("Esse agente já está atravessando, ou já está no Mac.", twin: false)
            onEvent?(.returned(error, undoProblems: []))
            return .failure(error)
        }
        busy.insert(agent.sessionID)
        defer { busy.remove(agent.sessionID) }
        do {
            try await forward(&record, onEvent)
            return .success(record)
        } catch {
            // In a task of its own: after a cancel, this task kills every command it runs, and the
            // undo has to run to the end.
            let snapshot = record
            let problems = await Task { await self.undo(snapshot, onEvent) }.value
            onEvent?(.returned(error, undoProblems: problems))
            return .failure(error)
        }
    }

    private func forward(_ r: inout CrossingRecord, _ onEvent: (@Sendable (CrossingEvent) -> Void)?) async throws(CrossingError) {
        let a = r.agent

        onEvent?(.step(.preflight))
        if let problem = a.problem { throw .refused(problem, twin: false) }
        if a.neverLeaves { throw .refused("O projeto \(a.project) está marcado \"nunca sai daqui\": os agentes dele não mudam de computador.", twin: false) }
        if a.seat != nil {
            let versions = try await ops.kiwiVersions()
            if let why = Self.versionProblem(windows: versions.windows, mac: versions.mac) { throw .refused(why, twin: true) }
        }
        try await checkSeats(a)
        r.files = try await ops.preflight(a)
        try await checkSeats(a)
        r.done.append(.preflight)
        onEvent?(.stepDone(.preflight))

        try await step(.holdSeat, &r, onEvent) { r in r.seatToken = try await self.ops.holdSeat(a) }
        try await step(.stopAgent, &r, onEvent) { _ in try await self.ops.stopAgent(a) }
        try await step(.commitWork, &r, onEvent) { r in r.code = try await self.ops.commitWork(a) }
        try await step(.bringCode, &r, onEvent) { r in r.macCheckout = try await self.ops.bringCode(a, r.code!) }
        for (stepName, kinds) in [
            (CrossingStep.moveConversation, [CrossingFile.Kind.conversation]),
            (.moveKey, [.key]), (.moveCursor, [.cursor, .seen]),
        ] {
            try await step(stepName, &r, onEvent) { r in
                for file in r.files where kinds.contains(file.kind) {
                    if try await self.ops.moveToMac(file) { r.moved.append(file.kind) }
                    try? self.store.save(r)
                }
            }
        }
        try await step(.startOnMac, &r, onEvent) { r in
            await self.ops.freeOldSeatOnMac(a)
            r.macHandle = try await self.ops.startOnMac(a, prompt: a.arrivalPrompt)
        }
        try await step(.waitForSeat, &r, onEvent) { _ in try await self.waitForSeat(a) }
        await arrive(&r, onEvent)
    }

    func checkSeats(_ a: CrossingAgent) async throws(CrossingError) {
        guard let why = await ops.seatProblem(a) else { return }
        throw .refused(why, twin: false)
    }

    private func arrive(_ r: inout CrossingRecord, _ onEvent: (@Sendable (CrossingEvent) -> Void)?) async {
        r.phase = .arrived
        r.arrivedAt = now()
        try? store.save(r)
        onEvent?(.step(.releaseWindows))
        r.warnings = await ops.releaseWindows(r.agent, r.code ?? CodeSnapshot(branch: "", base: ""))
        r.done.append(.releaseWindows)
        try? store.save(r)
        onEvent?(.stepDone(.releaseWindows))
        updateSleep()
        onEvent?(.arrived(r))
    }

    private func finishCrossing(_ record: CrossingRecord, _ onEvent: (@Sendable (CrossingEvent) -> Void)?) async -> [String] {
        var r = record
        switch await ops.aliveOnMac(r.agent) {
        case nil:
            return ["Não consegui ver os agentes do Mac, então a travessia do \(r.agent.handle) fica como está até a Bridge abrir de novo."]
        case false?:
            return await undo(r, onEvent)
        case true?:
            if !r.done.contains(.waitForSeat) {
                do { try await waitForSeat(r.agent) } catch { return await undo(r, onEvent) }
                r.done.append(.waitForSeat)
                try? store.save(r)
            }
            await arrive(&r, onEvent)
            return r.warnings
        }
    }

    private func step(
        _ name: CrossingStep, _ r: inout CrossingRecord, _ onEvent: (@Sendable (CrossingEvent) -> Void)?,
        _ body: (inout CrossingRecord) async throws -> Void
    ) async throws(CrossingError) {
        if Task.isCancelled { throw .cancelled }
        if !name.applies(to: r.agent) {
            r.done.append(name)
            return
        }
        onEvent?(.step(name))
        do {
            try store.save(r)
        } catch {
            throw .failed(name, "não consegui guardar o diário da travessia: \(error.localizedDescription)")
        }
        do {
            try await body(&r)
        } catch let error as CrossingError {
            throw error
        } catch {
            throw .failed(name, error.localizedDescription)
        }
        r.done.append(name)
        try? store.save(r)
        onEvent?(.stepDone(name))
    }

    private func waitForSeat(_ a: CrossingAgent) async throws(CrossingError) {
        let deadline = clock.now() + seatTimeout
        while clock.now() < deadline {
            if a.seat == nil ? await ops.aliveOnMac(a) == true : await ops.seatBound(a) { return }
            if Task.isCancelled { throw .cancelled }
            await clock.sleep(seatPoll)
        }
        guard a.seat != nil else { throw .failed(.waitForSeat, "o agente não apareceu ligado no Mac em \(Int(seatTimeout.seconds)) s") }
        throw .failed(.waitForSeat, "o agente não voltou ao canal no Mac em \(Int(seatTimeout.seconds)) s (o `kiwi join` não rodou?)")
    }

    func waitForWindowsSeat(_ a: CrossingAgent) async throws(CrossingError) {
        let deadline = clock.now() + seatTimeout
        while clock.now() < deadline {
            if await ops.seatBoundOnWindows(a) { return }
            if Task.isCancelled { throw .cancelled }
            await clock.sleep(seatPoll)
        }
        throw .failedBack(.startOnWindows, "o agente não voltou ao canal no Windows em \(Int(seatTimeout.seconds)) s (o `kiwi join` não rodou?)")
    }

    private func undo(_ record: CrossingRecord, _ onEvent: (@Sendable (CrossingEvent) -> Void)?) async -> [String] {
        let undone = await undoing(record, onEvent, keepDiverged: false)
        return undone.problems + undone.warnings
    }

    private func undoing(
        _ record: CrossingRecord, _ onEvent: (@Sendable (CrossingEvent) -> Void)?, keepDiverged: Bool
    ) async -> (problems: [String], kept: String?, warnings: [String]) {
        var r = record
        var kept: String?
        var warnings: [String] = []
        var problems: [String] = []
        let a = r.agent
        let running = CrossingStep.allCases.first { !r.done.contains($0) }
        let started = r.done + (running.map { r.phase == .crossing && $0 != .preflight && $0 != .stopAgent ? [$0] : [] } ?? [])
        let undone = Set(r.undone ?? [])
        let steps = started.reversed().filter { !undone.contains($0) }
        if !keepDiverged, steps.contains(.moveConversation), let why = await undoBlocker(r) {
            try? store.save(r)
            return ([why], nil, [])
        }
        for name in steps {
            if name.applies(to: a) { onEvent?(.undoing(name)) }
            do {
                switch name {
                case .preflight, .waitForSeat, .releaseWindows:
                    break
                case .holdSeat:
                    if let token = r.seatToken { try await ops.giveSeatBack(a, token: token) }
                case .stopAgent:
                    try await ops.restartAgent(a)
                case .commitWork:
                    guard name.applies(to: a) else { break }
                    let warning = if let code = r.code { try await ops.undoCommit(a, code) } else { try await ops.undoUnnotedCommit(a) }
                    if let warning { warnings.append(warning) }
                case .bringCode:
                    if let code = r.code, let was = r.macCheckout { try await ops.undoBringCode(a, code, was) }
                case .moveConversation, .moveKey, .moveCursor:
                    let kinds: [CrossingFile.Kind] = name == .moveConversation ? [.conversation] : name == .moveKey ? [.key] : [.cursor, .seen]
                    for file in r.files.reversed() where kinds.contains(file.kind) && r.moved.contains(file.kind) {
                        if keepDiverged, file.kind == .conversation, try await ops.conversationRelation(file) == .diverged {
                            kept = try keepLeftover(file.macPath, sessionID: a.sessionID)
                        } else {
                            _ = try await ops.moveToWindows(file)
                            if file.kind == .conversation, let left = await ops.leaveResults(file, onWindows: false) { warnings.append(left) }
                        }
                        r.moved.removeAll { $0 == file.kind }
                        try? store.save(r)
                    }
                case .startOnMac:
                    if let handle = r.macHandle { await ops.stopOnMac(handle) }
                }
                r.undone = (r.undone ?? []) + [name]
                try? store.save(r)
            } catch {
                problems.append(error.description)
            }
        }
        if problems.isEmpty {
            store.delete(a.sessionID)
        } else {
            try? store.save(r)
        }
        return (problems, kept, warnings)
    }

    public func recover(onEvent: (@Sendable (String, CrossingEvent) -> Void)? = nil) async -> [String: [String]] {
        var result: [String: [String]] = [:]
        let records = store.all().filter { !busy.contains($0.agent.sessionID) }
        busy.formUnion(records.map(\.agent.sessionID))
        for record in records {
            let id = record.agent.sessionID
            defer { busy.remove(id) }
            switch record.phase {
            case .crossing where record.done.contains(.startOnMac) && (record.undone ?? []).isEmpty:
                result[id] = await finishCrossing(record) { onEvent?(id, $0) }
            case .crossing:
                BridgeLog.write(.info, .ponte, "\(record.agent.handle) · a travessia ficou pela metade: desfazendo")
                result[id] = await undo(record, CrossingLog.logged(record.agent.handle) { onEvent?(id, $0) })
            case .returning:
                result[id] = await recoverReturn(record)
            case .arrived:
                break
            }
        }
        updateSleep()
        return result
    }

    public func stuck() -> [CrossingRecord] {
        store.all().filter { $0.phase == .crossing && !busy.contains($0.agent.sessionID) }
    }

    public func leaveOnWindows(_ sessionID: String) async -> LeftOnWindows {
        guard !busy.contains(sessionID), let r = store.load(sessionID), r.phase == .crossing else {
            return LeftOnWindows(kept: nil, problems: ["Essa travessia não está mais presa: abra a Ponte de novo."])
        }
        busy.insert(sessionID)
        defer { busy.remove(sessionID) }
        let undone = await undoing(r, nil, keepDiverged: true)
        updateSleep()
        return LeftOnWindows(kept: undone.kept, problems: undone.problems, warnings: undone.warnings)
    }

    func undoBlocker(_ r: CrossingRecord) async -> String? {
        guard let file = r.files.first(where: { $0.kind == .conversation }) else { return nil }
        do {
            guard try await ops.conversationRelation(file) == .diverged else { return nil }
        } catch {
            return "Não desfiz nada: \(error.description)"
        }
        return "Não desfiz nada: a conversa do \(r.agent.handle) mudou no Mac e no Windows depois da travessia, e desfazer perderia turnos de um dos lados."
    }

    private func keepLeftover(_ path: String, sessionID: String) throws(CrossingError) -> String? {
        let fm = FileManager.default
        guard fm.fileExists(atPath: path) else { return nil }
        let destination = leftovers.appending(path: "\(sessionID)-\(Int(now().timeIntervalSince1970)).jsonl")
        do {
            try fm.createDirectory(at: leftovers, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
            let results = (path as NSString).deletingPathExtension
            if SideFolder.kind(results) != nil { try fm.moveItem(atPath: results, toPath: destination.deletingPathExtension().path) }
            try fm.moveItem(atPath: path, toPath: destination.path)
        } catch {
            throw .failed(.moveConversation, "não consegui guardar a conversa do Mac em \(leftovers.path): \(error.localizedDescription)")
        }
        return destination.path
    }

    func updateSleep() {
        sleepGuard?.update(migratedAgents: store.all().count { $0.phase != .crossing })
    }

    static func versionProblem(windows: String, mac: String) -> String? {
        guard let w = KiwiVersion(windows), let m = KiwiVersion(mac) else {
            return "Não reconheci a versão do kiwi (Windows: \(windows.prefix(20)), Mac: \(mac.prefix(20)))."
        }
        if w < minimumKiwi || m < minimumKiwi {
            return "O kiwi precisa ser \(minimumKiwi) ou mais novo nos dois computadores (Windows: \(w), Mac: \(m))."
        }
        return nil
    }
}

public struct KiwiVersion: Sendable, Comparable, CustomStringConvertible {
    public let parts: [Int]

    public init(_ year: Int, _ month: Int, _ day: Int) { parts = [year, month, day] }

    public init?(_ text: String) {
        let word = text.split(whereSeparator: { $0.isWhitespace }).first { $0.first?.isNumber == true } ?? ""
        let numbers = word.split(separator: ".").map { Int($0) }
        guard numbers.count >= 3, numbers.allSatisfy({ $0 != nil }) else { return nil }
        parts = numbers.map { $0! }
    }

    public static func < (a: Self, b: Self) -> Bool { a.parts.lexicographicallyPrecedes(b.parts) }
    public var description: String { parts.map(String.init).joined(separator: ".") }
}
