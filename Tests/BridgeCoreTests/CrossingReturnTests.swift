import Foundation
import Synchronization
import Testing
@testable import BridgeCore

// The way back, Mac → Windows (T1041).

final class ReturnEvents: Sendable {
    private let list = Mutex<[ReturnEvent]>([])
    var all: [ReturnEvent] { list.withLock { $0 } }
    func add(_ e: ReturnEvent) { list.withLock { $0.append(e) } }
}

/// Counts the sleep assertions it hands out.
final class FakeSleep: SleepAssertions, @unchecked Sendable {
    let held = Mutex<Set<UInt32>>([])
    let next = Mutex<UInt32>(1)
    func hold(reason: String) -> UInt32? {
        let id = next.withLock { n in
            defer { n += 1 }; return n
        }
        held.withLock { _ = $0.insert(id) }
        return id
    }
    func release(_ id: UInt32) { held.withLock { _ = $0.remove(id) } }
    var holding: Bool { !held.withLock { $0 }.isEmpty }
}

let returningAgent: CrossingAgent = {
    var a = crossingAgent
    a.preset = Preset.builtIns.first
    return a
}()

let backward = [
    "versions", "backPreflight", "pauseMac", "commitMac", "send", "toWindows:conversation", "toWindows:key",
    "toWindows:cursor", "toWindows:seen", "giveBack:token-0123456789abcdefghij", "startWin", "finish",
]

func backEngine(
    _ ops: FakeCrossingOps, _ store: CrossingStore, sleep: FakeSleep = FakeSleep(),
    stayHere: @escaping @Sendable () throws -> StayHereList = { StayHereList() }
) -> CrossingEngine {
    CrossingEngine(ops: ops, store: store, seatTimeout: .seconds(5), seatPoll: .milliseconds(5), sleepGuard: SleepGuard(assertions: sleep), stayHere: stayHere)
}

/// An agent that crossed with the fake: its journal is `arrived`, and the calls start fresh.
func arrived(_ ops: FakeCrossingOps, _ engine: CrossingEngine, _ agent: CrossingAgent = returningAgent) async throws -> CrossingRecord {
    let record = try await engine.cross(agent).get()
    ops.state.withLock { $0.calls = [] }
    return record
}

@Suite struct CrossingReturnEngineTests {
    @Test func goesBackAndForgetsTheToken() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps()
        let sleep = FakeSleep()
        let engine = backEngine(ops, store, sleep: sleep)
        _ = try await arrived(ops, engine)
        #expect(sleep.holding)  // an agent from the Windows is here: the Mac stays awake

