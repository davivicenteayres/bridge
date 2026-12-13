import Foundation
import Synchronization
import Testing
@testable import BridgeCore

/// Answers each ssh host with a canned result and remembers what was asked.
final class FakeRunner: CommandRunner {
    let answers: [String: CommandResult]
    private let calls = Mutex<[[String]]>([])
    private let inputs = Mutex<[Data?]>([])

    init(_ answers: [String: CommandResult]) { self.answers = answers }

    var recorded: [[String]] { calls.withLock { $0 } }
    /// What each call got on stdin, in order.
    var stdins: [Data?] { inputs.withLock { $0 } }
    var hostsCalled: [String] { recorded.compactMap { $0.dropLast().last } }

    func run(
        _ executable: String, _ arguments: [String], stdin: Data?, timeout: Duration,
        onLine: (@Sendable (String) -> Void)?
    ) async -> CommandResult {
        calls.withLock { $0.append(arguments) }
        inputs.withLock { $0.append(stdin) }
        // arguments: -o BatchMode=yes -o ConnectTimeout=N HOST COMMAND
        let host = arguments[arguments.count - 2]
        return answers[host] ?? CommandResult(exitCode: 255, stderr: "no answer for \(host)")
    }
}

let windowsOn = CommandResult(exitCode: 0, stdout: "wsl_running=Ubuntu-24.04\r\nfree_kb=22964764\r\ntotal_kb=33315772\r\n")
let windowsOff = CommandResult(exitCode: 0, stdout: "wsl_running=\r\nfree_kb=22964764\r\ntotal_kb=33315772\r\n")
let freeOutput = CommandResult(
    exitCode: 0,
    stdout: """
                       total        used        free      shared  buff/cache   available
        Mem:     16624279552  3221225472 12000000000     1000000   500000000 13000000000
        Swap:     4294967296           0  4294967296
        """)

@Suite struct StatusTests {
    @Test func codeModeReadsBothSides() async {
        let fake = FakeRunner(["windows": windowsOn, "win": freeOutput])
        let status = await WindowsBridge(runner: fake).status()

        #expect(status.mode == .code)
        #expect(status.windows == .reachable)
        #expect(status.wsl == .running)
        #expect(status.linuxReachable == true)
        #expect(status.windowsMemory == Memory(usedBytes: (33315772 - 22964764) * 1024, totalBytes: 33315772 * 1024))
        #expect(status.wslMemory == Memory(usedBytes: 3221225472, totalBytes: 16624279552))
        #expect(status.problems.isEmpty)
    }

    @Test func gameModeIgnoresLinux() async {
        let fake = FakeRunner(["windows": windowsOff, "win": CommandResult(exitCode: 255, stderr: "Operation timed out")])
        let status = await WindowsBridge(runner: fake).status()

        #expect(status.mode == .game)
        #expect(status.wslMemory == nil)
        #expect(status.linuxReachable == nil)
        #expect(status.windowsMemory != nil)
        #expect(status.problems.isEmpty)
    }

    @Test func otherDistroRunningIsStillGameMode() async {
        let other = CommandResult(exitCode: 0, stdout: "wsl_running=docker-desktop,Debian\r\nfree_kb=1\r\ntotal_kb=2\r\n")
        let status = await WindowsBridge(runner: FakeRunner(["windows": other])).status()
        #expect(status.wsl == .stopped)
    }

    @Test func distroMatchIgnoresCase() async {
        let lower = CommandResult(exitCode: 0, stdout: "wsl_running=ubuntu-24.04\nfree_kb=1\ntotal_kb=2\n")
        let status = await WindowsBridge(runner: FakeRunner(["windows": lower, "win": freeOutput])).status()
        #expect(status.wsl == .running)
    }

