import Foundation
import Synchronization
import Testing
@testable import BridgeCore

final class FakeCrossingOps: CrossingOps {
    struct State {
        var calls: [String] = []
        var cancelledCalls: [String] = []
        var failing: Set<String> = []
        var aliveOnMac: Bool? = true
        var relation: ConversationRelation?
        var commitWarning: String?
        var aliveOnWindows: [Bool?] = []
        var options: [String]? = ["--model", "haiku"]
        var resumedWith: [[String]?] = []
        var seatsRefused = false
        var dying: [Bool?] = []
        var onPause: (@Sendable () -> Void)?
    }
    let state = Mutex(State())
    var calls: [String] { state.withLock { $0.calls } }
    var cancelledCalls: [String] { state.withLock { $0.cancelledCalls } }

    init(failing: Set<String> = []) { state.withLock { $0.failing = failing } }

    private func call(_ name: String, _ step: CrossingStep = .preflight) throws(CrossingError) {
        let fail = state.withLock { s in
            s.calls.append(name)
            if Task.isCancelled { s.cancelledCalls.append(name) }
            return s.failing.contains(name)
        }
        if fail { throw .failed(step, "\(name) falhou (teste)") }
    }

    static let files = [
        CrossingFile(kind: .conversation, windowsPath: "/w/c.jsonl", macPath: "/m/c.jsonl"),
        CrossingFile(kind: .key, windowsPath: ".kiwi/k.json", macPath: "/m/k.json"),
        CrossingFile(kind: .cursor, windowsPath: ".kiwi/c", macPath: "/m/c", optional: true),
        CrossingFile(kind: .seen, windowsPath: ".kiwi/c.seen", macPath: "/m/c.seen", optional: true),
    ]

    func preflight(_ agent: CrossingAgent) async throws(CrossingError) -> [CrossingFile] {
        try call("preflight")
        return Self.files.filter { $0.kind == .conversation }
    }
    func giveOldSeatBack(_ seat: ParkedSeat, _ agent: CrossingAgent, on device: SessionDevice) async -> SessionError? {
        try? call("giveBack:\(device.rawValue):\(seat.channel):\(seat.handle):\(seat.token ?? "")")
        return state.withLock { $0.seatsRefused } ? .failed("recusado (teste)") : nil
    }
    func keptOptions(_ agent: CrossingAgent, on device: SessionDevice) async -> [String]? { state.withLock { $0.options } }
    func stopAgent(_ agent: CrossingAgent, takesOff: Bool) async throws(CrossingError) -> Bool {
        try call("stop", .stopAgent)
        return !takesOff
    }
    func aliveOnWindows(_ agent: CrossingAgent) async -> Bool? {
        state.withLock { s in
            s.calls.append("aliveWin?")
            return s.aliveOnWindows.isEmpty ? false : s.aliveOnWindows.removeFirst()
        }
    }
    func restartAgent(_ agent: CrossingAgent, options: [String]?) async throws(CrossingError) {
        state.withLock { $0.resumedWith.append(options) }
        try call("restart", .stopAgent)
    }
    func commitWork(_ agent: CrossingAgent) async throws(CrossingError) -> CodeSnapshot {
        try call("commit", .commitWork)
        return CodeSnapshot(branch: "t1-x", base: String(repeating: "a", count: 40), wip: String(repeating: "b", count: 40))
    }
    func undoCommit(_ agent: CrossingAgent, _ code: CodeSnapshot) async throws(CrossingError) -> String? {
        try call("undoCommit", .commitWork)
        return state.withLock { $0.commitWarning }
    }
    func undoUnnotedCommit(_ agent: CrossingAgent) async throws(CrossingError) -> String? {
        try call("undoUnnoted", .commitWork)
        return state.withLock { $0.commitWarning }
    }
    func undoUnnotedCommitOnMac(_ agent: CrossingAgent) async throws(CrossingError) -> String? {
        try call("undoUnnotedMac")
        return state.withLock { $0.commitWarning }
    }
    func bringCode(_ agent: CrossingAgent, _ code: CodeSnapshot) async throws(CrossingError) -> MacCheckout {
        try call("bring", .bringCode)
        return MacCheckout(head: "refs/heads/main")
    }
    func undoBringCode(_ agent: CrossingAgent, _ code: CodeSnapshot, _ was: MacCheckout) async throws(CrossingError) -> String? {
        try call("undoBring", .bringCode)
        return nil
    }
    func moveToMac(_ file: CrossingFile) async throws(CrossingError) -> Bool {
        try call("toMac:\(file.kind.rawValue)", .moveConversation)
        return file.kind != .seen
    }
    func moveToWindows(_ file: CrossingFile) async throws(CrossingError) -> Bool {
        try call("toWindows:\(file.kind.rawValue)", .moveConversation)
        return true
    }
    func startOnMac(_ agent: CrossingAgent, prompt: String, options: [String]?) async throws(CrossingError) -> String {
        state.withLock { $0.resumedWith.append(options) }
        try call(prompt == agent.arrivalPrompt ? "start" : "startStayed", .startOnMac)
        return "block:4242"
    }
    func releaseWindows(_ agent: CrossingAgent, _ code: CodeSnapshot) async -> [String] {
        try? call("release")
        return []
    }
    func aliveOnMac(_ agent: CrossingAgent) async -> Bool? {
        state.withLock { s in
            s.calls.append("alive?")
            return s.dying.isEmpty ? s.aliveOnMac : s.dying.removeFirst()
        }
    }
    func conversationRelation(_ file: CrossingFile) async throws(CrossingError) -> ConversationRelation? { state.withLock { $0.relation } }