        let events = ReturnEvents()
        let result = await engine.sendBack(returningAgent.sessionID) { events.add($0) }
        _ = try result.get()
        #expect(ops.calls == backward)
        // Gone with the journal: the token, and the reason to keep the Mac awake.
        #expect(store.load(returningAgent.sessionID) == nil)
        #expect(!sleep.holding)
        guard case .back(_, let warnings) = events.all.last else { Issue.record("no back event"); return }
        #expect(warnings.isEmpty)
        #expect(events.all.contains(.stepDone(.startOnWindows)))
    }

    /// Which undos run after each failure, last first. A failed pause (the agent may still run on the
    /// Mac) and a failed seat bind are never undone themselves; a commit or a send that failed cleans
    /// up after itself, so it has nothing in the journal to undo.
    @Test(arguments: [
        ("pauseMac", [String]()),
        ("commitMac", ["startStayed"]),
        ("send", ["undoCommitMac", "startStayed"]),
        ("toWindows:key", ["toMac:conversation", "undoSend", "undoCommitMac", "startStayed"]),
        (
            "giveBack:token-0123456789abcdefghij",
            ["toMac:seen", "toMac:cursor", "toMac:key", "toMac:conversation", "undoSend", "undoCommitMac", "startStayed"]
        ),
        (
            "startWin",
            ["stopWin", "hold", "toMac:seen", "toMac:cursor", "toMac:key", "toMac:conversation", "undoSend", "undoCommitMac", "startStayed"]
        ),
    ])
    func failureUndoesTheWayBack(failing: String, undo: [String]) async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps()
        let sleep = FakeSleep()
        let engine = backEngine(ops, store, sleep: sleep)
        _ = try await arrived(ops, engine)
        ops.state.withLock { $0.failing = [failing] }

        let events = ReturnEvents()
        let result = await engine.sendBack(returningAgent.sessionID) { events.add($0) }
        guard case .failure(.failedBack) = result else { Issue.record("expected a failed step: \(result)"); return }
        let after = Array(ops.calls.drop { $0 != failing }.dropFirst())
        #expect(after == undo)
        #expect(ops.cancelledCalls.isEmpty)

        // On the Mac again, the journal as it was before the way back, ready for another try.
        let saved = try #require(store.load(returningAgent.sessionID))
        #expect(saved.phase == .arrived)
        #expect(saved.back == nil)
        #expect(saved.seatToken == "token-0123456789abcdefghij")
        #expect(sleep.holding)
        guard case .stayed(_, let problems) = events.all.last else { Issue.record("no stayed event"); return }
        #expect(problems.isEmpty)
    }

    @Test func anUndoThatFailsKeepsTheJournalForAPerson() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps()
        let engine = backEngine(ops, store)
        _ = try await arrived(ops, engine)
        ops.state.withLock { $0.failing = ["startWin", "undoSend"] }

        let events = ReturnEvents()
        _ = await engine.sendBack(returningAgent.sessionID) { events.add($0) }
        guard case .stayed(_, let problems) = events.all.last else { Issue.record("no stayed event"); return }
        #expect(problems.count == 1)
        // The rest was still undone, and the journal says where things are.
        #expect(ops.calls.suffix(2) == ["undoCommitMac", "startStayed"])
        let saved = try #require(store.load(returningAgent.sessionID))
        #expect(saved.phase == .returning)
        #expect(saved.back?.moved == [])

        // On the next launch, recover() tries again.
        ops.state.withLock {
            $0.failing = []; $0.calls = []
        }
        let left = await engine.recover()
        #expect(left[returningAgent.sessionID] == [])
        #expect(store.load(returningAgent.sessionID)?.phase == .arrived)
    }

    @Test func cancelledBeforeTheFirstStepStaysOnTheMac() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps()
        let engine = backEngine(ops, store)
        _ = try await arrived(ops, engine)
        let task = Task {
            withUnsafeCurrentTask { $0?.cancel() }
            return await engine.sendBack(returningAgent.sessionID)
        }
        let result = await task.value
        guard case .failure(.cancelled) = result else { Issue.record("\(result)"); return }
        #expect(ops.calls == ["versions", "backPreflight"])
        #expect(store.load(returningAgent.sessionID)?.phase == .arrived)
    }

    @Test func neverLeavesAndUnreadableListAreRefusedBeforeAnything() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps()
        _ = try await arrived(ops, backEngine(ops, store))

        var marked = StayHereList()
        marked.add("/Users/dev/code")
        let list = marked
        let refused = await backEngine(ops, store, stayHere: { list }).sendBack(returningAgent.sessionID)
        #expect(refused == .failure(.refused(list.refusal(handle: "b1", macFolder: returningAgent.macFolder)!, twin: false)))

        let broken = await backEngine(ops, store, stayHere: { throw StayHereStore.LoadError(why: "JSON quebrado") }).sendBack(returningAgent.sessionID)
        #expect(broken == .failure(.refused(StayHereStore.LoadError(why: "JSON quebrado").description, twin: false)))

        #expect(ops.calls.isEmpty)
        #expect(store.load(returningAgent.sessionID)?.phase == .arrived)
    }

    @Test func otherRefusals() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }

        // Never came from the Windows.
        let ops = FakeCrossingOps()
        guard case .failure(.refused) = await backEngine(ops, store).sendBack(returningAgent.sessionID) else { Issue.record("not refused"); return }

        // Without a preset it can't reopen on the Windows.
        _ = try await arrived(ops, backEngine(ops, store), crossingAgent)
        guard case .failure(.refused(let why, _)) = await backEngine(ops, store).sendBack(crossingAgent.sessionID) else { Issue.record("not refused"); return }
        #expect(why.contains("preset"))
        store.delete(crossingAgent.sessionID)

        // kiwi changed on one side while it was away: no twin on the way back, just a no.
        _ = try await arrived(ops, backEngine(ops, store))
        ops.state.withLock { $0.versions = ("2026.12.9", "2026.12.20") }
        guard case .failure(.refused(_, twin: false)) = await backEngine(ops, store).sendBack(returningAgent.sessionID) else {
            Issue.record("not refused"); return
        }
        #expect(ops.calls == ["versions"])

        // And it can't cross again while its journal is there.
        guard case .failure(.refused) = await backEngine(ops, store).cross(returningAgent) else { Issue.record("crossed twice"); return }
    }

    @Test func recoverFinishesAWayBackThatAlreadyRunsOnTheWindows() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps()
        let engine = backEngine(ops, store)
        var record = try await arrived(ops, engine)
        record.phase = .returning
        record.back = WayBack()
        record.back?.done = [.preflight, .stopOnMac, .commitWork, .sendCode, .moveConversation, .moveKey, .moveCursor, .bindSeat, .startOnWindows]
        record.back?.code = CodeSnapshot(branch: "t1-x", base: String(repeating: "c", count: 40))
        try store.save(record)

        _ = await engine.recover()
        #expect(ops.calls == ["finish"])
        #expect(store.load(returningAgent.sessionID) == nil)
    }

    @Test func recoverUndoesAWayBackLeftHalfway() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps()
        let engine = backEngine(ops, store)
        var record = try await arrived(ops, engine)
        record.phase = .returning
        record.back = WayBack()
        record.back?.done = [.preflight, .stopOnMac, .commitWork, .sendCode]
        record.back?.code = CodeSnapshot(branch: "t1-x", base: String(repeating: "c", count: 40), wip: String(repeating: "d", count: 40))
        record.back?.windowsCheckout = MacCheckout(head: "refs/heads/t1-x")
        record.back?.moved = [.conversation]  // moveConversation was running: one file already there
        try store.save(record)

        _ = await engine.recover()
        #expect(ops.calls == ["toMac:conversation", "undoSend", "undoCommitMac", "startStayed"])
        #expect(store.load(returningAgent.sessionID)?.phase == .arrived)
    }

    @Test func returnPromptSaysTheSeatIsBound() {
        let p = returningAgent.returnPrompt
        #expect(p.contains("~/code/side-project"))
        #expect(p.contains("não precisa de `kiwi join`"))
        #expect(returningAgent.stayedPrompt.contains("kiwi join \(returningAgent.channelCode)"))
    }
}

