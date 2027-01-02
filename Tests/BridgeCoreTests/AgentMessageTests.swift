import Foundation
import Synchronization
import TestSupport
import Testing
@testable import BridgeCore

private let macID = "5af853de-38d0-483b-94c0-0f58eb87dc79"
private let winID = "4c86d518-b982-4015-a022-6f47f914e501"
private let sent = CommandResult(
    exitCode: 0, stdout: "Sending your prompt to the background session (5af853de)…\r\nSent your prompt to the background session (5af853de); opening it…")
private let sentToWindows = CommandResult(exitCode: 0, stdout: "Sent your prompt to the background session (4c86d518); opening it…")
private let woke = CommandResult(exitCode: 0, stdout: "note: woke session 5af853de with its saved options.\nbackgrounded · 5af853de · side-project-b1\n")

private func isList(_ call: CallRunner.Call) -> Bool { call.arguments.contains("--json") }
private func isTyped(_ call: CallRunner.Call) -> Bool { call.arguments.contains(AgentMessage.script) }

private func session(pid: Int? = 60552, status: String? = "idle", waitingFor: String? = nil, kind: String = "background") -> CommandResult {
    let alive = pid.map { "\"pid\":\($0)," } ?? ""
    let doing = (status.map { "\"status\":\"\($0)\"," } ?? "") + (waitingFor.map { "\"waitingFor\":\"\($0)\"," } ?? "")
    return CommandResult(
        exitCode: 0,
        stdout:
            "[{\(alive)\(doing)\"id\":\"5af853de\",\"cwd\":\"/private/tmp\",\"kind\":\"\(kind)\",\"startedAt\":1797268338669,\"sessionId\":\"\(macID)\",\"name\":\"side-project-b1\",\"state\":\"done\"}]"
    )
}

private func mac(_ runner: any CommandRunner, claude: String = "/Users/dev/.local/bin/claude") -> BackgroundSessions {
    var config = BackgroundSessionsConfig.lookingOnce
    config.macClaudePath = claude
    config.accepts = []
    return BackgroundSessions(device: .mac, config: config, runner: runner)
}

private func typed(_ runner: CallRunner) throws -> [String] {
    let input = try #require(runner.recorded.last?.stdin)
    return input.split(separator: 0, omittingEmptySubsequences: false).dropLast().map { String(decoding: $0, as: UTF8.self) }
}

@Suite struct AgentMessageTests {
    @Test func anIdleAgentGetsTheExactTextAfterADoubleDash() async throws {
        let runner = CallRunner { isList($0) ? session() : sent }
        let text = "linha \"um\"\n$HOME `ls` 'ção' 🙂 \\n\n"
        #expect(await mac(runner).send(text, to: macID) == .delivered)
        let command = try typed(runner)
        #expect(command.suffix(4) == ["--resume", macID, "--", BackgroundSessions.macWord(text)])
        #expect(!command.contains("--bg"))
    }

    @Test(arguments: ["busy", "waiting"]) func aBusyAgentReadsItLater(status: String) async {
        let runner = CallRunner { isList($0) ? session(status: status) : sent }
        #expect(await mac(runner).send("oi", to: macID) == .queued)
    }

    @Test func onlyAPermissionPromptSaysTheAgentWaitsForLeave() async throws {
        for (waiting, want) in [("permission prompt", MessageOutcome.queuedBehindPermission), ("input needed", .queued)] {
            let runner = CallRunner { isList($0) ? session(status: "waiting", waitingFor: waiting) : sent }
            #expect(await mac(runner).send("sim", to: macID) == want)
            #expect(runner.recorded.filter(isTyped).count == 1)
            #expect(try typed(runner).suffix(4) == ["--resume", macID, "--", BackgroundSessions.macWord("sim")])
        }
    }

    @Test func anAgentAskingSomethingRefusesIt() async {
        let refused = CommandResult(
            exitCode: 0,
            stdout:
                "That\u{1B}[1Csession\u{1B}[1Cis running. Your\u{1B}[1Cprompt\u{1B}[1Cwas\u{1B}[1Cnot\u{1B}[1Csent\u{1B}[1Cto\u{1B}[1Cit:\u{1B}[1Cit\u{1B}[1Cis\u{1B}[1Cwaiting\u{1B}[1Con\u{1B}[1Cyour\u{1B}[1Canswer\u{1B}[1Cto\u{1B}[1Ca\r\r\nquestion."
        )
        let runner = CallRunner { isList($0) ? session(status: "waiting") : refused }
        #expect(await mac(runner).send("verde", to: macID) == .needsAnswer)
    }

    @Test func withoutTheConfirmationItNeverSaysDeliveredAndNeverSendsAgain() async {
        let runner = CallRunner { isList($0) ? session() : CommandResult(exitCode: AgentMessage.tooLongCode, stdout: "❯ oi\r\noi!") }
        #expect(await mac(runner).send("oi", to: macID) == .unsure("o Claude Code não confirmou."))
        #expect(runner.recorded.filter(isTyped).count == 1)
    }