    func returnPreflight(_ record: CrossingRecord) async throws(CrossingError) { try call("backPreflight") }
    func pauseOnMac(_ record: CrossingRecord, takesOff: Bool) async throws(CrossingError) -> Bool {
        state.withLock { $0.onPause }?()
        try call("pauseMac")
        if Task.isCancelled { throw .cancelled }
        return !takesOff
    }
    func commitOnMac(_ agent: CrossingAgent) async throws(CrossingError) -> CodeSnapshot {
        try call("commitMac")
        return CodeSnapshot(branch: "t1-x", base: String(repeating: "c", count: 40), wip: String(repeating: "d", count: 40))
    }
    func undoCommitOnMac(_ agent: CrossingAgent, _ code: CodeSnapshot) async throws(CrossingError) { try call("undoCommitMac") }
    func sendCode(_ agent: CrossingAgent, _ code: CodeSnapshot) async throws(CrossingError) -> MacCheckout {
        try call("send")
        return MacCheckout(head: "refs/heads/t1-x", branchWas: String(repeating: "a", count: 40))
    }
    func undoSendCode(_ agent: CrossingAgent, _ code: CodeSnapshot, _ was: MacCheckout) async throws(CrossingError) -> String? {
        try call("undoSend")
        return nil
    }
    func startOnWindows(_ agent: CrossingAgent) async throws(CrossingError) { try call("startWin") }
    func stopOnWindows(_ agent: CrossingAgent) async throws(CrossingError) { try call("stopWin") }
    func finishReturn(_ agent: CrossingAgent, _ code: CodeSnapshot) async -> [String] {
        try? call("finish")
        return []
    }
}

final class Events: Sendable {
    private let list = Mutex<[CrossingEvent]>([])
    var all: [CrossingEvent] { list.withLock { $0 } }
    func add(_ e: CrossingEvent) { list.withLock { $0.append(e) } }
}

let crossingAgent = CrossingAgent(
    handle: "b1",
    sessionID: "7f3c2a10-0000-4000-8000-0000000000b1", pid: 2101, project: "side-project", macFolder: "/Users/dev/code/side-project",
    tab: "b1")

func tempCrossingStore() throws -> (CrossingStore, URL) {
    let dir = FileManager.default.temporaryDirectory.appending(path: "kb-crossing-\(UUID().uuidString)")
    return (CrossingStore(folder: dir.appending(path: "crossings")), dir)
}