// MARK: - Live ops, runner scripted

@Suite struct LiveReturnOpsTests {
    let content = Data("{\"type\":\"user\",\"message\":\"de volta\"}\n".utf8)

    func home() throws -> String {
        let dir = FileManager.default.temporaryDirectory.appending(path: "kb-home-\(UUID().uuidString)").path
        try FileManager.default.createDirectory(atPath: dir, withIntermediateDirectories: true)
        return dir
    }

    @Test func fileGoesToTheWindowsCheckedAndLeavesTheMac() async throws {
        let home = try home()
        defer { try? FileManager.default.removeItem(atPath: home) }
        let macPath = "\(home)/.kiwi/identities/room/b1.json"
        try PrivateFile.write(content, to: macPath)
        let runner = ScriptedCommands([("base64 -d", CommandResult(exitCode: 0, stdout: LiveCrossingOps.sha256(content) + "\n"))])
        let file = CrossingFile(kind: .key, windowsPath: ".kiwi/identities/room/b1.json", macPath: macPath)

        #expect(try await liveOps(runner, home: home).moveToWindows(file))
        #expect(!FileManager.default.fileExists(atPath: macPath))
        let call = try #require(runner.calls.first)
        #expect(call.stdin == Data(content.base64EncodedString().utf8))
        #expect(call.arguments.last?.contains("[ -e \"$f\" ] && exit 5") == true)  // a key never lands on another
    }

    @Test func aCursorMayLandOnAnOldOneAndAMissingOptionalIsSkipped() async throws {
        let home = try home()
        defer { try? FileManager.default.removeItem(atPath: home) }
        let macPath = "\(home)/.kiwi/cursors/side-project/b1"
        try PrivateFile.write(content, to: macPath)
        let runner = ScriptedCommands([("base64 -d", CommandResult(exitCode: 0, stdout: LiveCrossingOps.sha256(content)))])
        let ops = liveOps(runner, home: home)
        #expect(try await ops.moveToWindows(CrossingFile(kind: .cursor, windowsPath: ".kiwi/cursors/side-project/b1", macPath: macPath, optional: true)))
        #expect(runner.calls.first?.arguments.last?.contains("exit 5") == false)
        #expect(try await !ops.moveToWindows(CrossingFile(kind: .seen, windowsPath: ".kiwi/x.seen", macPath: macPath + ".seen", optional: true)))
    }

