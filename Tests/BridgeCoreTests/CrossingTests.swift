import Foundation
import Synchronization
import Testing
@testable import BridgeCore

// MARK: - Fakes

/// Records every primitive in order, and fails the ones it's told to.
final class FakeCrossingOps: CrossingOps {
    struct State {
        var calls: [String] = []
        /// Calls made from a cancelled task (an undo must never run in one).
        var cancelledCalls: [String] = []
        var failing: Set<String> = []
        var seatAfter = 1
        var seatPolls = 0
        var versions = ("2026.12.9", "2026.12.9")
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
        return Self.files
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
    func undoCommit(_ agent: CrossingAgent, _ code: CodeSnapshot) async throws(CrossingError) { try call("undoCommit", .commitWork) }
    func bringCode(_ agent: CrossingAgent, _ code: CodeSnapshot) async throws(CrossingError) -> MacCheckout {
        try call("bring", .bringCode)
        return MacCheckout(head: "refs/heads/main")
    }
    func undoBringCode(_ agent: CrossingAgent, _ code: CodeSnapshot, _ was: MacCheckout) async throws(CrossingError) { try call("undoBring", .bringCode) }
    func moveToMac(_ file: CrossingFile) async throws(CrossingError) -> Bool {
        try call("toMac:\(file.kind.rawValue)", .moveKey)
        return file.kind != .seen  // no .seen file on the Windows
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

    // The way back.
    func returnPreflight(_ record: CrossingRecord) async throws(CrossingError) { try call("backPreflight") }
    func pauseOnMac(_ record: CrossingRecord) async throws(CrossingError) { try call("pauseMac") }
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
    handle: "b1", channelCode: "mc2-abcDEF_123-xyz", roomId: "a0b7a4006390", windowsAlias: "side-project", macAlias: "side-project",
    sessionID: "7f3c2a10-0000-4000-8000-0000000000b1", pid: 2101, project: "side-project", macFolder: "/Users/dev/code/side-project",
    tab: "b1")

func tempCrossingStore() throws -> (CrossingStore, URL) {
    let dir = FileManager.default.temporaryDirectory.appending(path: "kb-crossing-\(UUID().uuidString)")
    return (CrossingStore(folder: dir.appending(path: "crossings")), dir)
}

func engine(_ ops: FakeCrossingOps, _ store: CrossingStore, seatTimeout: Duration = .seconds(5)) -> CrossingEngine {
    CrossingEngine(ops: ops, store: store, seatTimeout: seatTimeout, seatPoll: .milliseconds(5))
}

let forward = [
    "versions", "preflight", "hold", "stop", "commit", "bring", "toMac:conversation", "toMac:key",
    "toMac:cursor", "toMac:seen", "start", "seat?", "release",
]

// MARK: - Engine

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
        #expect(record.moved == [.conversation, .key, .cursor])  // no .seen on the Windows
        #expect(record.macHandle == "block:4242")
        if case .arrived = events.all.last {} else { Issue.record("no arrived event") }

        // The journal stays for the way back, with the token, readable only by its owner (#851).
        let saved = try #require(store.load(crossingAgent.sessionID))
        #expect(saved.seatToken == "token-0123456789abcdefghij")
        #expect(saved.phase == .arrived)
        let file = store.folder.appending(path: "\(crossingAgent.sessionID).json").path
        #expect(try FileManager.default.attributesOfItem(atPath: file)[.posixPermissions] as? Int == 0o600)
        #expect(try FileManager.default.attributesOfItem(atPath: store.folder.path)[.posixPermissions] as? Int == 0o700)
    }

