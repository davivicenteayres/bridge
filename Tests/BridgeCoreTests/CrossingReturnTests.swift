import Foundation
import Synchronization
import Testing
@testable import BridgeCore

final class ReturnEvents: Sendable {
    private let list = Mutex<[ReturnEvent]>([])
    var all: [ReturnEvent] { list.withLock { $0 } }
    func add(_ e: ReturnEvent) { list.withLock { $0.append(e) } }
}

final class FakeSleep: SleepAssertions, Sendable {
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

let backward = ["backPreflight", "pauseMac", "commitMac", "send", "toWindows:conversation", "startWin", "finish"]

func backEngine(
    _ ops: FakeCrossingOps, _ store: CrossingStore, sleep: FakeSleep = FakeSleep(),
    stayHere: @escaping @Sendable () throws -> StayHereList = { StayHereList() }
) -> CrossingEngine {
    CrossingEngine(
        ops: ops, store: store, awakeTimeout: .seconds(5), awakePoll: .milliseconds(5), clock: .stepped, sleepGuard: SleepGuard(assertions: sleep),
        stayHere: stayHere)
}

func arrived(_ ops: FakeCrossingOps, _ engine: CrossingEngine, _ agent: CrossingAgent = returningAgent) async throws -> CrossingRecord {
    let record = try await engine.cross(agent).get()
    ops.state.withLock { $0.calls = [] }
    return record
}

@Suite struct CrossingReturnEngineTests {
    @Test func goesBackAndForgetsTheJournal() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps()
        let sleep = FakeSleep()
        let engine = backEngine(ops, store, sleep: sleep)
        _ = try await arrived(ops, engine)
        #expect(sleep.holding)

        let events = ReturnEvents()
        let result = await engine.sendBack(returningAgent.sessionID) { events.add($0) }
        _ = try result.get()
        #expect(ops.calls == backward)
        #expect(store.load(returningAgent.sessionID) == nil)
        #expect(!sleep.holding)
        guard case .back(_, let warnings) = events.all.last else { Issue.record("no back event"); return }
        #expect(warnings.isEmpty)
        #expect(events.all.contains(.stepDone(.startOnWindows)))
    }

    @Test(arguments: [
        ("pauseMac", ["alive?"]),
        ("commitMac", ["undoUnnotedMac", "startStayed"]),
        ("send", ["undoCommitMac", "startStayed"]),
        ("toWindows:conversation", ["undoSend", "undoCommitMac", "startStayed"]),
        ("startWin", ["stopWin", "toMac:conversation", "undoSend", "undoCommitMac", "startStayed"]),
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
        var after = Array(ops.calls.drop { $0 != failing }.dropFirst())
        if let first = after.firstIndex(of: "alive?") { after = after.prefix(first) + ["alive?"] + after.drop { $0 == "alive?" } }
        #expect(after == undo)
        #expect(ops.cancelledCalls.isEmpty)

        let saved = try #require(store.load(returningAgent.sessionID))
        #expect(saved.phase == .arrived)
        #expect(saved.back == nil)
        #expect(sleep.holding)
        guard case .stayed(_, let problems) = events.all.last else { Issue.record("no stayed event"); return }
        #expect(problems.isEmpty)
    }

    @Test func whoCannotBeStoppedOnTheWindowsIsNotStartedOnTheMac() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps()
        let engine = backEngine(ops, store)
        _ = try await arrived(ops, engine)
        ops.state.withLock { $0.failing = ["startWin", "stopWin"] }

        let events = ReturnEvents()
        _ = await engine.sendBack(returningAgent.sessionID) { events.add($0) }
        guard case .stayed(_, let problems) = events.all.last else { Issue.record("no stayed event"); return }
        #expect(problems.last == CrossingEngine.notWoken(returningAgent, on: .mac, whileOn: .windows) && problems.count == 2)
        #expect(ops.calls.last == "stopWin")
        #expect(store.load(returningAgent.sessionID)?.phase == .returning)

        ops.state.withLock { $0.failing = [] }
        #expect(await engine.recover()[returningAgent.sessionID] == [])
        #expect(ops.calls.last == "startStayed" && store.load(returningAgent.sessionID)?.phase == .arrived)
    }

    @Test(arguments: [nil, true] as [Bool?])
    func whoMayBeAwakeOnTheWindowsIsNotStartedOnTheMac(awake: Bool?) async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps()
        ops.state.withLock { $0.options = nil }
        let engine = backEngine(ops, store)
        _ = try await arrived(ops, engine)
        ops.state.withLock {
            $0.failing = ["stopWin", "commitMac"]
            $0.aliveOnWindows = [false, false] + Array(repeating: awake, count: 20)
        }

        let events = ReturnEvents()
        _ = await engine.sendBack(returningAgent.sessionID) { events.add($0) }
        guard case .stayed(_, let problems) = events.all.last else { Issue.record("no stayed event"); return }
        #expect(problems.last == CrossingEngine.notWoken(returningAgent, on: .mac, whileOn: .windows))
        #expect(ops.calls.contains("pauseMac") && !ops.calls.contains("startStayed"))
        #expect(store.load(returningAgent.sessionID)?.phase == .returning)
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
        #expect(ops.calls.suffix(2) == ["undoCommitMac", "startStayed"])
        let saved = try #require(store.load(returningAgent.sessionID))
        #expect(saved.phase == .returning)
        #expect(saved.back?.moved == [])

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
        #expect(ops.calls == ["backPreflight"])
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