    @Test func aWrongHashOnTheWindowsKeepsTheMacCopy() async throws {
        let home = try home()
        defer { try? FileManager.default.removeItem(atPath: home) }
        let macPath = "\(home)/c.jsonl"
        try PrivateFile.write(content, to: macPath)
        let runner = ScriptedCommands([
            ("base64 -d", CommandResult(exitCode: 0, stdout: String(repeating: "0", count: 64))),
            ("rm -f", CommandResult(exitCode: 0)),
        ])
        await #expect(throws: CrossingError.self) {
            _ = try await liveOps(runner, home: home).moveToWindows(CrossingFile(kind: .conversation, windowsPath: "/w/c.jsonl", macPath: macPath))
        }
        #expect(FileManager.default.fileExists(atPath: macPath))
        #expect(runner.calls.last?.arguments.last?.contains("rm -f") == true)  // the bad copy on the Windows goes
    }

    @Test func pauseWaitsForTheClaudeOnTheMacToClose() async throws {
        let gone = ScriptedCommands([("pkill", CommandResult(exitCode: 0)), ("pgrep", CommandResult(exitCode: 1))])
        var record = CrossingRecord(agent: returningAgent)
        record.macHandle = "block:7"
        try await liveOps(gone, home: "/tmp").pauseOnMac(record)
        let pattern = "resum[e] \(returningAgent.sessionID)"
        #expect(gone.calls.map(\.arguments) == [["-TERM", "-f", pattern], ["-f", pattern]])

        let stuck = ScriptedCommands([("pkill", CommandResult(exitCode: 0)), ("pgrep", CommandResult(exitCode: 0, stdout: "123\n"))])
        var ops = liveOps(stuck, home: "/tmp")
        ops.waitTries = 3
        ops.waitStep = .milliseconds(1)
        await #expect(throws: CrossingError.failedBack(.stopOnMac, "o Claude do b1 ainda roda no Mac: feche a aba dele e tente de novo")) {
            try await ops.pauseOnMac(record)
        }
        #expect(stuck.calls.count == 4)
    }

    /// Reopened without `--resume` on its line (`claude --continue`): found by Claude Code's session
    /// file, closed, and waited for (#1090). A dead pid in an old file, or a pid now used by
    /// something else, is left alone.
    @Test func pauseFindsTheClaudeByItsSessionFile() async throws {
        let home = try home()
        defer { try? FileManager.default.removeItem(atPath: home) }
        let sessions = "\(home)/.claude/sessions"
        try FileManager.default.createDirectory(atPath: sessions, withIntermediateDirectories: true)
        func write(_ pid: Int, _ sid: String) throws {
            let json = try JSONSerialization.data(withJSONObject: ["pid": pid, "sessionId": sid, "cwd": "/Users/dev/code/side-project"])
            try json.write(to: URL(fileURLWithPath: "\(sessions)/\(pid).json"))
        }
        try write(777, returningAgent.sessionID)  // the agent, reopened with --continue
        try write(778, "other-session")
        try write(779, returningAgent.sessionID)  // an old file: the pid is something else now
        try write(780, returningAgent.sessionID)  // an old file: the pid is gone

        let runner = PausingMac(stopsAfterTerm: true)
        var ops = LiveCrossingOps(
            bridge: WindowsBridge(config: BridgeConfig(), runner: runner), runner: runner, mac: MacPaths(home: home), launcher: RecordingLauncher())
        ops.waitTries = 3
        ops.waitStep = .milliseconds(1)
        try await ops.pauseOnMac(CrossingRecord(agent: returningAgent))
        #expect(runner.killed == [777])

        // One that doesn't close: refused, as with --resume.
        let stuck = PausingMac(stopsAfterTerm: false)
        var stuckOps = LiveCrossingOps(
            bridge: WindowsBridge(config: BridgeConfig(), runner: stuck), runner: stuck, mac: MacPaths(home: home), launcher: RecordingLauncher())
        stuckOps.waitTries = 3
        stuckOps.waitStep = .milliseconds(1)
        await #expect(throws: CrossingError.failedBack(.stopOnMac, "o Claude do b1 ainda roda no Mac: feche a aba dele e tente de novo")) {
            try await stuckOps.pauseOnMac(CrossingRecord(agent: returningAgent))
        }
        #expect(stuck.killed == [777])
    }

    @Test func startsOnTheWindowsWithResumeAndTheReturnPrompt() async throws {
        let runner = ScriptedCommands([("", CommandResult(exitCode: 0, stdout: "ok\n"))])
        try? await liveOps(runner, home: "/tmp").startOnWindows(returningAgent)
        let sent = runner.calls.map { ($0.arguments.joined(separator: " ") + String(decoding: $0.stdin ?? Data(), as: UTF8.self)) }.joined()
        #expect(sent.contains("--resume"))
        #expect(sent.contains(returningAgent.sessionID))
        #expect(sent.contains("de volta do Mac pro Windows"))

        await #expect(throws: CrossingError.self) { try await liveOps(runner, home: "/tmp").startOnWindows(crossingAgent) }  // no preset
    }

    @Test func checkoutsFromTheWindowsAreChecked() {
        let sha = String(repeating: "a", count: 40)
        #expect(LiveCrossingOps.isCheckout(MacCheckout(head: "refs/heads/t12-fix", branchWas: sha)))
        #expect(LiveCrossingOps.isCheckout(MacCheckout(head: sha)))
        #expect(!LiveCrossingOps.isCheckout(MacCheckout(head: "refs/heads/x;rm -rf ~")))
        #expect(!LiveCrossingOps.isCheckout(MacCheckout(head: "")))
        #expect(!LiveCrossingOps.isCheckout(MacCheckout(head: sha, branchWas: "$(id)")))
    }
}

