import Foundation

/// The primitives of a crossing, one per thing that touches a computer. The live ones go over
/// `ssh win` and run on the Mac (`LiveCrossingOps`); tests use a fake. Every one that changes
/// something has its undo next to it.
public protocol CrossingOps: Sendable {
    /// `kiwi --version` on each side.
    func kiwiVersions() async throws(CrossingError) -> (windows: String, mac: String)
    /// Checks what must be true before touching anything (the key is on the Windows and not on the
    /// Mac, the Mac's checkout is clean…) and says which files move.
    func preflight(_ agent: CrossingAgent) async throws(CrossingError) -> [CrossingFile]

    /// `kiwi seat hold` on the Windows. Returns the token.
    func holdSeat(_ agent: CrossingAgent) async throws(CrossingError) -> String
    /// Undo: `kiwi seat bind` on the Windows with that token, back to the same Claude session.
    func giveSeatBack(_ agent: CrossingAgent, token: String) async throws(CrossingError)

    /// Ends the Claude process on the Windows (and waits until it's gone).
    func stopAgent(_ agent: CrossingAgent) async throws(CrossingError)
    /// Undo: starts it again in its Rex tab, with `--resume`.
    func restartAgent(_ agent: CrossingAgent) async throws(CrossingError)

    /// The uncommitted changes go in a local WIP commit on the task branch (none if it's clean).
    func commitWork(_ agent: CrossingAgent) async throws(CrossingError) -> CodeSnapshot
    /// Undo: `git reset --mixed` to the base, leaving the files as they were.
    func undoCommit(_ agent: CrossingAgent, _ code: CodeSnapshot) async throws(CrossingError)

    /// The Mac fetches the branch from the WSL, checks it out and undoes the WIP commit.
    func bringCode(_ agent: CrossingAgent, _ code: CodeSnapshot) async throws(CrossingError) -> MacCheckout
    /// Undo: the Mac's checkout as it was, without what came.
    func undoBringCode(_ agent: CrossingAgent, _ code: CodeSnapshot, _ was: MacCheckout) async throws(CrossingError)

    /// Copies to the Mac, checks the hash, deletes it on the Windows and checks it's gone there.
    /// Returns false when an optional file doesn't exist (nothing to move).
    func moveToMac(_ file: CrossingFile) async throws(CrossingError) -> Bool
    /// The same, the other way: the undo of `moveToMac`, and the way back.
    func moveToWindows(_ file: CrossingFile) async throws(CrossingError) -> Bool

    /// Opens `claude --resume` on the Mac with `prompt` (the arrival one, or "you stayed"). Returns a
    /// handle to close it.
    func startOnMac(_ agent: CrossingAgent, prompt: String) async throws(CrossingError) -> String
    func stopOnMac(_ handle: String) async

    /// True once the Mac's kiwi has the agent's seat bound to its Claude session.
    func seatBound(_ agent: CrossingAgent) async -> Bool

    /// After arrival: drops the agent from the Windows' snapshot (`pc-agents soltar`) and parks the
    /// WIP there. Never undone: the agent already runs on the Mac. Returns what didn't work.
    func releaseWindows(_ agent: CrossingAgent, _ code: CodeSnapshot) async -> [String]

    // MARK: The way back (T1041)

