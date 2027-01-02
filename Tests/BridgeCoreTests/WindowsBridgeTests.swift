import Foundation
import Synchronization
import TestSupport
import Testing
@testable import BridgeCore

final class FakeRunner: CommandRunner {
    let answers: [String: CommandResult]
    private let calls = Mutex<[[String]]>([])
    private let inputs = Mutex<[Data?]>([])

    init(_ answers: [String: CommandResult]) { self.answers = answers }

    var recorded: [[String]] { calls.withLock { $0 } }
    var stdins: [Data?] { inputs.withLock { $0 } }
    var hostsCalled: [String] { recorded.compactMap { $0.dropLast().last } }

    func run(
        _ executable: String, _ arguments: [String], stdin: Data?, timeout: Duration,
        onLine: (@Sendable (String) -> Void)?
    ) async -> CommandResult {
        calls.withLock { $0.append(arguments) }
        inputs.withLock { $0.append(stdin) }
        let host = arguments[arguments.count - 2]
        return answers[host] ?? CommandResult(exitCode: 255, stderr: "no answer for \(host)")
    }
}

let windowsOn = CommandResult(exitCode: 0, stdout: "free_kb=22964764\r\ntotal_kb=33315772\r\n")

func journaled(parked: Bool) throws -> BridgeConfig {
    var config = BridgeConfig()
    let store = try tempParkedStore()
    if parked { try store.save(ParkedSessions(sessions: [ParkedSession(sessionID: "s1", cwd: "C:\\Users\\dev\\code\\side-project")])) }
    config.parkedStore = store
    return config
}

@Suite struct StatusTests {
    @Test func withoutTheJournalTheWindowsIsInCodeMode() async throws {
        let fake = FakeRunner(["windows": windowsOn])
        let status = await WindowsBridge(config: try journaled(parked: false), runner: fake).status()

        #expect(status.mode == .code)
        #expect(status.windows == .reachable)
        #expect(status.parked == false)
        #expect(status.windowsMemory == Memory(usedBytes: (33315772 - 22964764) * 1024, totalBytes: 33315772 * 1024))
        #expect(status.problems.isEmpty)
        #expect(fake.hostsCalled == ["windows"])
    }

    @Test func theJournalMeansGameMode() async throws {
        let status = await WindowsBridge(config: try journaled(parked: true), runner: FakeRunner(["windows": windowsOn])).status()
        #expect(status.mode == .game)
        #expect(status.windowsMemory != nil)
        #expect(status.problems.isEmpty)
    }

    @Test func aBridgeWithoutAJournalDoesNotKnowTheMode() async {
        let status = await WindowsBridge(runner: FakeRunner(["windows": windowsOn])).status()
        #expect(status.mode == .unknown)
    }

    @Test func unreachableWindows() async throws {
        let down = CommandResult(exitCode: 255, stderr: "ssh: connect to host windows port 22: Operation timed out\n")
        let status = await WindowsBridge(config: try journaled(parked: true), runner: FakeRunner(["windows": down])).status()

        #expect(status.mode == .offline)
        #expect(status.parked == nil)
        #expect(status.windowsMemory == nil)
        #expect(status.problems.count == 1)
        #expect(status.problems[0].contains("Não alcancei o Windows"))
        #expect(status.problems[0].contains("Operation timed out"))
    }

    @Test func timedOutCountsAsUnreachable() async {
        let slow = CommandResult(exitCode: 15, timedOut: true)
        let status = await WindowsBridge(runner: FakeRunner(["windows": slow])).status()
        #expect(status.mode == .offline)
        #expect(status.problems[0].contains("sem resposta em tempo"))
    }

    @Test func aPowerShellErrorIsAProblemButTheModeStillComesFromTheJournal() async throws {
        let broken = CommandResult(exitCode: 1, stderr: "Get-CimInstance: access denied")
        let status = await WindowsBridge(config: try journaled(parked: false), runner: FakeRunner(["windows": broken])).status()
        #expect(status.mode == .code)
        #expect(status.windowsMemory == nil)
        #expect(status.problems.first?.contains("erro 1") == true)
    }

    @Test func sshArgumentsMatchTheWinFunction() async throws {
        let fake = FakeRunner(["windows": windowsOn])
        _ = await WindowsBridge(runner: fake).status()
        let windowsCall = try #require(fake.recorded.first { $0.dropLast().last == "windows" })
        #expect(Array(windowsCall.prefix(5)) == ["-o", "BatchMode=yes", "-o", "ConnectTimeout=4", "windows"])
        #expect(windowsCall.last!.hasPrefix("powershell -NoProfile -NonInteractive -OutputFormat Text -EncodedCommand "))
    }