/// The Mac's processes for `pauseOnMac`: pid 777 is a Claude until it gets a TERM, 779 is
/// something else, 780 is gone; `pgrep` finds nothing with `--resume`.
final class PausingMac: CommandRunner {
    let stopsAfterTerm: Bool
    private let state = Mutex<[Int]>([])
    var killed: [Int] { state.withLock { $0 } }
    init(stopsAfterTerm: Bool) { self.stopsAfterTerm = stopsAfterTerm }

    func run(_ executable: String, _ arguments: [String], stdin: Data?, timeout: Duration, onLine: (@Sendable (String) -> Void)?) async -> CommandResult {
        switch executable {
        case "/bin/kill":
            if let pid = arguments.last.flatMap({ Int($0) }) { state.withLock { $0.append(pid) } }
            return CommandResult(exitCode: 0)
        case "/bin/ps":
            switch arguments.dropFirst().first.flatMap({ Int($0) }) {
            case 777: return killed.contains(777) && stopsAfterTerm ? CommandResult(exitCode: 1) : CommandResult(exitCode: 0, stdout: "claude\n")
            case 779: return CommandResult(exitCode: 0, stdout: "/usr/bin/python3\n")
            default: return CommandResult(exitCode: 1)
            }
        case "/usr/bin/pgrep": return CommandResult(exitCode: 1)
        default: return CommandResult(exitCode: 0)
        }
    }
}

// MARK: - Code, with real git on both sides

/// Runs what would go over `ssh win` here, with HOME at a fake WSL home: git for real on both sides.
struct LocalWSL: CommandRunner {
    let home: String
    let ssh: String
    func run(_ executable: String, _ arguments: [String], stdin: Data?, timeout: Duration, onLine: (@Sendable (String) -> Void)?) async -> CommandResult {
        guard executable == ssh, let script = arguments.last else {
            return await ProcessRunner().run(executable, arguments, stdin: stdin, timeout: timeout, onLine: onLine)
        }
        return await ProcessRunner().run(
            "/usr/bin/env", ["HOME=\(home)", "GIT_CONFIG_NOSYSTEM=1", "/bin/bash", "-c", script], stdin: stdin, timeout: timeout, onLine: onLine)
    }
}

extension CrossingCodeTests {
    /// The Mac after a crossing: on the task branch with the WIP uncommitted; the Windows at the base
    /// with the WIP parked. Then the agent commits on the Mac and leaves more changes uncommitted.
    func afterArrival() async throws -> (root: String, windows: String, mac: String, ops: LiveCrossingOps, agent: CrossingAgent, macBase: String) {
        let (root, windows, mac, code) = try repos()
        for dir in [windows, mac] { _ = try sh(dir, "git config user.name dev && git config user.email dev@example.invalid") }
        var agent = returningAgent
        agent.macFolder = mac
        let wsl = "\(root)/wsl"
        try FileManager.default.createDirectory(atPath: "\(wsl)/code", withIntermediateDirectories: true)
        try FileManager.default.createSymbolicLink(atPath: "\(wsl)/code/side-project", withDestinationPath: windows)

        var config = BridgeConfig()
        config.historyStore = nil
        let runner = LocalWSL(home: wsl, ssh: config.sshPath)
        var ops = LiveCrossingOps(
            bridge: WindowsBridge(config: config, runner: runner), runner: runner, mac: MacPaths(home: "/tmp"), launcher: RecordingLauncher())
        ops.codeSource = { _ in windows }

        _ = try await ops.bringCode(agent, code)
        _ = try sh(windows, "git update-ref refs/kiwibridge/travessia/\(agent.sessionID) \(code.wip!) && git reset -q --hard \(code.base)")
        _ = try sh(mac, "git add -A && git commit -qm 'mac work' && echo three >> a.txt && echo c > c.txt")
        return (root, windows, mac, ops, agent, try sh(mac, "git rev-parse HEAD"))
    }

