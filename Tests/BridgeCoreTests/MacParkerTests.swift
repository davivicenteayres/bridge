import Foundation
import Synchronization
import Testing
@testable import BridgeCore

/// `kill` and `rex` on pretend processes: a pid is alive until it gets SIGTERM (unless it's stubborn).
/// A busy agent goes idle when it's warned, after `idleAfterWarning` polls.
private final class ProcessFake: CommandRunner {
    struct State {
        var alive: Set<Int>
        var stubborn: Set<Int> = []
        /// Alive, but another program got the pid.
        var notClaude: Set<Int> = []
        var calls: [[String]] = []
        var failSend = false
    }
    let state: Mutex<State>
    let onWarn: @Sendable (String) -> Void

    init(
        alive: Set<Int>, stubborn: Set<Int> = [], notClaude: Set<Int> = [], failSend: Bool = false,
        onWarn: @escaping @Sendable (String) -> Void = { _ in }
    ) {
        state = Mutex(State(alive: alive, stubborn: stubborn, notClaude: notClaude, failSend: failSend))
        self.onWarn = onWarn
    }

    var calls: [[String]] { state.withLock { $0.calls } }

    func run(
        _ executable: String, _ arguments: [String], stdin: Data?, timeout: Duration,
        onLine: (@Sendable (String) -> Void)?
    ) async -> CommandResult {
        let name = URL(fileURLWithPath: executable).lastPathComponent
        state.withLock { $0.calls.append([name] + arguments) }
        if name == "ps", let pid = arguments.last.flatMap(Int.init) {
            let comm = state.withLock { s in s.alive.contains(pid) ? (s.notClaude.contains(pid) ? "/usr/bin/vim" : "claude") : nil }
            return comm.map { CommandResult(exitCode: 0, stdout: "\($0)\n") } ?? CommandResult(exitCode: 1)
        }
        if name == "rex", arguments.first == "ls" { return CommandResult(exitCode: 0, stdout: #"{"sessions":[]}"#) }
        if name == "rex", arguments.first == "new" {
            return CommandResult(exitCode: 0, stdout: #"{"session_id":"session:n","initial_windows":[{"window_id":"window:1","block_ids":["block:1"]}]}"#)
        }
        let ok = state.withLock { s -> Bool in
            switch (name, arguments.first) {
            case ("kill", "-0"): return s.alive.contains(Int(arguments[1])!)
            case ("kill", "-TERM"):
                let pid = Int(arguments[1])!
                if !s.stubborn.contains(pid) { s.alive.remove(pid) }
                return true
            case ("rex", "send"): return !s.failSend
            default: return true
            }
        }
        if name == "rex", arguments.first == "send" { onWarn(arguments[2]) }
        return CommandResult(exitCode: ok ? 0 : 1)
    }
}

private func tempDir() -> URL {
    let url = FileManager.default.temporaryDirectory.appending(path: "kiwibridge-park-\(UUID().uuidString)")
    try? FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
    return url
}

private func writeSession(_ dir: URL, pid: Int, sid: String?, status: String, cwd: String = "/Users/dev/code/web-server") {
    struct SessionFile: Encodable {
        let pid: Int
        let cwd: String
        let status: String
        let name: String
        let sessionId: String?
    }
    do {
        let data = try JSONEncoder().encode(SessionFile(pid: pid, cwd: cwd, status: status, name: "Conversa \(pid)", sessionId: sid))
        try data.write(to: dir.appending(path: "\(pid).json"))
    } catch {
        Issue.record(error)
    }
}

private func agent(_ pid: Int, tab: String) -> Agent {
    Agent(
        pid: pid, block: "block:\(pid)", claudeSessionID: "", cwd: "/Users/dev/code/web-server", args: "",
        rexSessionID: "session:ws", rexSession: "web-server", rexWindowID: "window:\(pid)", rexWindow: tab)
}

private struct Rig {
    let sessions = tempDir()
    let support = tempDir()
    var store: ParkedStore { ParkedStore(url: support.appending(path: "parked.json")) }
    var launched: LaunchedAgentsStore { LaunchedAgentsStore(url: support.appending(path: "launched.json")) }

    func parker(_ runner: any CommandRunner, wait: Duration = .seconds(2)) -> MacParker {
        MacParker(
            rexPath: "/x/rex", sessionsFolder: sessions, store: store, launched: launched,
            waitLimit: wait, pollEvery: .milliseconds(20), exitLimit: .milliseconds(300), runner: runner)
    }
}

@Suite struct MacParkerTests {
    @Test func idleAgentIsParkedWithoutWarning() async throws {
        let rig = Rig()
        writeSession(rig.sessions, pid: 101, sid: "s-101", status: "idle")
        rig.launched.record(block: "block:101", presetID: "builder", alive: [])
        let fake = ProcessFake(alive: [101])

        let out = await rig.parker(fake).park([agent(101, tab: "b1")], now: false)

        #expect(out["block:101"] == .parked)
        #expect(!fake.calls.contains { $0.starts(with: ["rex", "send"]) })
        #expect(fake.calls.contains(["kill", "-TERM", "101"]))
        #expect(fake.calls.contains(["rex", "block", "close", "block:101"]))
        let parked = try rig.store.load()
        #expect(
            parked == [
                ParkedAgent(
                    claudeSessionID: "s-101", folder: "/Users/dev/code/web-server", rexSession: "web-server",
                    tab: "b1", presetID: "builder", name: "Conversa 101", parkedAt: parked[0].parkedAt)
            ])
    }

    @Test func snapshotIsOwnerOnly() async throws {
        let rig = Rig()
        writeSession(rig.sessions, pid: 102, sid: "s-102", status: "idle")
        _ = await rig.parker(ProcessFake(alive: [102])).park([agent(102, tab: "rev1")], now: false)
        let mode = try FileManager.default.attributesOfItem(atPath: rig.store.url.path)[.posixPermissions] as? Int
        #expect(mode == 0o600)
    }

    @Test func busyAgentIsWarnedAndParkedOnceIdle() async throws {
        let rig = Rig()
        writeSession(rig.sessions, pid: 103, sid: "s-103", status: "busy")
        let sessions = rig.sessions
        // The agent "finishes" when it reads the warning.
        let fake = ProcessFake(alive: [103]) { _ in writeSession(sessions, pid: 103, sid: "s-103", status: "idle") }
        let events = Mutex<[ParkEvent]>([])

        let out = await rig.parker(fake).park([agent(103, tab: "b2")], now: false) { e in events.withLock { $0.append(e) } }

        #expect(out["block:103"] == .parked)
        let send = try #require(fake.calls.first { $0.starts(with: ["rex", "send"]) })
        #expect(send == ["rex", "send", "-b", "block:103", MacParker.warning])
        #expect(!MacParker.warning.contains("\n"))
        #expect(fake.calls.contains(["rex", "send-key", "-b", "block:103", "enter"]))
        #expect(events.withLock { $0.contains(.waiting(agent(103, tab: "b2"))) })
    }

    @Test func stillBusyAfterTheLimitStaysRunning() async throws {
        let rig = Rig()
        writeSession(rig.sessions, pid: 104, sid: "s-104", status: "busy")
        let fake = ProcessFake(alive: [104])

        let out = await rig.parker(fake, wait: .milliseconds(100)).park([agent(104, tab: "b1")], now: false)

        guard case .leftRunning(let why)? = out["block:104"] else { Issue.record("not left running"); return }
        #expect(why.contains("Desligar agora"))
        #expect(!fake.calls.contains(["kill", "-TERM", "104"]))
        #expect(try rig.store.load().isEmpty)
    }

    @Test func nowStopsBusyOnesWithoutWarning() async throws {
        let rig = Rig()
        writeSession(rig.sessions, pid: 105, sid: "s-105", status: "busy")
        let fake = ProcessFake(alive: [105])
        let out = await rig.parker(fake).park([agent(105, tab: "b1")], now: true)
        #expect(out["block:105"] == .parked)
        #expect(!fake.calls.contains { $0.starts(with: ["rex", "send"]) })
    }

    @Test func withoutTheConversationItIsNeverStopped() async throws {
        let rig = Rig()
        writeSession(rig.sessions, pid: 106, sid: nil, status: "idle")
        let fake = ProcessFake(alive: [106, 107])
        // 107 has no record at all.
        let out = await rig.parker(fake).park([agent(106, tab: "b1"), agent(107, tab: "b2")], now: true)
        for block in ["block:106", "block:107"] {
            guard case .leftRunning? = out[block] else { Issue.record("\(block) stopped"); continue }
        }
        #expect(!fake.calls.contains { $0.first == "kill" && $0[1] == "-TERM" })
    }

    @Test func aRecordOfAnotherPidIsIgnored() async throws {
        let rig = Rig()
        // A file named 108.json that talks about pid 9: stale, not this process.
        writeSession(rig.sessions, pid: 9, sid: "s-9", status: "idle")
        try FileManager.default.moveItem(at: rig.sessions.appending(path: "9.json"), to: rig.sessions.appending(path: "108.json"))
        let out = await rig.parker(ProcessFake(alive: [108])).park([agent(108, tab: "b1")], now: true)
        guard case .leftRunning? = out["block:108"] else { Issue.record("stopped"); return }
    }

    @Test func warningThatCantBeSentLeavesItRunning() async throws {
        let rig = Rig()
        writeSession(rig.sessions, pid: 109, sid: "s-109", status: "busy")
        let fake = ProcessFake(alive: [109], failSend: true)
        let out = await rig.parker(fake).park([agent(109, tab: "b1")], now: false)
        guard case .leftRunning? = out["block:109"] else { Issue.record("stopped"); return }
        #expect(!fake.calls.contains(["kill", "-TERM", "109"]))
    }

    /// Never two copies: if it doesn't exit, it leaves the snapshot again.
    @Test func stubbornProcessLeavesTheSnapshot() async throws {
        let rig = Rig()
        writeSession(rig.sessions, pid: 110, sid: "s-110", status: "idle")
        let fake = ProcessFake(alive: [110], stubborn: [110])
        let out = await rig.parker(fake).park([agent(110, tab: "b1")], now: false)
        guard case .leftRunning? = out["block:110"] else { Issue.record("parked"); return }
        #expect(try rig.store.load().isEmpty)
        #expect(!fake.calls.contains(["rex", "block", "close", "block:110"]))
    }

    @Test func presetForResume() {
        let custom = Preset(id: "mine", name: "Meu", shortcut: "meu", model: .sonnet, effort: .low, contextWindow: 200_000, skipPermissions: false)
        let all = Preset.builtIns + [custom]
        #expect(MacParker.preset(for: ParkedAgent(claudeSessionID: "a", folder: "/x", tab: "b1", presetID: "mine"), among: all).id == "mine")
        #expect(MacParker.preset(for: ParkedAgent(claudeSessionID: "a", folder: "/x", tab: "rev2"), among: all).id == "reviewer")
        #expect(MacParker.preset(for: ParkedAgent(claudeSessionID: "a", folder: "/x", tab: "lead"), among: all).id == "lead")
        // Deleted preset, unknown tab: a blank one that asks before acting.
        let fallback = MacParker.preset(for: ParkedAgent(claudeSessionID: "a", folder: "/x", tab: "notas", presetID: "gone"), among: all)
        #expect(!fallback.skipPermissions)
    }
}

@Suite struct MacResumeTests {
    @Test func resumesInTheSameSessionAndTabAndEmptiesTheSnapshot() async throws {
        let rig = Rig()
        let folder = tempDir()
        try rig.store.save([ParkedAgent(claudeSessionID: "s-201", folder: folder.path, rexSession: "web-server", tab: "b1", presetID: "builder")])
        let fake = RexFake([
            "ls": CommandResult(exitCode: 0, stdout: #"{"sessions":[]}"#),
            "new": CommandResult(exitCode: 0, stdout: #"{"session_id":"session:n","initial_windows":[{"window_id":"window:1","block_ids":["block:1"]}]}"#),
            "client": CommandResult(exitCode: 0, stdout: #"{"clients":[]}"#),
        ])
        let parker = MacParker(rexPath: "/x/rex", sessionsFolder: rig.sessions, store: rig.store, launched: rig.launched, runner: fake)

        let failures = await parker.resume(presets: Preset.builtIns)

        #expect(failures.isEmpty)
        let new = try #require(fake.call("new"))
        #expect(Array(new.prefix(5)) == ["new", "web-server", "-c", folder.path, "--window"])
        #expect(new[5] == "b1")
        #expect(new.last?.hasSuffix("--resume s-201") == true)
        #expect(try rig.store.load().isEmpty)
    }

    @Test func aConversationAlreadyRunningIsNotOpenedTwice() async throws {
        let rig = Rig()
        try rig.store.save([ParkedAgent(claudeSessionID: "s-202", folder: "/x", tab: "b1")])
        writeSession(rig.sessions, pid: 202, sid: "s-202", status: "idle")
        let fake = ProcessFake(alive: [202])
        let parker = MacParker(rexPath: "/x/rex", sessionsFolder: rig.sessions, store: rig.store, launched: rig.launched, runner: fake)

        let failures = await parker.resume(presets: Preset.builtIns)

        #expect(failures.isEmpty)
        #expect(!fake.calls.contains { $0.first == "rex" && $0.count > 1 && $0[1] == "new" })
        #expect(try rig.store.load().isEmpty)
    }

    /// A stale record whose pid now belongs to another program, or to nobody: the agent still comes
    /// back, and stays in the snapshot until it does.
    @Test func aStaleRecordDoesNotCountAsRunning() async throws {
        let rig = Rig()
        let folder = tempDir()
        try rig.store.save([
            ParkedAgent(claudeSessionID: "s-204", folder: folder.path, rexSession: "web-server", tab: "b1"),
            ParkedAgent(claudeSessionID: "s-205", folder: "/does/not/exist", tab: "b2"),
        ])
        writeSession(rig.sessions, pid: 204, sid: "s-204", status: "idle")  // pid reused by vim
        writeSession(rig.sessions, pid: 205, sid: "s-205", status: "idle")  // pid gone
        let fake = ProcessFake(alive: [204], notClaude: [204])
        let parker = MacParker(rexPath: "/x/rex", sessionsFolder: rig.sessions, store: rig.store, launched: rig.launched, runner: fake)

        #expect(await parker.alreadyRunning(try rig.store.load()).isEmpty)

        let failures = await parker.resume(presets: Preset.builtIns)
        // s-204 came back; s-205's folder is gone, so it stays parked.
        #expect(fake.calls.contains { $0.first == "rex" && $0.last?.hasSuffix("--resume s-204") == true })
        #expect(failures["s-204"] == nil)
        #expect(failures["s-205"] != nil)
        #expect(try rig.store.load().map(\.claudeSessionID) == ["s-205"])
    }

    @Test func aFailureStaysInTheSnapshot() async throws {
        let rig = Rig()
        try rig.store.save([ParkedAgent(claudeSessionID: "s-203", folder: "/does/not/exist", tab: "b1")])
        let parker = MacParker(rexPath: "/x/rex", sessionsFolder: rig.sessions, store: rig.store, launched: rig.launched, runner: ProcessFake(alive: []))
        let failures = await parker.resume(presets: Preset.builtIns)
        #expect(failures["s-203"] != nil)
        #expect(try rig.store.load().map(\.claudeSessionID) == ["s-203"])
    }
}