func engine(_ ops: FakeCrossingOps, _ store: CrossingStore, timeout: Duration = .seconds(5), clock: WaitClock = .stepped) -> CrossingEngine {
    CrossingEngine(ops: ops, store: store, awakeTimeout: timeout, awakePoll: .milliseconds(5), clock: clock)
}

let forward = ["preflight", "stop", "commit", "bring", "toMac:conversation", "start", "alive?", "release"]

@Suite struct CrossingEngineTests {
    @Test func happyPathMovesEverythingAndKeepsTheOptions() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps()
        let events = Events()
        let result = await engine(ops, store).cross(crossingAgent) { events.add($0) }

        let record = try result.get()
        #expect(ops.calls == forward)
        #expect(record.phase == .arrived)
        #expect(record.done == CrossingStep.allCases)
        #expect(record.moved == [.conversation])
        #expect(record.macHandle == "block:4242")
        if case .arrived = events.all.last {} else { Issue.record("no arrived event") }

        let saved = try #require(store.load(crossingAgent.sessionID))
        #expect(saved.options == ["--model", "haiku"] && saved.mayWake == false && saved.seatToken == nil)
        #expect(saved.phase == .arrived)
        let file = store.folder.appending(path: "\(crossingAgent.sessionID).json").path
        #expect(try FileManager.default.attributesOfItem(atPath: file)[.posixPermissions] as? Int == 0o600)
        #expect(try FileManager.default.attributesOfItem(atPath: store.folder.path)[.posixPermissions] as? Int == 0o700)
    }

    @Test(arguments: [
        ("stop", ["preflight", "stop", "aliveWin?", "restart"]),
        ("commit", ["preflight", "stop", "commit", "undoUnnoted", "restart"]),
        ("toMac:conversation", ["preflight", "stop", "commit", "bring", "toMac:conversation", "undoBring", "undoCommit", "restart"]),
        (
            "start",
            ["preflight", "stop", "commit", "bring", "toMac:conversation", "start", "pauseMac", "toWindows:conversation", "undoBring", "undoCommit", "restart"]
        ),
    ])
    func failureUndoesInReverse(failing: String, expected: [String]) async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps(failing: [failing])
        let result = await engine(ops, store).cross(crossingAgent)

        guard case .failure(.failed) = result else { Issue.record("expected a failure, got \(result)"); return }
        #expect(ops.calls == expected)
        #expect(ops.state.withLock { $0.resumedWith.last } == ["--model", "haiku"])
        #expect(store.load(crossingAgent.sessionID) == nil)
    }

    @Test func agentThatNeverWakesIsStoppedOnTheMacAndSentBack() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps()
        ops.state.withLock { $0.aliveOnMac = false }
        let result = await engine(ops, store, timeout: .milliseconds(60)).cross(crossingAgent)

        guard case .failure(.failed(.confirmAwake, _)) = result else { Issue.record("expected confirmAwake, got \(result)"); return }
        let undo = Array(ops.calls.drop { $0 != "pauseMac" })
        #expect(undo == ["pauseMac", "toWindows:conversation", "undoBring", "undoCommit", "restart"])
    }

    @Test func cancelUndoesOutsideTheCancelledTask() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps()
        ops.state.withLock { $0.aliveOnMac = false }
        let e = engine(ops, store, clock: .stopped)
        let task = Task { await e.cross(crossingAgent) }
        while !ops.calls.contains("alive?") { try await Task.sleep(for: .milliseconds(5)) }
        task.cancel()
        let result = await task.value

        #expect(result.failureValue == .cancelled)
        #expect(ops.calls.last == "restart")
        #expect(ops.cancelledCalls.allSatisfy { $0 == "alive?" })
        #expect(store.load(crossingAgent.sessionID) == nil)
    }

    @Test func failedStopNeverStartsASecondCopy() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps(failing: ["stop"])
        ops.state.withLock { $0.aliveOnWindows = Array(repeating: true, count: 100) }
        _ = await engine(ops, store).cross(crossingAgent)
        #expect(!ops.calls.contains("restart"))
    }

    @Test func whoCannotBeStoppedOnTheMacIsNotStartedOnTheWindows() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps(failing: ["start", "pauseMac"])
        let events = Events()
        let mover = engine(ops, store)
        _ = await mover.cross(crossingAgent) { events.add($0) }

        guard case .returned(_, let problems) = events.all.last else { Issue.record("no returned event"); return }
        #expect(problems.last == CrossingEngine.notWoken(crossingAgent, on: .windows, whileOn: .mac) && problems.count == 2)
        #expect(ops.calls.last == "pauseMac")
        #expect(store.load(crossingAgent.sessionID)?.moved == [.conversation])

        ops.state.withLock { $0.failing = [] }
        #expect(await mover.recover()[crossingAgent.sessionID] == [])
        #expect(ops.calls.last == "restart" && store.load(crossingAgent.sessionID) == nil)
    }

    @Test func undoThatFailsKeepsTheJournalForAPerson() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps(failing: ["start", "toWindows:conversation"])
        let events = Events()
        _ = await engine(ops, store).cross(crossingAgent) { events.add($0) }

        guard case .returned(_, let problems) = events.all.last else { Issue.record("no returned event"); return }
        #expect(problems.count == 1)
        #expect(problems[0].contains("toWindows:conversation"))
        #expect(ops.calls.suffix(2) == ["undoCommit", "restart"])
        let kept = try #require(store.load(crossingAgent.sessionID))
        #expect(kept.moved == [.conversation])
    }

    @Test func neverLeavesAndBadFieldsTouchNothing() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        var never = crossingAgent
        never.neverLeaves = true
        var bad = crossingAgent
        bad.project = "../etc"
        var badSession = crossingAgent
        badSession.sessionID = "x; rm -rf ~"
        for agent in [never, bad, badSession] {
            let ops = FakeCrossingOps()
            let result = await engine(ops, store).cross(agent)
            guard case .failure(.refused(_, twin: false)) = result else { Issue.record("expected refused, got \(result)"); continue }
            #expect(ops.calls.isEmpty)
        }
    }

    @Test func recoverUndoesHalfwayCrossingsAndLeavesArrivedOnes() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        var halfway = CrossingRecord(agent: crossingAgent)
        halfway.done = [.preflight, .stopAgent]
        try store.save(halfway)
        var other = crossingAgent
        other.sessionID = "11111111-0000-4000-8000-000000000002"
        var arrived = CrossingRecord(agent: other)
        arrived.phase = .arrived
        try store.save(arrived)

        let ops = FakeCrossingOps()
        let result = await engine(ops, store).recover()
        #expect(ops.calls == ["undoUnnoted", "restart"])
        #expect(result[crossingAgent.sessionID] == [])
        #expect(store.load(crossingAgent.sessionID) == nil)
        #expect(store.load(other.sessionID)?.phase == .arrived)
    }

    @Test func arrivalPromptTellsTheAgentWhereItIs() {
        let prompt = crossingAgent.arrivalPrompt
        #expect(prompt.contains("/Users/dev/code/side-project"))
        #expect(!prompt.contains("kiwi") && !prompt.contains("canal"))
    }

    @Test func noCrossingMessageAssumesATask() {
        let messages = [crossingAgent.arrivalPrompt, crossingAgent.returnPrompt, crossingAgent.stayedPrompt, NativeCrossingOps.stayedMessage(crossingAgent)]
        for message in messages {
            #expect(!message.contains("tarefa"), "\(message)")
            #expect(message.contains("continue de onde parou") || message.contains("Continue de onde parou"), "\(message)")
        }
    }
}

