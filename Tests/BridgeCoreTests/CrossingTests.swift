import Foundation
import Synchronization
import Testing
@testable import BridgeCore

final class FakeCrossingOps: CrossingOps {
    struct State {
        var calls: [String] = []
        var cancelledCalls: [String] = []
        var failing: Set<String> = []
        var seatAfter = 1
        var seatPolls = 0
        var versions = ("2026.12.9", "2026.12.9")
        var aliveOnMac: Bool? = true
        var relation: ConversationRelation?
        var commitWarning: String?
        var seatProblems: [String?] = []
        var joined: [JoinedSeat?] = []
        var seatOnWindows = true
        var dying: [Bool?] = []
        var onPause: (@Sendable () -> Void)?
    }
    let state = Mutex(State())
    var calls: [String] { state.withLock { $0.calls } }
    var cancelledCalls: [String] { state.withLock { $0.cancelledCalls } }

    init(failing: Set<String> = [], seatAfter: Int = 1, versions: (String, String) = ("2026.12.9", "2026.12.9")) {
        state.withLock {
            $0.failing = failing
            $0.seatAfter = seatAfter
            $0.versions = versions
        }
    }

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

    func kiwiVersions() async throws(CrossingError) -> (windows: String, mac: String) {
        try call("versions")
        return state.withLock { $0.versions }
    }
    func preflight(_ agent: CrossingAgent) async throws(CrossingError) -> [CrossingFile] {
        try call("preflight")
        return Self.files.filter { agent.seat != nil || $0.kind == .conversation }
    }
    func joinedSeat(_ agent: CrossingAgent) async throws(CrossingError) -> JoinedSeat? {
        guard agent.seat == nil else { return nil }
        return state.withLock { s in
            s.calls.append("joined?")
            return s.joined.count > 1 ? s.joined.removeFirst() : s.joined.first ?? nil
        }
    }
    func seatBoundOnWindows(_ agent: CrossingAgent) async -> Bool {
        state.withLock { s in
            s.calls.append("winSeat?")
            return s.seatOnWindows
        }
    }
    func holdSeatOnMac(_ agent: CrossingAgent) async throws(CrossingError) -> String? {
        guard agent.joinedOnMac else { return nil }
        try call("holdMac:\(agent.handle)")
        return "tok-mac-0123456789abcdef"
    }
    func bindSeatOnMac(_ agent: CrossingAgent, token: String) async throws(CrossingError) { try call("bindMac:\(token)") }
    func seatProblem(_ agent: CrossingAgent) async -> String? {
        guard agent.seat == nil else { return nil }
        return state.withLock { s in
            s.calls.append("seated?")
            return s.seatProblems.isEmpty ? nil : s.seatProblems.removeFirst()
        }
    }
    func holdSeat(_ agent: CrossingAgent) async throws(CrossingError) -> String {
        try call("hold", .holdSeat)
        return "token-0123456789abcdefghij"
    }
    func giveSeatBack(_ agent: CrossingAgent, token: String) async throws(CrossingError) { try call("giveBack:\(token)", .holdSeat) }
    func stopAgent(_ agent: CrossingAgent) async throws(CrossingError) { try call("stop", .stopAgent) }
    func restartAgent(_ agent: CrossingAgent) async throws(CrossingError) { try call("restart", .stopAgent) }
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
    func undoBringCode(_ agent: CrossingAgent, _ code: CodeSnapshot, _ was: MacCheckout) async throws(CrossingError) { try call("undoBring", .bringCode) }
    func moveToMac(_ file: CrossingFile) async throws(CrossingError) -> Bool {
        try call("toMac:\(file.kind.rawValue)", .moveKey)
        return file.kind != .seen
    }
    func moveToWindows(_ file: CrossingFile) async throws(CrossingError) -> Bool {
        try call("toWindows:\(file.kind.rawValue)", .moveKey)
        return true
    }
    func startOnMac(_ agent: CrossingAgent, prompt: String) async throws(CrossingError) -> String {
        try call(prompt == agent.arrivalPrompt ? "start" : "startStayed", .startOnMac)
        return "block:4242"
    }
    func stopOnMac(_ handle: String) async { try? call("stopMac:\(handle)") }
    func seatBound(_ agent: CrossingAgent) async -> Bool {
        state.withLock { s in
            s.calls.append("seat?")
            s.seatPolls += 1
            return s.seatPolls >= s.seatAfter
        }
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
    func pauseOnMac(_ record: CrossingRecord) async throws(CrossingError) {
        state.withLock { $0.onPause }?()
        try call("pauseMac")
        if Task.isCancelled { throw .cancelled }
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
    func undoSendCode(_ agent: CrossingAgent, _ code: CodeSnapshot, _ was: MacCheckout) async throws(CrossingError) { try call("undoSend") }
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
    seat: CrossingSeat(channelCode: "mc2-abcDEF_123-xyz", roomId: "a0b7a4006390", windowsAlias: "side-project", macAlias: "side-project"),
    sessionID: "7f3c2a10-0000-4000-8000-0000000000b1", pid: 2101, project: "side-project", macFolder: "/Users/dev/code/side-project",
    tab: "b1")

func tempCrossingStore() throws -> (CrossingStore, URL) {
    let dir = FileManager.default.temporaryDirectory.appending(path: "kb-crossing-\(UUID().uuidString)")
    return (CrossingStore(folder: dir.appending(path: "crossings")), dir)
}

func engine(_ ops: FakeCrossingOps, _ store: CrossingStore, seatTimeout: Duration = .seconds(5), clock: WaitClock = .stepped) -> CrossingEngine {
    CrossingEngine(ops: ops, store: store, seatTimeout: seatTimeout, seatPoll: .milliseconds(5), clock: clock)
}

let forward = [
    "versions", "preflight", "hold", "stop", "commit", "bring", "toMac:conversation", "toMac:key",
    "toMac:cursor", "toMac:seen", "start", "seat?", "release",
]

@Suite struct CrossingEngineTests {
    @Test func happyPathMovesEverythingAndKeepsTheToken() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps()
        let events = Events()
        let result = await engine(ops, store).cross(crossingAgent) { events.add($0) }

        let record = try result.get()
        #expect(ops.calls == forward)
        #expect(record.phase == .arrived)
        #expect(record.done == CrossingStep.allCases)
        #expect(record.moved == [.conversation, .key, .cursor])
        #expect(record.macHandle == "block:4242")
        if case .arrived = events.all.last {} else { Issue.record("no arrived event") }

        let saved = try #require(store.load(crossingAgent.sessionID))
        #expect(saved.seatToken == "token-0123456789abcdefghij")
        #expect(saved.phase == .arrived)
        let file = store.folder.appending(path: "\(crossingAgent.sessionID).json").path
        #expect(try FileManager.default.attributesOfItem(atPath: file)[.posixPermissions] as? Int == 0o600)
        #expect(try FileManager.default.attributesOfItem(atPath: store.folder.path)[.posixPermissions] as? Int == 0o700)
    }

    @Test(arguments: [
        ("hold", ["versions", "preflight", "hold"]),
        ("stop", ["versions", "preflight", "hold", "stop", "giveBack:token-0123456789abcdefghij"]),
        ("commit", ["versions", "preflight", "hold", "stop", "commit", "undoUnnoted", "restart", "giveBack:token-0123456789abcdefghij"]),
        (
            "toMac:key",
            [
                "versions", "preflight", "hold", "stop", "commit", "bring", "toMac:conversation", "toMac:key",
                "toWindows:conversation", "undoBring", "undoCommit", "restart", "giveBack:token-0123456789abcdefghij",
            ]
        ),
        (
            "start",
            [
                "versions", "preflight", "hold", "stop", "commit", "bring", "toMac:conversation", "toMac:key", "toMac:cursor", "toMac:seen",
                "start", "toWindows:cursor", "toWindows:key", "toWindows:conversation", "undoBring", "undoCommit", "restart",
                "giveBack:token-0123456789abcdefghij",
            ]
        ),
    ])
    func failureUndoesInReverse(failing: String, expected: [String]) async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps(failing: [failing])
        let result = await engine(ops, store).cross(crossingAgent)

        guard case .failure(.failed) = result else { Issue.record("expected a failure, got \(result)"); return }
        #expect(ops.calls == expected)
        #expect(store.load(crossingAgent.sessionID) == nil)
    }