    @Test func aConfirmationOfAnotherAgentOrInsideATextIsNotADelivery() async {
        for said in ["Sent your prompt to the background session (4c86d518); opening it…", "❯ ele disse: Sent your prompt to the background session"] {
            let runner = CallRunner { isList($0) ? session() : CommandResult(exitCode: 0, stdout: said) }
            #expect(await mac(runner).send("oi", to: macID) == .unsure("o Claude Code não confirmou."))
        }
    }

    @Test func aSleepingAgentWakesWithTheMessage() async throws {
        let runner = asleepThen(session())
        #expect(await mac(runner).send("oi", to: macID) == .delivered)
        let sent = runner.recorded.filter { !isList($0) }.map { $0.arguments.suffix(5) }
        #expect(sent == [["--resume", macID, "--bg", "--", "oi"]])
    }

    private func asleepThen(_ after: CommandResult) -> CallRunner {
        let hasWoken = Mutex(false)
        return CallRunner { call in
            guard isList(call) else {
                hasWoken.withLock { $0 = true }
                return woke
            }
            return hasWoken.withLock { $0 } ? after : session(pid: nil, status: nil)
        }
    }

    @Test func aMessageToASleepingAgentArrivedOnlyIfTheAgentStands() async {
        let stillAsleep = await mac(asleepThen(session(pid: nil, status: nil))).send("oi", to: macID)
        #expect(stillAsleep == .notDelivered("ele não ficou de pé depois de retomar"))
        let gone = await mac(asleepThen(CommandResult(exitCode: 0, stdout: "[]"))).send("oi", to: macID)
        #expect(gone == .notDelivered("ele não apareceu na lista depois de retomar"))
        guard case .unsure = await mac(asleepThen(CommandResult(exitCode: 1, stderr: "supervisor did not respond"))).send("oi", to: macID) else {
            Issue.record("sem lista não se sabe se chegou")
            return
        }
    }

    @Test func aCopyIsStoppedAndIsNotADelivery() async {
        let copied = CommandResult(exitCode: 0, stdout: "note: started a copy as 3fee4044.\nbackgrounded · 3fee4044\n")
        let runner = CallRunner { isList($0) ? session(pid: nil, status: nil) : $0.arguments.contains("stop") ? CommandResult(exitCode: 0) : copied }
        #expect(await mac(runner).send("oi", to: macID) == .notDelivered("o Claude Code abriu uma cópia do agente em vez de acordar ele. Parei a cópia."))
        #expect(runner.recorded.last?.arguments.suffix(2) == ["stop", "3fee4044"])
    }

    @Test func anAgentOpenInATerminalOrGoneGetsNothing() async {
        let open = CallRunner { _ in session(kind: "interactive") }
        #expect(await mac(open).send("oi", to: macID) == .notDelivered("esse agente está aberto num terminal."))
        let gone = CallRunner { _ in CommandResult(exitCode: 0, stdout: "[]") }
        #expect(await mac(gone).send("oi", to: macID) == .notDelivered("não achei mais esse agente."))
        #expect(open.recorded.allSatisfy(isList) && gone.recorded.allSatisfy(isList))
    }

    @Test(arguments: ["", " \n", "/compact", "  !ls", "-p oi", "a\u{1B}[2J", String(repeating: "a", count: 4001)])
    func whatClaudeWouldNotTakeIsRefusedBeforeAnything(text: String) async {
        let runner = CallRunner { _ in session() }
        guard case .notDelivered = await mac(runner).send(text, to: macID) else {
            Issue.record("devia recusar")
            return
        }
        #expect(runner.recorded.isEmpty)
    }

    @Test func twoMessagesToASleepingAgentWakeItOnce() async {
        let awake = Mutex(false)
        let runner = CallRunner { call in
            if isList(call) { return awake.withLock { $0 } ? session(status: "busy") : session(pid: nil, status: nil) }
            if isTyped(call) { return sent }
            Thread.sleep(forTimeInterval: 0.1)
            awake.withLock { $0 = true }
            return woke
        }
        let sessions = mac(runner)
        async let first = sessions.send("um", to: macID)
        async let second = sessions.send("dois", to: macID.uppercased())
        let both = await [first, second]
        #expect(both.contains(.delivered) && both.contains(.queued))
        #expect(runner.recorded.filter { $0.arguments.contains("--bg") }.count == 1)
        #expect(runner.recorded.filter(isTyped).count == 1)
    }