extension Result {
    var failureValue: Failure? { if case .failure(let f) = self { f } else { nil } }
}

final class ScriptedCommands: CommandRunner {
    struct Call { let executable: String; let arguments: [String]; let stdin: Data? }
    private let state: Mutex<(rules: [(String, CommandResult)], calls: [Call])>
    init(_ rules: [(String, CommandResult)]) { state = Mutex((rules, [])) }
    var calls: [Call] { state.withLock { $0.calls } }

    func run(_ executable: String, _ arguments: [String], stdin: Data?, timeout: Duration, onLine: (@Sendable (String) -> Void)?) async -> CommandResult {
        state.withLock { s in
            s.calls.append(Call(executable: executable, arguments: arguments, stdin: stdin))
            let line = ([executable] + arguments).joined(separator: " ")
            return s.rules.first { line.contains($0.0) }?.1 ?? CommandResult(exitCode: 99, stderr: "sem regra: \(line.prefix(80))")
        }
    }
}

func liveOps(_ runner: ScriptedCommands, home: String) -> MacCrossingSide {
    MacCrossingSide(runner: runner, mac: MacPaths(home: home))
}

@Suite struct MacCrossingSideTests {
    @Test func claudeNames() {
        #expect(MacCrossingSide.claudeProjectFolder("/Users/dev/code/side-project") == "-Users-dev-code-side-project")
    }

}