    @Test func codeGoesBackUncommittedAndTheMacIsLeftClean() async throws {
        let (root, windows, mac, ops, agent, macBase) = try await afterArrival()
        defer { try? FileManager.default.removeItem(atPath: root) }
        let record = CrossingRecord(agent: agent)

        try await ops.returnPreflight(record)
        let code = try await ops.commitOnMac(agent)
        #expect(code.branch == "t12-fix" && code.base == macBase && code.wip != nil)

        let was = try await ops.sendCode(agent, code)
        #expect(was.head == "refs/heads/t12-fix")
        // On the Windows: the Mac's commit, and its changes in the files, not in a commit.
        #expect(try sh(windows, "git rev-parse HEAD") == macBase)
        #expect(try sh(windows, "cat a.txt") == "one\ntwo\nthree")
        #expect(try sh(windows, "git status --porcelain") == "M a.txt\n?? c.txt")
        #expect(try sh(windows, "git for-each-ref refs/kiwibridge/chegada").isEmpty)

        // Undone: the Windows as it was.
        try await ops.undoSendCode(agent, code, was)
        #expect(try sh(windows, "git rev-parse HEAD") == was.branchWas)
        #expect(try sh(windows, "git status --porcelain").isEmpty)

        // Again, then finished: the Mac's branch at the commit, clean, the WIP parked; the Windows'
        // parked WIP from the crossing gone.
        _ = try await ops.sendCode(agent, code)
        let warnings = await ops.finishReturn(agent, code)
        #expect(warnings.isEmpty)
        #expect(try sh(mac, "git rev-parse HEAD") == macBase)
        #expect(try sh(mac, "git status --porcelain").isEmpty)
        #expect(try sh(mac, "git rev-parse refs/kiwibridge/travessia/\(agent.sessionID)") == code.wip)
        #expect(try sh(windows, "git for-each-ref refs/kiwibridge").isEmpty)
        #expect(try sh(windows, "git status --porcelain") == "M a.txt\n?? c.txt")
    }

    @Test func windowsCommitsAreNeverDropped() async throws {
        let (root, windows, _, ops, agent, _) = try await afterArrival()
        defer { try? FileManager.default.removeItem(atPath: root) }
        _ = try sh(windows, "echo w > w.txt && git add w.txt && git commit -qm only-on-windows")
        await #expect(throws: CrossingError.refused(LiveCrossingOps.windowsAhead("t12-fix"), twin: false)) {
            try await ops.returnPreflight(CrossingRecord(agent: agent))
        }
    }

    @Test func aDirtyWindowsCheckoutIsRefused() async throws {
        let (root, windows, _, ops, agent, _) = try await afterArrival()
        defer { try? FileManager.default.removeItem(atPath: root) }
        _ = try sh(windows, "echo x > x.txt")
        await #expect(throws: CrossingError.self) { try await ops.returnPreflight(CrossingRecord(agent: agent)) }
    }

    @Test func cleanMacSendsJustTheBranch() async throws {
        let (root, windows, mac, ops, agent, macBase) = try await afterArrival()
        defer { try? FileManager.default.removeItem(atPath: root) }
        _ = try sh(mac, "git add -A && git commit -qm more")
        let code = try await ops.commitOnMac(agent)
        #expect(code.wip == nil)
        _ = try await ops.sendCode(agent, code)
        #expect(try sh(windows, "git rev-parse HEAD") == code.base)
        #expect(code.base != macBase)
        #expect(try sh(windows, "git status --porcelain").isEmpty)
        #expect(await ops.finishReturn(agent, code).isEmpty)
    }
}