    /// Checks before touching anything: the files are on the Mac and not on the Windows, the
    /// Windows' checkout is clean, and its branch has nothing the Mac's doesn't.
    func returnPreflight(_ record: CrossingRecord) async throws(CrossingError)
    /// Closes the agent's Claude on the Mac and waits until it's gone. Undo: `startOnMac`.
    func pauseOnMac(_ record: CrossingRecord) async throws(CrossingError)
    /// The Mac's uncommitted changes in a local WIP commit on its branch.
    func commitOnMac(_ agent: CrossingAgent) async throws(CrossingError) -> CodeSnapshot
    func undoCommitOnMac(_ agent: CrossingAgent, _ code: CodeSnapshot) async throws(CrossingError)
    /// The Mac pushes the branch to the WSL, which checks it out and undoes the WIP. Returns how the
    /// Windows' checkout was before.
    func sendCode(_ agent: CrossingAgent, _ code: CodeSnapshot) async throws(CrossingError) -> MacCheckout
    func undoSendCode(_ agent: CrossingAgent, _ code: CodeSnapshot, _ was: MacCheckout) async throws(CrossingError)
    /// Opens Claude in its Rex tab on the Windows with `--resume` and the return prompt.
    func startOnWindows(_ agent: CrossingAgent) async throws(CrossingError)
    /// Undo: closes it again (found by its session, since it has a new pid).
    func stopOnWindows(_ agent: CrossingAgent) async throws(CrossingError)
    /// After it runs on the Windows: the WIP leaves the Mac's branch (parked in a ref), and the ref
    /// the crossing parked on the Windows goes. Never undone. Returns what didn't work.
    func finishReturn(_ agent: CrossingAgent, _ code: CodeSnapshot) async -> [String]
}