        let ops = FakeCrossingOps()
        guard case .failure(.refused) = await backEngine(ops, store).sendBack(returningAgent.sessionID) else { Issue.record("not refused"); return }

        _ = try await arrived(ops, backEngine(ops, store), crossingAgent)
        guard case .failure(.refused(let why, _)) = await backEngine(ops, store).sendBack(crossingAgent.sessionID) else { Issue.record("not refused"); return }
        #expect(why.contains("preset"))
        store.delete(crossingAgent.sessionID)

        _ = try await arrived(ops, backEngine(ops, store))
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
        record.back?.done = [.preflight, .stopOnMac, .commitWork, .sendCode, .moveConversation, .startOnWindows]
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
        record.back?.moved = [.conversation]
        try store.save(record)

        _ = await engine.recover()
        #expect(ops.calls == ["toMac:conversation", "undoSend", "undoCommitMac", "startStayed"])
        #expect(store.load(returningAgent.sessionID)?.phase == .arrived)
    }

    @Test func returnPromptSaysWhereItIs() {
        let p = returningAgent.returnPrompt
        #expect(p.contains("~/code/side-project"))
        #expect(!p.contains("kiwi") && !returningAgent.stayedPrompt.contains("kiwi"))
    }
}

@Suite struct MacReturnSideTests {

    func home() throws -> String {
        let dir = FileManager.default.temporaryDirectory.appending(path: "kb-home-\(UUID().uuidString)").path
        try FileManager.default.createDirectory(atPath: dir, withIntermediateDirectories: true)
        return dir
    }

    @Test func pauseWaitsForTheClaudeOnTheMacToClose() async throws {
        let gone = ScriptedCommands([("pkill", CommandResult(exitCode: 0)), ("pgrep", CommandResult(exitCode: 1))])
        try await liveOps(gone, home: "/tmp").pauseOnMac(returningAgent)
        let pattern = "resum[e] \(returningAgent.sessionID)"
        #expect(gone.calls.map(\.arguments) == [["-TERM", "-f", pattern], ["-f", pattern]])

        let stuck = ScriptedCommands([("pkill", CommandResult(exitCode: 0)), ("pgrep", CommandResult(exitCode: 0, stdout: "123\n"))])
        var ops = liveOps(stuck, home: "/tmp")
        ops.waitTries = 3
        ops.waitStep = .milliseconds(1)
        await #expect(throws: CrossingError.failedBack(.stopOnMac, "o Claude do b1 ainda roda no Mac: feche a aba dele e tente de novo")) {
            try await ops.pauseOnMac(returningAgent)
        }
        #expect(stuck.calls.count == 4)
    }

    @Test func pauseFindsTheClaudeByItsSessionFile() async throws {
        let home = try home()
        defer { try? FileManager.default.removeItem(atPath: home) }
        let sessions = "\(home)/.claude/sessions"
        try FileManager.default.createDirectory(atPath: sessions, withIntermediateDirectories: true)
        func write(_ pid: Int, _ sid: String) throws {
            let json = try JSONSerialization.data(withJSONObject: ["pid": pid, "sessionId": sid, "cwd": "/Users/dev/code/side-project"])
            try json.write(to: URL(fileURLWithPath: "\(sessions)/\(pid).json"))
        }
        try write(777, returningAgent.sessionID)
        try write(778, "other-session")
        try write(779, returningAgent.sessionID)
        try write(780, returningAgent.sessionID)

        let runner = PausingMac(stopsAfterTerm: true)
        var ops = MacCrossingSide(runner: runner, mac: MacPaths(home: home))
        ops.waitTries = 3
        ops.waitStep = .milliseconds(1)
        try await ops.pauseOnMac(returningAgent)
        #expect(runner.killed == [777])

        let stuck = PausingMac(stopsAfterTerm: false)
        var stuckOps = MacCrossingSide(runner: stuck, mac: MacPaths(home: home))
        stuckOps.waitTries = 3
        stuckOps.waitStep = .milliseconds(1)
        await #expect(throws: CrossingError.failedBack(.stopOnMac, "o Claude do b1 ainda roda no Mac: feche a aba dele e tente de novo")) {
            try await stuckOps.pauseOnMac(returningAgent)
        }
        #expect(stuck.killed == [777])
    }

    @Test func checkoutsFromTheWindowsAreChecked() {
        let sha = String(repeating: "a", count: 40)
        #expect(MacCrossingSide.isCheckout(MacCheckout(head: "refs/heads/t12-fix", branchWas: sha)))
        #expect(MacCrossingSide.isCheckout(MacCheckout(head: sha)))
        #expect(!MacCrossingSide.isCheckout(MacCheckout(head: "refs/heads/x;rm -rf ~")))
        #expect(!MacCrossingSide.isCheckout(MacCheckout(head: "")))
        #expect(!MacCrossingSide.isCheckout(MacCheckout(head: sha, branchWas: "$(id)")))
    }
}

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