    @Test func theStatusScriptDoesNotTouchTheWSL() {
        #expect(!WindowsBridge.statusScript.contains("wsl"))
    }
}

@Suite struct PowerShellTests {
    @Test func encodedCommandRoundTrips() {
        let encoded = PowerShell.encode("\"a\" + 'b' `0 $x")
        let decoded = String(data: Data(base64Encoded: encoded)!, encoding: .utf16LittleEndian)!
        #expect(decoded == "$ProgressPreference='SilentlyContinue'\n\"a\" + 'b' `0 $x")
    }

    @Test func linesDropClixmlAndCRLF() {
        let out = "#< CLIXML\r\n<Objs Version=\"1.1.0.1\">junk</Objs>\r\nmode=on\0\r\n\r\nfree_kb=5\r\n"
        #expect(PowerShell.lines(out) == ["mode=on", "free_kb=5"])
        #expect(PowerShell.keyValues(out) == ["mode": "on", "free_kb": "5"])
    }
}

@Suite struct ProcessRunnerTests {
    @Test func writesStdinThenCloses() async {
        let big = Data(repeating: UInt8(ascii: "x"), count: 1_000_000)
        let r = await ProcessRunner().run("/usr/bin/wc", ["-c"], stdin: big, timeout: .seconds(5), onLine: nil)
        #expect(Int(r.stdout.trimmingCharacters(in: .whitespacesAndNewlines)) == 1_000_000)
    }

    @Test func stdinNobodyReads() async {
        let r = await ProcessRunner().run("/bin/sh", ["-c", "echo ok"], stdin: Data(repeating: 0, count: 1_000_000), timeout: .seconds(5), onLine: nil)
        #expect(r.succeeded && r.stdout == "ok\n")
    }

    @Test func noStdinIsClosed() async {
        let r = await ProcessRunner().run("/bin/cat", [], timeout: .seconds(5))
        #expect(r.succeeded && r.stdout.isEmpty)
    }

    @Test func capturesOutputAndExitCode() async {
        let r = await ProcessRunner().run("/bin/sh", ["-c", "echo out; echo err >&2; exit 3"], timeout: .seconds(5))
        #expect(r.stdout == "out\n")
        #expect(r.stderr == "err\n")
        #expect(r.exitCode == 3)
        #expect(!r.timedOut)
    }

    @Test func killsAfterTimeout() async {
        let (r, took) = await WallClock.time {
            await ProcessRunner().run("/bin/sleep", [WallClock.longerThanSlowRunner], timeout: .milliseconds(300))
        }
        #expect(r.timedOut)
        #expect(took < WallClock.slowRunner)
    }

    @Test func aChildHoldingTheOutputIsntATimeout() async {
        let r = await ProcessRunner().run("/bin/sh", ["-c", "sleep 3 & exit 0"], timeout: .seconds(1))
        #expect(!r.timedOut)
        #expect(r.succeeded)
    }

    @Test func cancellingKillsTheProcess() async {
        let (r, took) = await WallClock.time {
            let task = Task {
                await ProcessRunner().run("/bin/sleep", [WallClock.longerThanSlowRunner], timeout: .seconds(900))
            }
            try? await Task.sleep(for: .milliseconds(200))
            task.cancel()
            return await task.value
        }
        #expect(!r.succeeded)
        #expect(took < WallClock.slowRunner)
    }

    @Test func missingProgram() async {
        let r = await ProcessRunner().run("/nonexistent/program", [], timeout: .seconds(1))
        #expect(r.exitCode == -1)
        #expect(r.stderr.contains("a Bridge não conseguiu abrir o"))
    }
}

@Suite(.enabled(if: ProcessInfo.processInfo.environment["KIWIBRIDGE_LIVE"] == "1"))
struct LiveTests {
    @Test func realStatusInUnderFiveSeconds() async {
        let status = await WindowsBridge(config: .live()).status()
        #expect(status.mode != .offline, "\(status.problems)")
        #expect(status.mode != .unknown, "\(status.problems)")
        #expect(status.elapsedSeconds < 5)
        #expect(status.windowsMemory != nil)
    }
}