@Suite struct MigratedTests {
    func arrived(handle: String?) -> CrossingRecord {
        var record = CrossingRecord(agent: crossingAgent)
        record.phase = .arrived
        record.macHandle = handle
        return record
    }

    func mac(_ shortID: String, conversation: String) -> Agent {
        Agent(pid: 3101, block: Agent.macSessionPrefix + shortID, claudeSessionID: conversation, cwd: "/Users/dev/code/side-project", args: "")
    }

    @Test func aSessionThatCameByTheNativeCrossingIsFoundByItsConversation() {
        let came = mac("7f3c2a10", conversation: crossingAgent.sessionID)
        let other = mac("0b9e4d21", conversation: "0b9e4d21-0000-4000-8000-000000000000")

        let found = CrossingRecord.migrated([other, came], arrived: [arrived(handle: "7f3c2a10")])

        #expect(found.map(\.agent) == [came])
        #expect(found.map(\.record.agent.sessionID) == [crossingAgent.sessionID])
    }

    @Test func onlyOneThatIsAliveKeepsTheMacAwake() {
        var came = mac("7f3c2a10", conversation: crossingAgent.sessionID)
        let records = [arrived(handle: "7f3c2a10")]
        #expect(came.runningSeconds == nil)
        #expect(CrossingRecord.guests([came], arrived: records) == 1)
        came.pid = 0
        #expect(CrossingRecord.guests([came], arrived: records) == 0)
        came.pid = 3101
        came.runningSeconds = 12
        #expect(CrossingRecord.guests([came], arrived: records) == 1)
        #expect(CrossingRecord.guests(nil, arrived: records) == nil)
        #expect(CrossingRecord.guests(nil, arrived: []) == 0)
    }

    @Test func theMacHandleFindsItWhenTheListHasNoConversation() {
        let came = mac("9a8b7c6d", conversation: "")

        #expect(CrossingRecord.migrated([came], arrived: [arrived(handle: "9a8b7c6d")]).map(\.agent) == [came])
        #expect(CrossingRecord.migrated([came], arrived: [arrived(handle: nil)]).isEmpty)
        #expect(CrossingRecord.migrated([came], arrived: [arrived(handle: "")]).isEmpty)
        #expect(CrossingRecord.migrated([mac("", conversation: "")], arrived: [arrived(handle: "")]).isEmpty)
    }

    @Test func theSameConversationOpenInATerminalIsNotOfferedTheWayBack() {
        let open = Agent(
            pid: 3102, block: Agent.terminalSessionPrefix + "7f3c2a10", claudeSessionID: crossingAgent.sessionID,
            cwd: "/Users/dev/code/side-project", args: "")

        #expect(CrossingRecord.migrated([open], arrived: [arrived(handle: "7f3c2a10")]).isEmpty)
        #expect(!arrived(handle: "7f3c2a10").brought(open))
    }

    @Test func aMacSessionThatDidNotCrossIsNotMigrated() {
        let local = mac("0b9e4d21", conversation: "0b9e4d21-0000-4000-8000-000000000000")

        #expect(CrossingRecord.migrated([local], arrived: [arrived(handle: "7f3c2a10")]).isEmpty)
        #expect(CrossingRecord.migrated([local], arrived: []).isEmpty)
    }
}