    @Test func agentThatNeverJoinsIsStoppedOnTheMacAndSentBack() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps(seatAfter: .max)
        let result = await engine(ops, store, seatTimeout: .milliseconds(60)).cross(crossingAgent)

        guard case .failure(.failed(.waitForSeat, _)) = result else { Issue.record("expected waitForSeat, got \(result)"); return }
        let undo = Array(ops.calls.drop { $0 != "stopMac:block:4242" })
        #expect(
            undo == [
                "stopMac:block:4242", "toWindows:cursor", "toWindows:key", "toWindows:conversation", "undoBring", "undoCommit",
                "restart", "giveBack:token-0123456789abcdefghij",
            ])
    }

    @Test func cancelUndoesOutsideTheCancelledTask() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps(seatAfter: .max)
        let e = engine(ops, store, clock: .stopped)
        let task = Task { await e.cross(crossingAgent) }
        while !ops.calls.contains("seat?") { try await Task.sleep(for: .milliseconds(5)) }
        task.cancel()
        let result = await task.value

        #expect(result.failureValue == .cancelled)
        #expect(ops.calls.last == "giveBack:token-0123456789abcdefghij")
        #expect(ops.cancelledCalls.allSatisfy { $0 == "seat?" })
        #expect(store.load(crossingAgent.sessionID) == nil)
    }

    @Test func failedStopNeverStartsASecondCopy() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps(failing: ["stop"])
        _ = await engine(ops, store).cross(crossingAgent)
        #expect(!ops.calls.contains("restart"))
    }

    @Test func undoThatFailsKeepsTheJournalForAPerson() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps(failing: ["start", "toWindows:key"])
        let events = Events()
        _ = await engine(ops, store).cross(crossingAgent) { events.add($0) }

        guard case .returned(_, let problems) = events.all.last else { Issue.record("no returned event"); return }
        #expect(problems.count == 1)
        #expect(problems[0].contains("toWindows:key"))
        #expect(ops.calls.suffix(3) == ["undoCommit", "restart", "giveBack:token-0123456789abcdefghij"])
        let kept = try #require(store.load(crossingAgent.sessionID))
        #expect(kept.moved == [.key])
        #expect(kept.seatToken != nil)
    }

    @Test(arguments: [
        (("2026.12.8", "2026.12.8"), true),
        (("2026.12.8", "2026.12.12"), true),
        (("2026.12.10", "2026.12.12"), false),
        (("kiwi ?", "2026.12.9"), true),
        (("2026.12.9", "2026.12.9"), false),
        (("2027.1.2", "2027.1.2"), false),
    ])
    func kiwiVersionDecidesTwin(versions: (String, String), twin: Bool) async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps(seatAfter: 1, versions: versions)
        let result = await engine(ops, store).cross(crossingAgent)
        if twin {
            guard case .failure(.refused(_, twin: true)) = result else { Issue.record("expected twin, got \(result)"); return }
            #expect(ops.calls == ["versions"])
            #expect(store.all().isEmpty)
        } else {
            #expect((try? result.get()) != nil)
        }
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
        halfway.done = [.preflight, .holdSeat, .stopAgent]
        halfway.seatToken = "tok-halfway-0123456789"
        try store.save(halfway)
        var other = crossingAgent
        other.sessionID = "11111111-0000-4000-8000-000000000002"
        var arrived = CrossingRecord(agent: other)
        arrived.phase = .arrived
        arrived.seatToken = "tok-arrived-0123456789"
        try store.save(arrived)

        let ops = FakeCrossingOps()
        let result = await engine(ops, store).recover()
        #expect(ops.calls == ["undoUnnoted", "restart", "giveBack:tok-halfway-0123456789"])
        #expect(result[crossingAgent.sessionID] == [])
        #expect(store.load(crossingAgent.sessionID) == nil)
        #expect(store.load(other.sessionID)?.seatToken == "tok-arrived-0123456789")
    }

    @Test func arrivalPromptTellsTheAgentWhereItIsAndHowToRejoin() {
        let prompt = crossingAgent.arrivalPrompt
        #expect(prompt.contains("/Users/dev/code/side-project"))
        #expect(prompt.contains("`kiwi join mc2-abcDEF_123-xyz side-project --as b1`"))
        #expect(prompt.contains("sem `--invite`"))
        #expect(prompt.contains("como b1"))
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
    @Test func kiwiAndClaudeNames() {
        #expect(MacCrossingSide.kiwiSafe("b1") == "b1")
        #expect(MacCrossingSide.kiwiSafe("Side Project") == "~53~ide~20~~50~roject")
        #expect(MacCrossingSide.kiwiSafe("..") == "~2e~~2e~")
        #expect(MacCrossingSide.claudeProjectFolder("/Users/dev/code/side-project") == "-Users-dev-code-side-project")
    }

    @Test func seatIsBoundOnlyToThatSession() throws {
        let list = """
            {"version": 1, "seats": [{"channel": "side-project", "handle": "b1", "session": "\(crossingAgent.sessionID)", "stale": false}]}
            """
        #expect(MacCrossingSide.seatInList(list, crossingAgent) == true)
        #expect(MacCrossingSide.seatInList(list.replacingOccurrences(of: "\"b1\"", with: "\"b2\""), crossingAgent) == false)
        #expect(MacCrossingSide.seatInList("{\"version\": 2, \"seats\": []}", crossingAgent) == nil)
        #expect(MacCrossingSide.seatInList(list.replacingOccurrences(of: "\"side-project\"", with: "\"team\""), crossingAgent) == true)
        #expect(MacCrossingSide.seatInList(list.replacingOccurrences(of: crossingAgent.sessionID, with: "other"), crossingAgent) == false)

        let config = """
            {"bindings": {"/Users/dev/code/side-project": [{"alias": "side-project", "as": "b1", "session": "\(crossingAgent.sessionID)"}]}}
            """
        #expect(MacCrossingSide.seatInConfig(Data(config.utf8), crossingAgent))
        #expect(
            MacCrossingSide.seatInConfig(Data(config.replacingOccurrences(of: "\"alias\": \"side-project\"", with: "\"alias\": \"team\"").utf8), crossingAgent))
        let held = config.replacingOccurrences(of: "\"session\"", with: "\"hold\": {\"key\": \"x\"}, \"session\"")
        #expect(!MacCrossingSide.seatInConfig(Data(held.utf8), crossingAgent))
    }

    @Test func kiwiVersions() {
        #expect(KiwiVersion("2026.12.9")! < KiwiVersion("2026.12.10")!)
        #expect(KiwiVersion("kiwi 2027.1.2 (abc)")?.description == "2027.1.2")
        #expect(KiwiVersion("dev") == nil)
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