    @Test func unreachableWindows() async {
        let down = CommandResult(exitCode: 255, stderr: "ssh: connect to host 192.168.1.20 port 22: Operation timed out\n")
        let status = await WindowsBridge(runner: FakeRunner(["windows": down])).status()

        #expect(status.mode == .offline)
        #expect(status.wsl == .unknown)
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

    @Test func wslOnButLinuxSilent() async {
        let fake = FakeRunner(["windows": windowsOn, "win": CommandResult(exitCode: 255, stderr: "Connection refused")])
        let status = await WindowsBridge(runner: fake).status()

        #expect(status.mode == .code)
        #expect(status.linuxReachable == false)
        #expect(status.wslMemory == nil)
        #expect(status.problems == ["O lado dos agentes está ligado, mas não respondeu (ssh win, porta 2222)"])
    }

    @Test func powershellErrorWithoutStateIsUnknown() async {
        let broken = CommandResult(exitCode: 1, stderr: "wsl: command not found")
        let status = await WindowsBridge(runner: FakeRunner(["windows": broken])).status()
        #expect(status.mode == .unknown)
        #expect(status.problems.first?.contains("erro 1") == true)
    }

    @Test func sshArgumentsMatchTheWinFunction() async throws {
        let fake = FakeRunner(["windows": windowsOff])
        _ = await WindowsBridge(runner: fake).status()
        let windowsCall = try #require(fake.recorded.first { $0.dropLast().last == "windows" })
        #expect(Array(windowsCall.prefix(5)) == ["-o", "BatchMode=yes", "-o", "ConnectTimeout=4", "windows"])
        #expect(windowsCall.last!.hasPrefix("powershell -NoProfile -NonInteractive -OutputFormat Text -EncodedCommand "))
    }
}

@Suite struct PowerShellTests {
    @Test func encodedCommandRoundTrips() {
        let encoded = PowerShell.encode("\"a\" + 'b' `0 $x")
        let decoded = String(data: Data(base64Encoded: encoded)!, encoding: .utf16LittleEndian)!
        #expect(decoded == "$ProgressPreference='SilentlyContinue'\n\"a\" + 'b' `0 $x")
    }

    @Test func linesDropClixmlAndCRLF() {
        let out = "#< CLIXML\r\n<Objs Version=\"1.1.0.1\">junk</Objs>\r\nwsl_running=Ubuntu\0\r\n\r\nfree_kb=5\r\n"
        #expect(PowerShell.lines(out) == ["wsl_running=Ubuntu", "free_kb=5"])
        #expect(PowerShell.keyValues(out) == ["wsl_running": "Ubuntu", "free_kb": "5"])
    }

    @Test func parseFreeNeedsMemLine() {
        #expect(WindowsBridge.parseFree("garbage") == nil)
        #expect(WindowsBridge.parseFree("Mem: 100 40 60") == Memory(usedBytes: 40, totalBytes: 100))
    }
}

@Suite struct ProcessRunnerTests {
    @Test func writesStdinThenCloses() async {
        let big = Data(repeating: UInt8(ascii: "x"), count: 1_000_000)
        let r = await ProcessRunner().run("/usr/bin/wc", ["-c"], stdin: big, timeout: .seconds(5), onLine: nil)
        #expect(Int(r.stdout.trimmingCharacters(in: .whitespacesAndNewlines)) == 1_000_000)
    }

    /// A command that never reads stdin finishes anyway; the writer doesn't hold it up.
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
        let clock = ContinuousClock()
        let start = clock.now
        let r = await ProcessRunner().run("/bin/sleep", ["10"], timeout: .milliseconds(300))
        #expect(r.timedOut)
        #expect(clock.now - start < .seconds(8))
    }

    @Test func cancellingKillsTheProcess() async {
        let clock = ContinuousClock()
        let start = clock.now
        let task = Task { await ProcessRunner().run("/bin/sleep", ["10"], timeout: .seconds(30)) }
        try? await Task.sleep(for: .milliseconds(200))
        task.cancel()
        let r = await task.value
        #expect(!r.succeeded)
        #expect(clock.now - start < .seconds(8))
    }

    @Test func missingProgram() async {
        let r = await ProcessRunner().run("/nonexistent/program", [], timeout: .seconds(1))
        #expect(r.exitCode == -1)
        #expect(r.stderr.contains("não consegui rodar"))
    }
}

/// Talks to the real Windows. Only with KIWIBRIDGE_LIVE=1, since it needs the home network.
@Suite(.enabled(if: ProcessInfo.processInfo.environment["KIWIBRIDGE_LIVE"] == "1"))
struct LiveTests {
    @Test func realStatusInUnderFiveSeconds() async {
        let status = await WindowsBridge().status()
        #expect(status.mode != .offline, "\(status.problems)")
        #expect(status.mode != .unknown, "\(status.problems)")
        #expect(status.elapsedSeconds < 5)
        #expect(status.windowsMemory != nil)
    }
}