    @Test func onWindowsTheTextGoesPackedToATerminalOverThere() async throws {
        let runner = CallRunner { isList($0) || !isTyped($0) ? CommandResult(exitCode: 0, stdout: "[\(Sample.winIdle)]") : sentToWindows }
        let sessions = BackgroundSessions(device: .windows, runner: runner)
        #expect(await sessions.send("olha \"isto\"\naqui", to: winID) == .delivered)
        let command = try typed(runner)
        #expect(command.contains("-tt"))
        let encoded = try #require(command.last?.split(separator: " ").last)
        let bytes = try #require(Data(base64Encoded: String(encoded)))
        let script = try #require(String(data: bytes, encoding: .utf16LittleEndian))
        let packed = try #require(script.firstMatch(of: /FromBase64String\('([^']+)'\)/)?.1)
        let small = try #require(Data(base64Encoded: String(packed)))
        let json = try (small as NSData).decompressed(using: .zlib) as Data
        let job = try JSONDecoder().decode(WindowsJob.self, from: json)
        #expect(job == WindowsJob(cmdline: "--resume \(winID) -- \"olha \\\"isto\\\"\naqui\"", dir: "C:\\Users\\dev\\code\\side-project"))
    }

    @Test(arguments: [60552, nil]) func theTextNeverGoesToTheLog(pid: Int?) async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("kb-message-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        let log = BridgeLog(file: LogFile(folder: folder), toSystem: false, home: "/Users/dev")
        for text in ["~/zq71", "zq71"] {
            let failed = CommandResult(exitCode: 1, stderr: "error: could not send \(text)")
            let base = CallRunner { isList($0) ? session(pid: pid) : failed }
            _ = await mac(LoggedRunner(base, log: log)).send(text, to: macID)
        }
        let files = try FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil)
        let written = try files.map { try String(contentsOf: $0, encoding: .utf8) }.joined()
        #expect(written.contains("claude --resume"))
        #expect(!written.contains("zq71"))
    }
}

@Suite struct HiddenTerminalTests {
    private func fake(_ body: String) throws -> URL {
        let file = FileManager.default.temporaryDirectory.appendingPathComponent("kb-fake-claude-\(UUID().uuidString)")
        try Data(("#!/bin/zsh -f\n" + body).utf8).write(to: file)
        try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: file.path)
        return file
    }

    private func run(_ command: [String], seconds: Int = 20) async -> CommandResult {
        await ProcessRunner().run(
            AgentMessage.shellPath, AgentMessage.arguments(to: macID, seconds: seconds), stdin: AgentMessage.input(command), timeout: .seconds(seconds + 10),
            onLine: nil)
    }

    @Test func theProgramSeesATerminalAndTheExactTextAndIsClosedOnceItConfirms() async throws {
        let got = FileManager.default.temporaryDirectory.appendingPathComponent("kb-got-\(UUID().uuidString)")
        let claude = try fake(
            #"[[ -t 0 && -t 1 ]] || exit 9; print -rn -- "$2" > "$1"; print $$ > "$1.pid"; print "Sent your prompt to the background session (5af853de); opening it…"; exec /bin/sleep \#(WallClock.longerThanSlowRunner)"#
        )
        defer { for file in [claude, got, got.appendingPathExtension("pid")] { try? FileManager.default.removeItem(at: file) } }
        let text = "um \"dois\" 'três'\n$HOME `ls` $(ls) 🙂 \\ \\n ; * ?\n\n"
        let (result, took) = await WallClock.time {
            await run(AgentMessage.macCommand([got.path, text], folder: "/private/tmp", claudePath: claude.path), seconds: 600)
        }
        #expect(AgentMessage.outcome(result, of: macID, busy: false) == .delivered)
        #expect(took < WallClock.slowRunner)
        #expect(try String(contentsOf: got, encoding: .utf8) == text)
        let raw = try String(contentsOf: got.appendingPathExtension("pid"), encoding: .utf8)
        let pid = try #require(pid_t(raw.trimmingCharacters(in: .whitespacesAndNewlines)))
        for _ in 0..<50 where kill(pid, 0) == 0 { try await Task.sleep(for: .milliseconds(100)) }
        #expect(kill(pid, 0) != 0)
    }

    @Test func aRefusalIsReadWholeAndAProgramThatHangsIsNotADelivery() async throws {
        let refusing = try fake(#"print "Your prompt was not sent to it: it is waiting on your answer to a"; print "question."; exit 1"#)
        let hanging = try fake("print carregando; exec /bin/sleep 60")
        defer { for file in [refusing, hanging] { try? FileManager.default.removeItem(at: file) } }
        #expect(AgentMessage.outcome(await run([refusing.path]), of: macID, busy: false) == .needsAnswer)
        let hung = await run([hanging.path], seconds: 1)
        #expect(hung.exitCode == AgentMessage.tooLongCode)
        #expect(AgentMessage.outcome(hung, of: macID, busy: false) == .unsure("o Claude Code não confirmou."))
    }
}