    /// A failure at each step undoes what was done, last first, and deletes the journal.
    @Test(arguments: [
        ("hold", ["versions", "preflight", "hold"]),
        ("stop", ["versions", "preflight", "hold", "stop", "giveBack:token-0123456789abcdefghij"]),
        ("commit", ["versions", "preflight", "hold", "stop", "commit", "restart", "giveBack:token-0123456789abcdefghij"]),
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
        let e = engine(ops, store, seatTimeout: .seconds(30))
        let task = Task { await e.cross(crossingAgent) }
        while !ops.calls.contains("seat?") { try await Task.sleep(for: .milliseconds(5)) }
        task.cancel()
        let result = await task.value

        #expect(result.failureValue == .cancelled)
        #expect(ops.calls.last == "giveBack:token-0123456789abcdefghij")
        // The undo ran to the end, in a task that wasn't cancelled (it would kill every command).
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
        // The other undos still ran.
        #expect(ops.calls.suffix(3) == ["undoCommit", "restart", "giveBack:token-0123456789abcdefghij"])
        let kept = try #require(store.load(crossingAgent.sessionID))
        #expect(kept.moved == [.key])  // the key is still on the Mac: the journal says so
        #expect(kept.seatToken != nil)
    }

    @Test(arguments: [
        (("2026.12.8", "2026.12.8"), true),
        (("2026.12.9", "2026.12.10"), true),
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
            #expect(ops.calls == ["versions"])  // nothing touched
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
        // It was in commitWork when the app quit: nothing recorded for it, so only stop and hold are undone.
        #expect(ops.calls == ["restart", "giveBack:tok-halfway-0123456789"])
        #expect(result[crossingAgent.sessionID] == [])
        #expect(store.load(crossingAgent.sessionID) == nil)
        #expect(store.load(other.sessionID)?.seatToken == "tok-arrived-0123456789")
    }

    @Test func arrivalPromptTellsTheAgentWhereItIsAndHowToRejoin() {
        let prompt = crossingAgent.arrivalPrompt
        #expect(prompt.contains("/Users/dev/code/side-project"))
        #expect(prompt.contains("`kiwi join mc2-abcDEF_123-xyz`"))
        #expect(prompt.contains("como b1"))
    }
}

extension Result {
    var failureValue: Failure? { if case .failure(let f) = self { f } else { nil } }
}

// MARK: - Live primitives over a fake runner

/// Answers by the first rule whose text appears in the command line; remembers every call.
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

/// Remembers what it was asked to open.
final class RecordingLauncher: CrossingLauncher {
    let opened = Mutex<[(folder: String, tab: String, program: String, arguments: [String])]>([])
    func launch(folder: String, tab: String, program: String, arguments: [String]) async throws(CrossingError) -> String {
        opened.withLock { $0.append((folder, tab, program, arguments)) }
        return "block:1"
    }
    func stop(_ handle: String) async {}
}

func liveOps(_ runner: ScriptedCommands, home: String, launcher: RecordingLauncher = RecordingLauncher()) -> LiveCrossingOps {
    var config = BridgeConfig()
    config.historyStore = nil
    return LiveCrossingOps(bridge: WindowsBridge(config: config, runner: runner), runner: runner, mac: MacPaths(home: home), launcher: launcher)
}

@Suite struct LiveCrossingOpsTests {
    let content = Data("{\"type\":\"user\",\"message\":\"oi\"}\n".utf8)

    func home() throws -> String {
        let dir = FileManager.default.temporaryDirectory.appending(path: "kb-home-\(UUID().uuidString)").path
        try FileManager.default.createDirectory(atPath: dir, withIntermediateDirectories: true)
        return dir
    }

    @Test func fileMovesWithItsHashAndLeavesTheWindows() async throws {
        let home = try home()
        defer { try? FileManager.default.removeItem(atPath: home) }
        let sha = LiveCrossingOps.sha256(content)
        let runner = ScriptedCommands([
            ("sha256sum <", CommandResult(exitCode: 0, stdout: "\(sha)\n\(content.base64EncodedString())\n")),
            ("rm -f --", CommandResult(exitCode: 0)),
            ("[ ! -e", CommandResult(exitCode: 0)),
        ])
        let file = CrossingFile(kind: .key, windowsPath: ".kiwi/identities/room/b1.json", macPath: "\(home)/.kiwi/identities/room/b1.json")
        let moved = try await liveOps(runner, home: home).moveToMac(file)

        #expect(moved)
        #expect(FileManager.default.contents(atPath: file.macPath) == content)
        #expect(try FileManager.default.attributesOfItem(atPath: file.macPath)[.posixPermissions] as? Int == 0o600)
        // Read, removed, and looked at again: three ssh calls, all to the WSL.
        #expect(runner.calls.count == 3)
        #expect(runner.calls.allSatisfy { $0.executable == "/usr/bin/ssh" && $0.arguments.contains("win") })
        #expect(runner.calls[0].arguments.last!.contains("f=\"$HOME\"/.kiwi/identities/room/b1.json;"))
    }

    @Test func hashMismatchWritesNothingAndDeletesNothing() async throws {
        let home = try home()
        defer { try? FileManager.default.removeItem(atPath: home) }
        let runner = ScriptedCommands([
            ("sha256sum <", CommandResult(exitCode: 0, stdout: "\(String(repeating: "0", count: 64))\n\(content.base64EncodedString())\n")),
            ("rm -f --", CommandResult(exitCode: 0)),
        ])
        let file = CrossingFile(kind: .conversation, windowsPath: "/home/dev/.claude/projects/x/s.jsonl", macPath: "\(home)/c/s.jsonl")
        await #expect(throws: CrossingError.self) { _ = try await liveOps(runner, home: home).moveToMac(file) }
        #expect(!FileManager.default.fileExists(atPath: file.macPath))
        #expect(runner.calls.count == 1)
    }

    @Test func whenTheWindowsWontLetGoTheMacCopyIsDropped() async throws {
        let home = try home()
        defer { try? FileManager.default.removeItem(atPath: home) }
        let runner = ScriptedCommands([
            ("sha256sum <", CommandResult(exitCode: 0, stdout: "\(LiveCrossingOps.sha256(content))\n\(content.base64EncodedString())\n")),
            ("rm -f --", CommandResult(exitCode: 1, stderr: "rm: Permission denied")),
        ])
        let file = CrossingFile(kind: .key, windowsPath: ".kiwi/k.json", macPath: "\(home)/k.json")
        await #expect(throws: CrossingError.self) { _ = try await liveOps(runner, home: home).moveToMac(file) }
        #expect(!FileManager.default.fileExists(atPath: file.macPath))  // never two copies
    }

    @Test func missingOptionalFileIsFineAKeyIsNot() async throws {
        let home = try home()
        defer { try? FileManager.default.removeItem(atPath: home) }
        let runner = ScriptedCommands([("sha256sum <", CommandResult(exitCode: 0, stdout: "none\n"))])
        let ops = liveOps(runner, home: home)
        let seen = CrossingFile(kind: .seen, windowsPath: ".kiwi/c.seen", macPath: "\(home)/c.seen", optional: true)
        #expect(try await ops.moveToMac(seen) == false)
        let key = CrossingFile(kind: .key, windowsPath: ".kiwi/k.json", macPath: "\(home)/k.json")
        await #expect(throws: CrossingError.self) { _ = try await ops.moveToMac(key) }
    }

    @Test func movingBackChecksTheHashThereAndThenDeletesHere() async throws {
        let home = try home()
        defer { try? FileManager.default.removeItem(atPath: home) }
        let macPath = "\(home)/k.json"
        try content.write(to: URL(fileURLWithPath: macPath))
        let runner = ScriptedCommands([("base64 -d", CommandResult(exitCode: 0, stdout: LiveCrossingOps.sha256(content) + "\n"))])
        try await liveOps(runner, home: home).moveToWindows(CrossingFile(kind: .key, windowsPath: ".kiwi/k.json", macPath: macPath))

        #expect(!FileManager.default.fileExists(atPath: macPath))
        #expect(runner.calls.first?.stdin == Data(content.base64EncodedString().utf8))
    }

    @Test func seatTokenGoesOnStdinNeverOnTheLine() async throws {
        let runner = ScriptedCommands([("seat bind", CommandResult(exitCode: 0))])
        try await liveOps(runner, home: "/tmp").giveSeatBack(crossingAgent, token: "secret-token-0123456789")
        let call = try #require(runner.calls.first)
        #expect(!call.arguments.joined(separator: " ").contains("secret-token"))
        #expect(call.stdin == Data("secret-token-0123456789\n".utf8))
        #expect(call.arguments.last!.contains("seat bind --harness claude --session \(crossingAgent.sessionID) -c side-project --as b1"))
    }

    @Test func holdReturnsTheTokenKiwiPrints() async throws {
        let runner = ScriptedCommands([("seat hold", CommandResult(exitCode: 0, stdout: "Zr1x9_abcdefghijklmnopqrstuvwxyz012345678\n"))])
        let token = try await liveOps(runner, home: "/tmp").holdSeat(crossingAgent)
        #expect(token == "Zr1x9_abcdefghijklmnopqrstuvwxyz012345678")
        #expect(runner.calls[0].arguments.last!.hasPrefix("cd \"$HOME\"/code/side-project && \"$HOME\"/.kiwi/bin/kiwi seat hold -c side-project --as b1"))
    }

    @Test func commitWorkReadsBranchBaseAndWip() async throws {
        let base = String(repeating: "1", count: 40), wip = String(repeating: "2", count: 40)
        let runner = ScriptedCommands([("git symbolic-ref", CommandResult(exitCode: 0, stdout: "branch=t12-fix\nbase=\(base)\nwip=\(wip)\n"))])
        let code = try await liveOps(runner, home: "/tmp").commitWork(crossingAgent)
        #expect(code == CodeSnapshot(branch: "t12-fix", base: base, wip: wip))
        #expect(code.tip == wip)
        let script = runner.calls[0].arguments.last!
        #expect(script.contains("commit -q --no-verify -m 'kiwibridge: travessia \(crossingAgent.sessionID)'"))
        #expect(script.contains("|| { git reset -q; exit 4; }"))
    }

    @Test func bringCodeFetchesFromTheWslChecksOutAndUndoesTheWip() async throws {
        let base = String(repeating: "1", count: 40), wip = String(repeating: "2", count: 40)
        let runner = ScriptedCommands([
            ("symbolic-ref -q HEAD", CommandResult(exitCode: 0, stdout: "refs/heads/main\n")),
            ("--verify refs/heads/t12-fix", CommandResult(exitCode: 1)),
            (" fetch ", CommandResult(exitCode: 0)),
            ("rev-parse refs/kiwibridge/chegada/", CommandResult(exitCode: 0, stdout: wip + "\n")),
            ("checkout -q -B", CommandResult(exitCode: 0)),
            ("reset -q --mixed", CommandResult(exitCode: 0)),
            ("update-ref -d", CommandResult(exitCode: 0)),
        ])
        let was = try await liveOps(runner, home: "/tmp").bringCode(crossingAgent, CodeSnapshot(branch: "t12-fix", base: base, wip: wip))
        #expect(was == MacCheckout(head: "refs/heads/main", branchWas: nil))
        let lines = runner.calls.map { ([$0.executable] + $0.arguments).joined(separator: " ") }
        let fetch = try #require(lines.first { $0.contains(" fetch ") })
        #expect(fetch.contains("win:code/side-project +refs/heads/t12-fix:refs/kiwibridge/chegada/\(crossingAgent.sessionID)"))
        #expect(fetch.contains("GIT_SSH_COMMAND=/usr/bin/ssh -o BatchMode=yes"))
        #expect(lines.contains { $0.hasSuffix("checkout -q -B t12-fix \(wip)") })
        #expect(lines.contains { $0.hasSuffix("reset -q --mixed \(base)") })
        #expect(lines.allSatisfy { !$0.contains(" push") })
    }

    @Test func resumesOnTheMacWithTheArrivalPrompt() async throws {
        let launcher = RecordingLauncher()
        let handle = try await liveOps(ScriptedCommands([]), home: "/tmp", launcher: launcher).startOnMac(crossingAgent, prompt: crossingAgent.arrivalPrompt)
        #expect(handle == "block:1")
        let opened = try #require(launcher.opened.withLock { $0.first })
        #expect(opened.folder == crossingAgent.macFolder)
        #expect(opened.tab == "b1")
        #expect(opened.program == "claude")
        #expect(opened.arguments == ["--resume", crossingAgent.sessionID, crossingAgent.arrivalPrompt])
    }

    @Test func kiwiAndClaudeNames() {
        #expect(LiveCrossingOps.kiwiSafe("b1") == "b1")
        #expect(LiveCrossingOps.kiwiSafe("Side Project") == "~53~ide~20~~50~roject")
        #expect(LiveCrossingOps.kiwiSafe("..") == "~2e~~2e~")
        #expect(LiveCrossingOps.claudeProjectFolder("/Users/dev/code/side-project") == "-Users-dev-code-side-project")
    }

    @Test func seatIsBoundOnlyToThatSession() throws {
        let list = """
            {"version": 1, "seats": [{"channel": "side-project", "handle": "b1", "session": "\(crossingAgent.sessionID)", "stale": false}]}
            """
        #expect(LiveCrossingOps.seatInList(list, crossingAgent) == true)
        #expect(LiveCrossingOps.seatInList(list.replacingOccurrences(of: "\"b1\"", with: "\"b2\""), crossingAgent) == false)
        #expect(LiveCrossingOps.seatInList("{\"version\": 2, \"seats\": []}", crossingAgent) == nil)
        // The channel's name on the Mac may not be the one guessed: `kiwi join` picks it (#1092).
        #expect(LiveCrossingOps.seatInList(list.replacingOccurrences(of: "\"side-project\"", with: "\"team\""), crossingAgent) == true)
        #expect(LiveCrossingOps.seatInList(list.replacingOccurrences(of: crossingAgent.sessionID, with: "other"), crossingAgent) == false)

        let config = """
            {"bindings": {"/Users/dev/code/side-project": [{"alias": "side-project", "as": "b1", "session": "\(crossingAgent.sessionID)"}]}}
            """
        #expect(LiveCrossingOps.seatInConfig(Data(config.utf8), crossingAgent))
        #expect(
            LiveCrossingOps.seatInConfig(Data(config.replacingOccurrences(of: "\"alias\": \"side-project\"", with: "\"alias\": \"team\"").utf8), crossingAgent))
        let held = config.replacingOccurrences(of: "\"session\"", with: "\"hold\": {\"key\": \"x\"}, \"session\"")
        #expect(!LiveCrossingOps.seatInConfig(Data(held.utf8), crossingAgent))
    }

    @Test func kiwiVersions() {
        #expect(KiwiVersion("2026.12.9")! < KiwiVersion("2026.12.10")!)
        #expect(KiwiVersion("kiwi 2027.1.2 (abc)")?.description == "2027.1.2")
        #expect(KiwiVersion("dev") == nil)
    }
}

// MARK: - The code, with real git (the Windows repo is a local folder here)

@Suite struct CrossingCodeTests {
    func sh(_ dir: String, _ script: String) throws -> String {
        let p = Process()
        p.executableURL = URL(fileURLWithPath: "/bin/sh")
        p.arguments = ["-c", script]
        p.currentDirectoryURL = URL(fileURLWithPath: dir)
        p.environment = [
            "PATH": "/usr/bin:/bin", "HOME": dir, "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_AUTHOR_NAME": "dev", "GIT_AUTHOR_EMAIL": "dev@example.invalid",
            "GIT_COMMITTER_NAME": "dev", "GIT_COMMITTER_EMAIL": "dev@example.invalid",
        ]
        let out = Pipe()
        p.standardOutput = out
        p.standardError = out
        try p.run()
        p.waitUntilExit()
        let text = String(decoding: out.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
        if p.terminationStatus != 0 { throw CocoaError(.fileReadUnknown, userInfo: [NSLocalizedDescriptionKey: text]) }
        return text.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    /// The Windows repo with a base commit and, on the task branch, a WIP commit; the Mac's clone on main, clean.
    func repos() throws -> (root: String, windows: String, mac: String, code: CodeSnapshot) {
        let root = FileManager.default.temporaryDirectory.appending(path: "kb-code-\(UUID().uuidString)").path
        let windows = "\(root)/windows", mac = "\(root)/mac"
        try FileManager.default.createDirectory(atPath: windows, withIntermediateDirectories: true)
        _ = try sh(
            windows,
            """
            git init -q -b main && echo one > a.txt && git add a.txt && git commit -qm base
            """)
        _ = try sh(root, "git clone -q windows mac")
        let base = try sh(windows, "git rev-parse HEAD")
        _ = try sh(windows, "git checkout -q -b t12-fix && echo two >> a.txt && echo new > b.txt && git add -A && git commit -qm wip")
        let wip = try sh(windows, "git rev-parse HEAD")
        return (root, windows, mac, CodeSnapshot(branch: "t12-fix", base: base, wip: wip))
    }

    func ops(_ windows: String) -> LiveCrossingOps {
        var config = BridgeConfig()
        config.historyStore = nil
        var ops = LiveCrossingOps(bridge: WindowsBridge(config: config), runner: ProcessRunner(), mac: MacPaths(home: "/tmp"), launcher: RecordingLauncher())
        ops.codeSource = { _ in windows }
        return ops
    }

    @Test func codeArrivesUncommittedAndGoesBackCleanly() async throws {
        let (root, windows, mac, code) = try repos()
        defer { try? FileManager.default.removeItem(atPath: root) }
        var agent = crossingAgent
        agent.macFolder = mac
        let ops = ops(windows)

        let was = try await ops.bringCode(agent, code)
        #expect(was == MacCheckout(head: "refs/heads/main", branchWas: nil))
        // On the task branch, at the base, with the WIP's changes in the files, not in a commit.
        #expect(try sh(mac, "git symbolic-ref --short HEAD") == "t12-fix")
        #expect(try sh(mac, "git rev-parse HEAD") == code.base)
        #expect(try sh(mac, "cat a.txt") == "one\ntwo")
        #expect(try sh(mac, "git status --porcelain") == "M a.txt\n?? b.txt")
        #expect(try sh(mac, "git for-each-ref refs/kiwibridge").isEmpty)

        try await ops.undoBringCode(agent, code, was)
        #expect(try sh(mac, "git symbolic-ref --short HEAD") == "main")
        #expect(try sh(mac, "git status --porcelain").isEmpty)
        #expect(try sh(mac, "git branch --list t12-fix").isEmpty)
        #expect(!FileManager.default.fileExists(atPath: "\(mac)/b.txt"))
    }

    @Test func branchThatMovedOnTheWindowsIsRefused() async throws {
        let (root, windows, mac, code) = try repos()
        defer { try? FileManager.default.removeItem(atPath: root) }
        var agent = crossingAgent
        agent.macFolder = mac
        _ = try sh(windows, "echo three >> a.txt && git commit -qam later")

        await #expect(throws: CrossingError.self) { _ = try await ops(windows).bringCode(agent, code) }
        #expect(try sh(mac, "git symbolic-ref --short HEAD") == "main")
        #expect(try sh(mac, "git for-each-ref refs/kiwibridge").isEmpty)
    }

    @Test func existingBranchOnTheMacIsPutBack() async throws {
        let (root, windows, mac, code) = try repos()
        defer { try? FileManager.default.removeItem(atPath: root) }
        var agent = crossingAgent
        agent.macFolder = mac
        _ = try sh(mac, "git branch t12-fix main~0")
        let before = try sh(mac, "git rev-parse t12-fix")

        let was = try await ops(windows).bringCode(agent, code)
        #expect(was.branchWas == before)
        try await ops(windows).undoBringCode(agent, code, was)
        #expect(try sh(mac, "git rev-parse t12-fix") == before)
        #expect(try sh(mac, "git symbolic-ref --short HEAD") == "main")
    }
}

extension CrossingCodeTests {
    /// The Mac's task branch has a commit the Windows doesn't: refused before anything moves (#1014).
    @Test func macCommitsAreNeverDropped() async throws {
        let (root, windows, mac, code) = try repos()
        defer { try? FileManager.default.removeItem(atPath: root) }
        var agent = crossingAgent
        agent.macFolder = mac
        _ = try sh(mac, "git checkout -q -b t12-fix && echo mac > m.txt && git add m.txt && git commit -qm only-on-mac && git checkout -q main")
        let macTip = try sh(mac, "git rev-parse t12-fix")
        let ops = ops(windows)

        let why = await ops.macBranchProblem(agent, branch: "t12-fix")
        #expect(why == LiveCrossingOps.losesCommits("t12-fix"))
        #expect(try sh(mac, "git for-each-ref refs/kiwibridge").isEmpty)

        // And if it got past the preflight, bringCode refuses too, leaving the Mac as it was.
        await #expect(throws: CrossingError.failed(.bringCode, LiveCrossingOps.losesCommits("t12-fix"))) {
            _ = try await ops.bringCode(agent, code)
        }
        #expect(try sh(mac, "git rev-parse t12-fix") == macTip)
        #expect(try sh(mac, "git symbolic-ref --short HEAD") == "main")
        #expect(try sh(mac, "git for-each-ref refs/kiwibridge").isEmpty)
    }

    @Test func macBranchBehindOrMissingIsFine() async throws {
        let (root, windows, mac, _) = try repos()
        defer { try? FileManager.default.removeItem(atPath: root) }
        var agent = crossingAgent
        agent.macFolder = mac
        let ops = ops(windows)
        #expect(await ops.macBranchProblem(agent, branch: "t12-fix") == nil)  // not on the Mac
        _ = try sh(mac, "git branch t12-fix main")  // behind the Windows'
        #expect(await ops.macBranchProblem(agent, branch: "t12-fix") == nil)
        #expect(try sh(mac, "git for-each-ref refs/kiwibridge").isEmpty)
    }
}