/// Runs crossings one at a time, with the journal, and undoes the ones that stop halfway.
public actor CrossingEngine {
    let ops: any CrossingOps
    let store: CrossingStore
    /// How long the agent gets to run `kiwi join` on the Mac.
    let seatTimeout: Duration
    let seatPoll: Duration
    let now: @Sendable () -> Date
    /// Keeps the Mac awake while it holds agents that came from the Windows (T1004).
    let sleepGuard: SleepGuard?
    /// The Mac's folders marked "nunca sai daqui" (T962). Throws when the list can't be read: then
    /// nothing goes back.
    let stayHere: @Sendable () throws -> StayHereList
    /// Sessions a crossing or a way back is running for: one at a time per agent.
    var busy: Set<String> = []

    /// The oldest kiwi whose insides were read for this (T819): where the key is kept and the
    /// "resumed" path of `kiwi join`. Older, or different on the two sides: the twin instead.
    public static let minimumKiwi = KiwiVersion(2026, 12, 9)

    public init(
        ops: any CrossingOps, store: CrossingStore = CrossingStore(),
        seatTimeout: Duration = .seconds(180), seatPoll: Duration = .seconds(2),
        now: @escaping @Sendable () -> Date = { Date() }, sleepGuard: SleepGuard? = nil,
        stayHere: @escaping @Sendable () throws -> StayHereList = { try StayHereStore().load() }
    ) {
        self.sleepGuard = sleepGuard
        self.stayHere = stayHere
        self.ops = ops
        self.store = store
        self.seatTimeout = seatTimeout
        self.seatPoll = seatPoll
        self.now = now
    }

    /// Moves one agent. Cancelling the calling task stops at the next step and undoes what was done.
    public func cross(_ agent: CrossingAgent, onEvent: (@Sendable (CrossingEvent) -> Void)? = nil) async -> Result<CrossingRecord, CrossingError> {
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

        // Nothing is touched (and no journal written) until the checks pass.
        onEvent?(.step(.preflight))
        if let problem = a.problem { throw .refused(problem, twin: false) }
        if a.neverLeaves { throw .refused("O projeto \(a.project) está marcado \"nunca sai daqui\": os agentes dele não mudam de computador.", twin: false) }
        let versions = try await ops.kiwiVersions()
        if let why = Self.versionProblem(windows: versions.windows, mac: versions.mac) { throw .refused(why, twin: true) }
        r.files = try await ops.preflight(a)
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
                    // Saved after each file: a crash between two files still knows where each one is.
                    try? self.store.save(r)
                }
            }
        }
        try await step(.startOnMac, &r, onEvent) { r in r.macHandle = try await self.ops.startOnMac(a, prompt: a.arrivalPrompt) }
        try await step(.waitForSeat, &r, onEvent) { _ in try await self.waitForSeat(a) }

        // Arrived. From here on nothing is undone: the agent runs on the Mac.
        r.phase = .arrived
        r.arrivedAt = now()
        try? store.save(r)
        onEvent?(.step(.releaseWindows))
        r.warnings = await ops.releaseWindows(a, r.code!)
        r.done.append(.releaseWindows)
        try? store.save(r)
        onEvent?(.stepDone(.releaseWindows))
        updateSleep()
        onEvent?(.arrived(r))
    }

    /// Runs one step: checks for a cancel first, saves the journal before and after.
    private func step(
        _ name: CrossingStep, _ r: inout CrossingRecord, _ onEvent: (@Sendable (CrossingEvent) -> Void)?,
        _ body: (inout CrossingRecord) async throws -> Void
    ) async throws(CrossingError) {
        if Task.isCancelled { throw .cancelled }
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
        let clock = ContinuousClock()
        let deadline = clock.now + seatTimeout
        while clock.now < deadline {
            if await ops.seatBound(a) { return }
            if Task.isCancelled { throw .cancelled }
            try? await Task.sleep(for: seatPoll)
        }
        throw .failed(.waitForSeat, "o agente não voltou ao canal no Mac em \(Int(seatTimeout.seconds)) s (o `kiwi join` não rodou?)")
    }

    /// Undoes what was done, last first. Keeps going past an undo that fails, and says which.
    /// The journal is deleted only when everything was undone; otherwise it stays for a person.
    private func undo(_ record: CrossingRecord, _ onEvent: (@Sendable (CrossingEvent) -> Void)?) async -> [String] {
        var r = record
        var problems: [String] = []
        let a = r.agent
        // A step that was running when it failed may have done part of its work: undo it too, from
        // what the journal recorded. Except stopping the agent: if that failed, it may still run, and
        // starting it again would make two.
        let running = CrossingStep.allCases.first { !r.done.contains($0) }
        let started = r.done + (running.map { r.phase == .crossing && $0 != .preflight && $0 != .stopAgent ? [$0] : [] } ?? [])
        for name in started.reversed() {
            onEvent?(.undoing(name))
            do {
                switch name {
                case .preflight, .waitForSeat, .releaseWindows:
                    break
                case .holdSeat:
                    if let token = r.seatToken { try await ops.giveSeatBack(a, token: token) }
                case .stopAgent:
                    try await ops.restartAgent(a)
                case .commitWork:
                    if let code = r.code { try await ops.undoCommit(a, code) }
                case .bringCode:
                    if let code = r.code, let was = r.macCheckout { try await ops.undoBringCode(a, code, was) }
                case .moveConversation, .moveKey, .moveCursor:
                    let kinds: [CrossingFile.Kind] = name == .moveConversation ? [.conversation] : name == .moveKey ? [.key] : [.cursor, .seen]
                    for file in r.files.reversed() where kinds.contains(file.kind) && r.moved.contains(file.kind) {
                        _ = try await ops.moveToWindows(file)
                        r.moved.removeAll { $0 == file.kind }
                        try? store.save(r)
                    }
                case .startOnMac:
                    if let handle = r.macHandle { await ops.stopOnMac(handle) }
                }
            } catch {
                problems.append(error.description)
            }
        }
        if problems.isEmpty {
            store.delete(a.sessionID)
        } else {
            try? store.save(r)
        }
        return problems
    }

    /// On launch: crossings the app left halfway (it quit or crashed) are undone. Arrived ones stay.
    /// A way back left halfway is undone too (the agent stays on the Mac), or finished when the agent
    /// already runs on the Windows. Returns, per session, what needs a person.
    public func recover(onEvent: (@Sendable (String, CrossingEvent) -> Void)? = nil) async -> [String: [String]] {
        var result: [String: [String]] = [:]
        for record in store.all() where !busy.contains(record.agent.sessionID) {
            let id = record.agent.sessionID
            switch record.phase {
            case .crossing:
                result[id] = await undo(record) { onEvent?(id, $0) }
            case .returning:
                result[id] = await recoverReturn(record)
            case .arrived:
                break
            }
        }
        updateSleep()
        return result
    }

    /// The agents on the Mac that came from the Windows: the Mac stays awake while there's one.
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
        if w != m {
            return "O kiwi está em versões diferentes (Windows: \(w), Mac: \(m)): atualize os dois pra mover o mesmo agente."
        }
        return nil
    }
}

/// kiwi's versions are dates: `2026.12.9`.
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
