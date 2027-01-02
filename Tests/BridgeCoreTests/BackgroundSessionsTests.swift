import Foundation
import Synchronization
import TestSupport
import Testing
@testable import BridgeCore

final class CallRunner: CommandRunner {
    struct Call: Sendable {
        var executable: String
        var arguments: [String]
        var stdin: Data?
        var timeout: Duration = .zero
    }

    private let answer: @Sendable (Call) -> CommandResult
    private let calls = Mutex<[Call]>([])

    init(_ answer: @escaping @Sendable (Call) -> CommandResult) { self.answer = answer }

    var recorded: [Call] { calls.withLock { $0 } }

    func run(
        _ executable: String, _ arguments: [String], stdin: Data?, timeout: Duration,
        onLine: (@Sendable (String) -> Void)?
    ) async -> CommandResult {
        let call = Call(executable: executable, arguments: arguments, stdin: stdin, timeout: timeout)
        calls.withLock { $0.append(call) }
        return answer(call)
    }
}

struct WindowsJob: Decodable, Equatable {
    var cmdline: String
    var dir: String?
}

enum Sample {
    static let macWorking =
        #"{"pid":60552,"id":"5af853de","cwd":"/private/tmp/work","kind":"background","startedAt":1797268338669,"sessionId":"5af853de-38d0-483b-94c0-0f58eb87dc79","name":"side-project-b1","status":"busy","state":"working"}"#
    static let macStopped =
        #"{"id":"5af853de","cwd":"/private/tmp/work","kind":"background","startedAt":1797268338014,"sessionId":"5af853de-38d0-483b-94c0-0f58eb87dc79","name":"side-project-b1","state":"done"}"#
    static let winIdle =
        #"{"pid":13196,"id":"4c86d518","cwd":"C:\\Users\\dev\\code\\side-project","kind":"background","startedAt":1797261269617,"sessionId":"4c86d518-b982-4015-a022-6f47f914e501","name":"side-project-rev","status":"idle","state":"done"}"#
    static let winBlocked =
        #"{"pid":13196,"id":"4c86d518","cwd":"C:\\Users\\dev\\code\\side-project","kind":"background","startedAt":1797261269617,"sessionId":"4c86d518-b982-4015-a022-6f47f914e501","name":"side-project-rev","status":"idle","state":"blocked"}"#
    static let winAsleep =
        #"{"id":"4c86d518","cwd":"C:\\Users\\dev\\code\\side-project","kind":"background","startedAt":1797256610638,"sessionId":"4c86d518-b982-4015-a022-6f47f914e501","name":"side-project-rev","state":"done"}"#
    static let winStopped =
        #"{"id":"4c86d518","cwd":"C:\\Users\\dev\\code\\side-project","kind":"background","startedAt":1797256610638,"sessionId":"4c86d518-b982-4015-a022-6f47f914e501","name":"side-project-rev","state":"stopped"}"#
    static let interactive =
        #"{"pid":5715,"cwd":"/Users/dev/code/work/web-server","kind":"interactive","startedAt":1797200000000,"sessionId":"0b1c2d3e-4f50-4617-8899-aabbccddeeff","name":"web-server","status":"idle"}"#

    static func list(_ entries: String...) -> CommandResult {
        CommandResult(exitCode: 0, stdout: "[\n  " + entries.joined(separator: ",\n  ") + "\n]\n")
    }

    static let started = CommandResult(
        exitCode: 0,
        stdout: """
            Starting background service…
            backgrounded · 7c5dcf5d · side-project-b1
              claude agents             list sessions
              claude attach 7c5dcf5d    open in this terminal
            """)
}

func windowsJob(_ call: CallRunner.Call) throws -> WindowsJob {
    #expect(call.arguments.last == BackgroundSessions.windowsCommand)
    let line = try #require(call.stdin.map { String(decoding: $0, as: UTF8.self) })
    let json = try #require(Data(base64Encoded: line.trimmingCharacters(in: .whitespacesAndNewlines)))
    return try JSONDecoder().decode(WindowsJob.self, from: json)
}

extension BackgroundSessionsConfig {
    static var lookingOnce: Self {
        var config = Self()
        (config.lookWait, config.seenWithin, config.backWithin) = (.milliseconds(1), .zero, .zero)
        (config.settlesWithin, config.falls) = (.zero, Falls())
        return config
    }
}

func unseen(_ shortID: String, _ name: String) -> StartedSession {
    var session = StartedSession(shortID: shortID, name: name)
    session.seen = .unseen
    return session
}

func sessions(_ device: SessionDevice, claude: String = "/opt/claude", _ answer: @escaping @Sendable (CallRunner.Call) -> CommandResult) -> (
    BackgroundSessions, CallRunner
) {
    var config = BackgroundSessionsConfig.lookingOnce
    config.macClaudePath = claude
    let runner = CallRunner(answer)
    return (BackgroundSessions(device: device, config: config, runner: runner), runner)
}

@Suite struct BackgroundListTests {
    @Test func macSamplesDecode() async {
        let (bg, runner) = sessions(.mac) { _ in Sample.list(Sample.macWorking, Sample.interactive) }
        let list = await bg.list()
        #expect(list.problem == nil)
        #expect(list.device == .mac)
        #expect(runner.recorded[0].executable == "/bin/zsh")
        #expect(runner.recorded[0].arguments == ["-l", "-c", BackgroundSessions.macScript, "kb-claude", "~", "/opt/claude", "agents", "--json", "--all"])

        let working = list.sessions[0]
        #expect(working.shortID == "5af853de")
        #expect(working.sessionID == "5af853de-38d0-483b-94c0-0f58eb87dc79")
        #expect(working.name == "side-project-b1")
        #expect(working.cwd == "/private/tmp/work")
        #expect(working.kind == .background)
        #expect(working.state == .working)
        #expect(working.status == .busy)
        #expect(working.pid == 60552)
        #expect(working.startedAt == Date(timeIntervalSince1970: 1_797_268_338.669))
        #expect(working.isAlive && !working.isAsleep)

        let terminal = list.sessions[1]
        #expect(terminal.kind == .interactive)
        #expect(terminal.shortID == nil && terminal.state == nil)
        #expect(terminal.isAlive && !terminal.isAsleep)
    }

    @Test func asleepIsNormal() async {
        let (bg, _) = sessions(.windows) { _ in Sample.list(Sample.winIdle, Sample.winBlocked, Sample.winAsleep, Sample.winStopped) }
        let list = await bg.list()
        #expect(list.problem == nil)
        #expect(list.sessions.map(\.state) == [.done, .blocked, .done, .stopped])
        #expect(list.sessions.map(\.isAlive) == [true, true, false, false])
        #expect(list.sessions.map(\.isAsleep) == [false, false, true, false])
        #expect(list.sessions[0].cwd == #"C:\Users\dev\code\side-project"#)
        #expect(list.sessions[1].waitingFor == nil)
    }

    @Test func stoppedOnMacLooksAsleep() async {
        let (bg, _) = sessions(.mac) { _ in Sample.list(Sample.macStopped) }
        let session = await bg.list().sessions[0]
        #expect(!session.isAlive && session.isAsleep && session.status == nil)
    }

    @Test func unknownValuesAndBrokenEntriesDoNotBreakTheList() async {
        let odd = #"{"id":"aa11bb22","cwd":"/w","kind":"remote","startedAt":1,"state":"paused","status":"thinking","pid":7}"#
        let broken = #"{"id":"cc33dd44","kind":"background"}"#
        let (bg, _) = sessions(.mac) { _ in Sample.list(odd, broken, Sample.macWorking) }
        let list = await bg.list()
        #expect(list.problem == nil)
        #expect(list.sessions.count == 2)
        #expect(list.sessions[0].kind == .other("remote"))
        #expect(list.sessions[0].state == .other("paused"))
        #expect(list.sessions[0].status == .other("thinking"))
    }

    @Test func anAgentWithoutItsStartStaysAndOneWithoutFolderIsToldByItsFieldsOnly() async throws {
        let noStart = #"{"pid":7,"id":"aa11bb22","sessionId":"5af853de-38d0-483b-94c0-0f58eb87d111","cwd":"/w","kind":"background","state":"done"}"#
        let (bg, _) = sessions(.mac) { _ in Sample.list(noStart) }
        let session = try #require(await bg.list().sessions.first)
        #expect(session.startedAt == nil && session.isAlive)
        let agent = try #require(Agent(session: session, on: .mac))
        #expect(agent.runningSeconds == nil && agent.isRunning)
        func told(_ text: String) throws -> String {
            BackgroundSessions.leftOut(try JSONDecoder().decode(BackgroundSessions.Fields.self, from: Data(text.utf8)))
        }
        let line = try told(#"{"name":"segredo","startedAt":1}"#)
        #expect(line.contains("cwd nem kind") && !line.contains("segredo"))
        #expect(try told(#"{"cwd":"/x","kind":"background","pid":"sete"}"#).contains("não sei ler"))
    }

    @Test func loginShellNoiseBeforeTheJson() async {
        let noisy = CommandResult(exitCode: 0, stdout: "Welcome [dev]\nnvm: using v22\n" + Sample.list(Sample.macWorking).stdout)
        let (bg, _) = sessions(.mac) { _ in noisy }
        #expect(await bg.list().sessions.count == 1)
    }

    @Test func emptyListIsFine() async {
        let (bg, _) = sessions(.windows) { _ in CommandResult(exitCode: 0, stdout: "[]\r\n") }
        let list = await bg.list()
        #expect(list.sessions.isEmpty && list.problem == nil)
    }

    @Test(arguments: [
        (CommandResult(exitCode: 0, stdout: "oops"), "O Claude Code do Windows respondeu num formato que não conheço."),
        (
            CommandResult(exitCode: 255, stderr: "ssh: connect to host windows: Operation timed out"),
            "Não alcancei o Windows. Ele está ligado e na mesma rede de casa?"
        ),
        (CommandResult(exitCode: 127, stderr: "claude.exe não encontrado"), "Não achei o Claude Code nesse computador."),
        (CommandResult(exitCode: 15, timedOut: true), "A lista de agentes passou do tempo."),
        (CommandResult(exitCode: 1, stderr: "error: supervisor did not respond\n"), "A lista de agentes saiu com erro 1: error: supervisor did not respond"),
    ])
    func problems(result: CommandResult, problem: String) async {
        let (bg, _) = sessions(.windows) { _ in result }
        let list = await bg.list()
        #expect(list.sessions.isEmpty)
        #expect(list.problem == problem)
    }

    @Test func windowsGoesThroughSshAndPowerShell() async throws {
        let (bg, runner) = sessions(.windows) { _ in Sample.list() }
        _ = await bg.list()
        let call = runner.recorded[0]
        #expect(call.executable == "/usr/bin/ssh")
        #expect(call.arguments.dropLast().last == "windows")
        #expect(call.arguments.last?.hasPrefix("powershell -NoProfile -NonInteractive") == true)
        #expect(try windowsJob(call) == WindowsJob(cmdline: "agents --json --all", dir: nil))
    }
}

@Suite struct BackgroundStartTests {
    let request = SessionStart(
        name: "side-project-b1", folder: "/Users/dev/code/side-project", prompt: "Entre no canal: kiwi join abc",
        options: ["--model", "claude-opus-5-5", "--append-system-prompt", "Use \"aspas\" e $HOME.\nLinha 2."])

    @Test func macRunsInTheFolderWithClosedStdin() async {
        let (bg, runner) = sessions(.mac) { _ in Sample.started }
        let started = await bg.start(request)
        #expect(started == .success(unseen("7c5dcf5d", "side-project-b1")))
        #expect(
            runner.recorded[0].arguments
                == ["-l", "-c", BackgroundSessions.macScript, "kb-claude", "/Users/dev/code/side-project", "/opt/claude", "--bg", "--name", "side-project-b1"]
                + request.options + ["Entre no canal: kiwi join abc"])
    }

    @Test func windowsArgumentsSurviveTheCommandLine() async throws {
        var win = request
        win.folder = #"C:\Users\dev\code\side-project"#
        let (bg, runner) = sessions(.windows) { _ in Sample.started }
        #expect(await bg.start(win) == .success(unseen("7c5dcf5d", "side-project-b1")))
        let job = try windowsJob(runner.recorded[0])
        #expect(job.dir == win.folder)
        #expect(windowsArgv(job.cmdline) == ["--bg", "--name", "side-project-b1"] + win.options + ["Entre no canal: kiwi join abc"])
    }

    @Test func withoutAMessageNothingGoesAfterTheOptions() async throws {
        var quiet = request
        quiet.prompt = nil
        let (mac, macRunner) = sessions(.mac) { _ in Sample.started }
        #expect(await mac.start(quiet) == .success(unseen("7c5dcf5d", "side-project-b1")))
        #expect(Array(macRunner.recorded[0].arguments.suffix(3 + quiet.options.count)) == ["--bg", "--name", "side-project-b1"] + quiet.options)
        quiet.folder = #"C:\Users\dev\code\side-project"#
        let (windows, runner) = sessions(.windows) { _ in Sample.started }
        #expect(await windows.start(quiet) == .success(unseen("7c5dcf5d", "side-project-b1")))
        #expect(windowsArgv(try windowsJob(runner.recorded[0]).cmdline) == ["--bg", "--name", "side-project-b1"] + quiet.options)
    }

    @Test(arguments: [
        "simples", "com espaço", "aspas \"no meio\"", #"barra no fim\"#, #"C:\pasta com espaço\"#, #"\\servidor\x"#, #"barras \\" e aspas"#,
        "ação ünïcode 🥝", "$(rm -rf ~) `ls` & | < > ^ % ! ;", "'simples' e \"duplas\"", "", "linha 1\nlinha 2\ttab", #"\""#, #"a\\\"b"#,
    ])
    func windowsQuoteRoundTrips(argument: String) {
        let line = BackgroundSessions.windowsCommandLine(["x", argument, "y"])
        #expect(windowsArgv(line) == ["x", argument, "y"])
    }

    @Test func aNoteAloneIsNotACopy() async {
        let noted = CommandResult(exitCode: 0, stdout: "note: something the Claude Code wanted to say\nbackgrounded · 9e8d7c6b\n")
        let (bg, _) = sessions(.mac) { _ in noted }
        let started = await bg.start(request)
        #expect((try? started.get())?.note == "something the Claude Code wanted to say")
        #expect((try? started.get())?.isCopy == false)
    }

    @Test func noIdInTheOutputIsAnError() async {
        let (bg, _) = sessions(.mac) { _ in CommandResult(exitCode: 0, stdout: "hello\n") }
        #expect(await bg.start(request) == .failure(.failed("Abrir o agente: o Claude Code não disse qual agente abriu.")))
    }

    @Test func missingFolder() async {
        let (bg, _) = sessions(.windows) { _ in CommandResult(exitCode: 126, stderr: "pasta não existe") }
        var win = request
        win.folder = #"C:\nao\existe"#
        #expect(await bg.start(win) == .failure(.folderMissing(#"C:\nao\existe"#)))
    }

    @Test(arguments: ["", "-h", "a b", "x;y", "ação", String(repeating: "a", count: 65), "../x", "a/b"])
    func badNamesNeverRun(name: String) async {
        var bad = request
        bad.name = name
        let (bg, runner) = sessions(.mac) { _ in Sample.started }
        guard case .failure(.invalid) = await bg.start(bad) else {
            Issue.record("aceitou \(name)")
            return
        }
        #expect(runner.recorded.isEmpty)
    }

    @Test(arguments: [
        (SessionDevice.mac, ""), (.mac, "relativa"), (.mac, "/Users/dev/../root"), (.mac, "/Users/dev/x\u{1B}[2~"), (.mac, #"C:\Users\dev"#),
        (.windows, "/Users/dev"), (.windows, #"Users\dev"#), (.windows, #"C:\Users\..\Windows"#), (.windows, #"C:\a"b"#),
        (.windows, #"\\servidor\pasta"#), (.windows, "C:\\a\nb"), (.windows, "C:"),
    ])
    func badFoldersNeverRun(device: SessionDevice, folder: String) async {
        var bad = request
        bad.folder = folder
        let (bg, runner) = sessions(device) { _ in Sample.started }
        #expect(await bg.start(bad) == .failure(.invalid("Pasta inválida: \(folder)")))
        #expect(runner.recorded.isEmpty)
    }

    @Test(arguments: ["", "  \n ", "-p oi", "oi\u{1B}[2~", "oi\r", String(repeating: "a", count: 4001)])
    func badPromptsNeverRun(prompt: String) async {
        var bad = request
        bad.prompt = prompt
        let (bg, runner) = sessions(.mac) { _ in Sample.started }
        guard case .failure(.invalid) = await bg.start(bad) else {
            Issue.record("aceitou o recado")
            return
        }
        #expect(runner.recorded.isEmpty)
    }

    @Test(arguments: [["--bg"], ["-p"], ["--print"], ["--resume", "x"], ["--name", "x"], ["--name=x"], ["-c"], ["--model", "a\u{7}"]])
    func badOptionsNeverRun(options: [String]) async {
        var bad = request
        bad.options = options
        let (bg, runner) = sessions(.mac) { _ in Sample.started }
        guard case .failure(.invalid) = await bg.start(bad) else {
            Issue.record("aceitou \(options)")
            return
        }
        #expect(runner.recorded.isEmpty)
    }

    @Test func sshLineDoesNotGrowWithThePrompt() async throws {
        var long = request
        long.folder = #"C:\Users\dev\code\side-project"#
        long.prompt = String(repeating: "ação ", count: 800)
        let (bg, runner) = sessions(.windows) { _ in Sample.started }
        _ = await bg.start(request.with(folder: long.folder))
        _ = await bg.start(long)
        #expect(runner.recorded[0].arguments == runner.recorded[2].arguments)
        #expect(try #require(runner.recorded[2].arguments.last).count < 8191)
        #expect(windowsArgv(try windowsJob(runner.recorded[2]).cmdline).last == long.prompt)
    }

    @Test func timeoutButTheSessionOpened() async {
        let (bg, runner) = sessions(.mac) { call in
            call.arguments.contains("agents") ? Sample.list(Sample.macWorking) : CommandResult(exitCode: 15, timedOut: true)
        }
        #expect(await bg.start(request) == .success(StartedSession(shortID: "5af853de", name: "side-project-b1")))
        #expect(runner.recorded.count == 3)
    }

    @Test func timeoutAndNoSession() async {
        let (bg, _) = sessions(.mac) { call in
            call.arguments.contains("agents") ? Sample.list(Sample.macStopped) : CommandResult(exitCode: 15, timedOut: true)
        }
        #expect(
            await bg.start(request)
                == .failure(.failed("Abrir o agente passou do tempo e o agente não apareceu na lista. Confira a lista antes de tentar de novo.")))
    }

    @Test func tooLongForWindows() async {
        var big = request
        big.folder = #"C:\w"#
        big.options = Array(repeating: String(repeating: "\"", count: 3000), count: 6)
        let (bg, runner) = sessions(.windows) { _ in Sample.started }
        #expect(await bg.start(big) == .failure(.invalid("O comando ficou grande demais pro Windows; encurte o prompt ou as opções.")))
        #expect(runner.recorded.isEmpty)
    }
}

extension SessionStart {
    func with(folder: String) -> SessionStart {
        var copy = self
        copy.folder = folder
        return copy
    }
}

@Suite struct SeenAfterOpeningTests {
    static func entry(_ state: String) -> String {
        #"{"id":"7c5dcf5d","cwd":"/Users/dev/code/side-project","kind":"background","startedAt":1797268338669,"sessionId":"7c5dcf5d-38d0-483b-94c0-0f58eb87dc79","name":"side-project-b1",\#(state)}"#
    }

    static func seen(within: Duration = .zero, startTimeout: Duration = .seconds(90), _ lists: [CommandResult]) async -> (StartedSession.Seen?, looks: Int) {
        let looks = Mutex(0)
        var config = BackgroundSessionsConfig.lookingOnce
        config.macClaudePath = "/opt/claude"
        (config.seenWithin, config.startTimeout) = (within, startTimeout)
        let runner = CallRunner { call in
            guard call.arguments.contains("agents") else { return Sample.started }
            return looks.withLock { look in
                defer { look += 1 }
                return lists[min(look, lists.count - 1)]
            }
        }
        let start = SessionStart(name: "side-project-b1", folder: "/Users/dev/code/side-project")
        let started = await BackgroundSessions(device: .mac, config: config, runner: runner).start(start)
        return (try? started.get().seen, looks.withLock { $0 })
    }

    @Test(arguments: [
        (#""pid":7,"status":"busy","state":"working""#, StartedSession.Seen.running), (#""state":"done""#, .running),
        (#""state":"stopped""#, .running), (#""state":"failed""#, .failed), (#""state":"blocked""#, .notYet), (#""state":"working""#, .notYet),
    ]) func theListSaysWhetherItIsRunning(state: String, expected: StartedSession.Seen) async {
        let found = await Self.seen([Sample.list(Self.entry(state))])
        #expect(found == (expected, 1))
    }

    @Test func aListThatIsEmptyOrUnreadIsNotAnAgentThatDidNotStart() async {
        #expect(await Self.seen([Sample.list()]).0 == .unseen)
        #expect(await Self.seen([CommandResult(exitCode: 1, stderr: "sem daemon")]).0 == .unseen)
    }

    @Test func aProcessThatComesLateCounts() async {
        let lists = [
            CommandResult(exitCode: 1, stderr: "sem daemon"), Sample.list(Self.entry(#""state":"working""#)),
            Sample.list(Self.entry(#""pid":7,"status":"busy","state":"working""#)),
        ]
        let found = await Self.seen(within: .seconds(60), lists)
        #expect(found == (.running, 3))
    }

    @Test func aSlowOpeningLeavesNoTimeToKeepLooking() async {
        let found = await Self.seen(within: .seconds(60), startTimeout: .zero, [Sample.list(Self.entry(#""state":"working""#))])
        #expect(found == (.notYet, 1))
    }

    @Test func onlyTheOneSeenRunningIsSaidToHaveOpened() {
        var session = StartedSession(shortID: "7c5dcf5d", name: "b1")
        #expect(session.notOpened(name: "b1", there: "Mac") == nil)
        for (seen, says) in [(StartedSession.Seen.notYet, "ainda não começou"), (.failed, "marcou como falha"), (.unseen, "não conseguiu confirmar")] {
            session.seen = seen
            #expect(session.notOpened(name: "b1", there: "Mac")?.contains(says) == true)
        }
    }
}

@Suite struct WakingTests {
    static let sid = "4c86d518-b982-4015-a022-6f47f914e501"
    static let copy =
        #"{"pid":47750,"id":"c9f0f45b","cwd":"/x","kind":"background","startedAt":1797552190000,"sessionId":"c9f0f45b-93e9-45c4-bfa1-8236addbc589","name":"b1","status":"idle","state":"done"}"#

    static func asleep(_ state: String) -> String {
        Sample.macStopped.replacing("5af853de-38d0-483b-94c0-0f58eb87dc79", with: sid).replacing("5af853de", with: "4c86d518")
            .replacing(#""state":"done""#, with: #""state":"\#(state)""#)
    }

    static func asleep(_ state: String, on device: SessionDevice) -> String {
        device == .mac ? asleep(state) : asleep(state).replacing("/private/tmp/work", with: #"C:\\Users\\dev\\code"#)
    }

    static func wake(
        _ state: String, onScreen: String? = nil, before: CommandResult? = nil, after: String..., says: String = "backgrounded · 4c86d518"
    ) async throws -> (BackgroundSessions.Woken, sent: [[String]]) {
        let resumed = Mutex(false)
        let (bg, runner) = sessions(.mac) { call in
            if call.arguments.contains("agents") {
                guard resumed.withLock({ $0 }) else { return before ?? Sample.list(asleep(state)) }
                return CommandResult(exitCode: 0, stdout: "[" + after.joined(separator: ",") + "]")
            }
            if call.arguments.contains("--resume") { resumed.withLock { $0 = true } }
            return CommandResult(exitCode: 0, stdout: says + "\n")
        }
        let session = try #require(BackgroundSessions.parseList("[\(asleep(onScreen ?? state))]")?.first)
        let woken = await bg.wake(session)
        return (woken, runner.recorded.map { Array($0.arguments.dropFirst(6)) }.filter { $0.first != "agents" })
    }

    @Test(arguments: [
        ("backgrounded · 2821b18a · espera (idle — send a prompt to start)", "2821b18a", "espera"),
        ("backgrounded · a216dfbd (idle — send a prompt to start)", "a216dfbd", nil),
        ("backgrounded · 2821b18a · b1 (rascunho)", "2821b18a", "b1 (rascunho)"),
    ]) func whatClaudeExplainsIsNotTheName(line: String, id: String, name: String?) {
        let started = BackgroundSessions.parseStarted(line + "\n")
        #expect(started?.shortID == id && started?.name == name)
    }

    @Test func whoWaitedForThePersonIsWokenWithoutAWord() async throws {
        let asking = try await Self.wake("blocked", after: Sample.winIdle)
        #expect(asking.0 == .backUnasked)
        #expect(asking.sent == [["--resume", Self.sid, "--bg"]])
        let done = try await Self.wake("done", after: Sample.winIdle)
        #expect(done.0 == .back && done.sent.first?.count == 4)
    }

    @Test func theListJustReadDecidesAndNotTheScreen() async throws {
        let asking = try await Self.wake("blocked", onScreen: "done", after: Sample.winIdle)
        #expect(asking.sent == [["--resume", Self.sid, "--bg"]])
        let unread = try await Self.wake("blocked", before: CommandResult(exitCode: 1, stderr: "sem daemon"), after: Sample.winIdle)
        #expect(unread.sent.isEmpty && unread.0 != .back)
        let gone = try await Self.wake("blocked", before: Sample.list(), after: Sample.winIdle)
        #expect(gone.0 == .notBack(.notFound(Self.sid)) && gone.sent.isEmpty)
    }

    @Test(arguments: [
        ("done", "ele não ficou de pé depois de retomar"), ("blocked", "ele não ficou de pé depois de retomar"),
        ("failed", "o Claude Code marcou o agente como falha"),
    ]) func comingBackNeedsAProcess(state: String, why: String) async throws {
        #expect(try await Self.wake("blocked", after: Self.asleep(state)).0 == .notBack(.failed("O agente não voltou: \(why).")))
    }

    enum Kept: Codable {
        case text(String)
        case number(Int)

        init(from decoder: any Decoder) throws {
            let value = try decoder.singleValueContainer()
            if let number = try? value.decode(Int.self) { self = .number(number) } else { self = .text(try value.decode(String.self)) }
        }

        func encode(to encoder: any Encoder) throws {
            var value = encoder.singleValueContainer()
            switch self {
            case .text(let text): try value.encode(text)
            case .number(let number): try value.encode(number)
            }
        }
    }

    struct Case: Decodable {
        var name: String
        var left: LeftAt
        var job: [String: Kept]
    }

    static func job(_ state: String, _ tempo: String, at time: String) -> Data {
        Data(#"{"state":"\#(state)","tempo":"\#(tempo)","updatedAt":"\#(time)"}"#.utf8)
    }

    static let fell = job("working", "active", at: "2027-01-02T05:40:40.636Z")
    static let coming = job("starting", "idle", at: "2027-01-02T05:41:18.441Z")
    static let fellAgain = job("crashed", "idle", at: "2027-01-02T05:41:20.002Z")

    static func argv(_ call: CallRunner.Call, _ device: SessionDevice) -> [String] {
        if device == .mac { return Array(call.arguments.dropFirst(6)) }
        guard call.arguments.last == BackgroundSessions.windowsCommand, let job = try? windowsJob(call) else { return [] }
        return windowsArgv(job.cmdline)
    }

    static func wakeFallen(
        _ device: SessionDevice, kept: Data?, after: [String], rewritten: Data? = coming, marked: Data? = nil, before: String = "failed",
        within: Duration = .seconds(60)
    ) async throws -> (woken: BackgroundSessions.Woken, sent: [String], looks: Int) {
        let jobs = FileManager.default.temporaryDirectory.appending(path: "kb-fallen-\(UUID().uuidString)")
        let state = jobs.appending(path: "4c86d518/state.json")
        try FileManager.default.createDirectory(at: state.deletingLastPathComponent(), withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: jobs) }
        try kept?.write(to: state)
        let fell = asleep(before, on: device)
        let looks = Mutex(-1)
        let runner = CallRunner { call in
            let argv = argv(call, device)
            if argv.first == "agents" {
                let look = looks.withLock { look in
                    defer { if look >= 0 { look += 1 } }
                    return look
                }
                return Sample.list(look < 0 ? fell : after[min(look, after.count - 1)])
            }
            if argv.first == "--resume" {
                looks.withLock { $0 = 0 }
                try? rewritten?.write(to: state)
                return CommandResult(exitCode: 0, stdout: "backgrounded · 4c86d518\n")
            }
            let saved = (try? Data(contentsOf: state))?.base64EncodedString() ?? "none"
            return CommandResult(exitCode: 0, stdout: "\(KeptOptions.prefix)4c86d518 \(saved)\n")
        }
        var config = BackgroundSessionsConfig.lookingOnce
        config.macJobs = jobs
        config.backWithin = within
        let session = try #require(BackgroundSessions.parseList("[\(fell)]")?.first)
        #expect(session.canResume)
        let sessions = BackgroundSessions(device: device, config: config, runner: runner)
        if let marked {
            _ = await sessions.list()
            try marked.write(to: state)
        }
        let woken = await BackgroundSessions(device: device, config: config, runner: runner).wake(session)
        let sent = runner.recorded.compactMap { call -> [String]? in
            let argv = argv(call, device)
            return argv.first == "--resume" ? argv : nil
        }
        #expect(sent.count == 1)
        return (woken, sent.first ?? [], looks.withLock { $0 })
    }

    @Test(arguments: [SessionDevice.mac, .windows])
    func whoeverFellComesBackWithoutAWordUnlessItSurelyWasNotAsking(device: SessionDevice) async throws {
        let place = URL(filePath: #filePath).deletingLastPathComponent().appending(path: "../shared/fallen-agents.json")
        let file = try Data(contentsOf: place)
        let cases = try JSONDecoder().decode([Case].self, from: file)
        #expect(!cases.isEmpty)
        var all: [(String, LeftAt, Data?)] = [("no file", .unsure, nil), ("broken", .unsure, Data(#"{"tempo":"#.utf8))]
        for one in cases { all.append((one.name, one.left, try JSONEncoder().encode(one.job))) }
        for (name, left, job) in all {
            let found = try await Self.wakeFallen(device, kept: job, after: [Sample.winIdle])
            let expected: BackgroundSessions.Woken =
                switch left {
                case .asking: .backUnasked
                case .unsure: .backUnsure
                case .going, .new: .back
                }
            #expect(found.woken == expected, "\(name)")
            #expect(found.sent.count == (left == .going ? 4 : 3), "\(name)")
        }
    }

    static func moment(_ state: String, _ tempo: String, _ detail: String, needs: String = "", at time: String = "07:33:57") -> Data {
        Data(#"{"state":"\#(state)","tempo":"\#(tempo)","needs":"\#(needs)","detail":"\#(detail)","updatedAt":"2027-01-02T\#(time).696Z"}"#.utf8)
    }

    static func asksAfter(_ device: SessionDevice, _ within: Duration, lists: [String], seenBefore: Bool = false) async throws -> Int {
        let looks = Mutex(0)
        let runner = CallRunner { call in
            let argv = argv(call, device)
            guard argv.first == "agents" else {
                return CommandResult(exitCode: 0, stdout: argv.first == "--resume" ? "backgrounded · 4c86d518\n" : "")
            }
            return Sample.list(
                lists[
                    looks.withLock { look in
                        defer { look += 1 }; return min(look, lists.count - 1)
                    }])
        }
        var config = BackgroundSessionsConfig.lookingOnce
        config.settlesWithin = within
        let sessions = BackgroundSessions(device: device, config: config, runner: runner)
        if seenBefore {
            _ = await sessions.list()
            try await Task.sleep(for: within)
        }
        _ = await sessions.wake(try #require(BackgroundSessions.parseList("[\(lists[0])]")?.first))
        let listsAndResumes = runner.recorded.compactMap { argv($0, device).first }.filter { ["agents", "--resume"].contains($0) }
        return try #require(listsAndResumes.firstIndex(of: "--resume"))
    }

    @Test(arguments: [SessionDevice.mac, .windows])
    func resumingRightAfterTheFallWaitsForTheListToSayIt(device: SessionDevice) async throws {
        let (killed, failed) = (Self.asleep("blocked", on: device), Self.asleep("failed", on: device))
        let falls = [killed, killed, killed, failed]
        #expect(try await Self.asksAfter(device, .seconds(60), lists: falls) == 4)
        #expect(try await Self.asksAfter(device, .zero, lists: falls) == 1)
        #expect(try await Self.asksAfter(device, .seconds(60), lists: [Self.asleep("stopped", on: device)]) == 1)
        #expect(try await Self.asksAfter(device, .milliseconds(200), lists: [killed]) > 1)
        #expect(try await Self.asksAfter(device, .milliseconds(200), lists: [killed], seenBefore: true) == 2)
    }

    @Test(
        arguments: [
            ("stopped", .asking, .asking), ("done", .asking, .asking), (nil, .asking, .asking), (nil, .new, .new), (nil, nil, .unsure),
            ("stopped", nil, .unsure), (nil, .going, .going), ("blocked", .going, .asking),
        ] as [(String?, LeftAt?, LeftAt)])
    func whatWasKeptWhenParkingDecidesOnceTheListNoLongerKnows(listed: String?, kept: LeftAt?, left: LeftAt) async throws {
        let hasWoken = Mutex(false)
        let (sessions, runner) = sessions(.mac) { call in
            if Self.argv(call, .mac).first == "agents" {
                return hasWoken.withLock { $0 } ? Sample.list(Sample.winIdle) : listed.map { Sample.list(Self.asleep($0)) } ?? Sample.list()
            }
            hasWoken.withLock { $0 = true }
            return CommandResult(exitCode: 0, stdout: "backgrounded · 4c86d518\n")
        }
        let back = await sessions.back(SessionResume(sessionID: Self.sid, folder: "/private/tmp", message: "volta"), left: kept)
        #expect(try back.get().left == left)
        let sent = runner.recorded.map { Self.argv($0, .mac) }.filter { $0.first == "--resume" }
        #expect(sent.map { $0.contains("volta") } == [left == .going])
    }

    @Test func parkingKeepsWhetherTheAgentWasAsking() throws {
        let sessions = sessions(.mac) { _ in Sample.list() }.0
        let idle = LastMoment(state: "working", tempo: "idle")
        let asked = LastMoment(state: "working", tempo: "blocked", needs: "answer: Qual?")
        let fresh = LastMoment(state: "working", tempo: "blocked", needs: BackgroundSessions.firstNeed)
        let waiting = Sample.winIdle.replacing(#""status":"idle""#, with: #""status":"waiting","waitingFor":"permission prompt""#)
        #expect(waiting != Sample.winIdle)
        let cases: [(String, LastMoment?, LeftAt)] = [
            (Sample.winIdle, idle, .going), (Sample.winIdle, asked, .asking), (Sample.winIdle, fresh, .new), (Sample.winIdle, nil, .going),
            (waiting, idle, .asking), (waiting, nil, .asking), (Self.asleep("blocked"), nil, .asking), (Self.asleep("failed"), nil, .unsure),
        ]
        for (listed, last, left) in cases {
            let session = try #require(BackgroundSessions.parseList("[\(listed)]")?.first)
            #expect(sessions.leftWhenParked(session, last) == left, "\(listed)")
        }
    }

    static let asked = moment("working", "blocked", "Qual?", needs: "answer: Qual?")
    static let worked = moment("working", "active", "Lendo")

    @Test(arguments: [SessionDevice.mac, .windows])
    func whatTheServiceErasesWhenAnotherComesBackWasReadBefore(device: SessionDevice) async throws {
        let cases: [(kept: Data?, then: Data, woken: BackgroundSessions.Woken)] = [
            (Self.asked, Self.moment("failed", "idle", "Qual?"), .backUnasked),
            (Self.worked, Self.moment("failed", "idle", "Lendo"), .back),
            (Self.worked, Self.moment("failed", "idle", "Outra coisa"), .backUnsure),
            (Self.worked, Self.asked, .backUnasked),
            (nil, Self.moment("failed", "idle", "Lendo"), .backUnsure),
        ]
        for one in cases {
            let found = try await Self.wakeFallen(device, kept: one.kept, after: [Sample.winIdle], marked: one.then)
            #expect(found.woken == one.woken, "\(String(decoding: one.then, as: UTF8.self))")
        }
    }

    @Test(arguments: [fell, nil] as [Data?], [coming, nil] as [Data?])
    func theFallFromBeforeIsNotTakenForANewOne(kept: Data?, rewritten: Data?) async throws {
        let old = Self.asleep("failed")
        let found = try await Self.wakeFallen(.mac, kept: kept, after: [old, old, Sample.winIdle], rewritten: rewritten)
        #expect(found.woken == (kept == nil ? .backUnsure : .back) && found.looks == 3)
    }

    @Test(arguments: ["failed", "done"])
    func whoeverHasAProcessCameBackEvenIfTheServiceMarkedItAsFallen(before: String) async throws {
        let old = Self.asleep("failed")
        let alive = Sample.winIdle.replacing(#""state":"done""#, with: #""state":"failed""#)
        let marked = Self.moment("failed", "idle", "Lendo", at: "07:34:05")
        let found = try await Self.wakeFallen(.mac, kept: Self.worked, after: [old, old, alive], rewritten: marked, before: before)
        #expect(found.woken == .back && found.looks == 3)
    }

    @Test func whoeverFallsAgainDidNotComeBackAndNobodyKeepsTrying() async throws {
        let old = Self.asleep("failed")
        let notBack = BackgroundSessions.Woken.notBack(.failed("O agente não voltou: o Claude Code marcou o agente como falha."))
        let atOnce = try await Self.wakeFallen(.mac, kept: Self.fell, after: [old, Sample.winIdle], rewritten: Self.fellAgain)
        #expect(atOnce.woken == notBack && atOnce.looks == 1)
        let never = try await Self.wakeFallen(.mac, kept: Self.fell, after: [old], within: .milliseconds(300))
        #expect(never.woken == notBack && never.looks > 1)
    }

    @Test func aCopyIsStoppedOnlyWhenTheAgentIsRunning() async throws {
        let said = "backgrounded · c9f0f45b"
        let both = try await Self.wake("blocked", after: Sample.winIdle, Self.copy, says: said)
        #expect(both.sent.last == ["stop", "c9f0f45b"])
        let alone = try await Self.wake("blocked", after: Self.asleep("blocked"), Self.copy, says: said)
        #expect(alone.0 == .copied("c9f0f45b") && alone.sent.count == 1)
        let fallen = try await Self.wake("blocked", after: Self.asleep("blocked"), Self.copy.replacing(#""pid":47750,"#, with: ""), says: said)
        #expect(fallen.0 == .notBack(.failed("O agente não voltou: ele não ficou de pé depois de retomar.")))
    }

    @Test func anAgentThatRunsMeanwhileIsLeftAlone() async throws {
        let (bg, runner) = sessions(.mac) { _ in Sample.list(Sample.winIdle) }
        let session = try #require(BackgroundSessions.parseList("[\(Self.asleep("blocked"))]")?.first)
        #expect(await bg.wake(session) == .back)
        #expect(runner.recorded.count == 1)
    }
}

@Suite struct BackgroundResumeTests {
    let sid = "4c86d518-b982-4015-a022-6f47f914e501"

    @Test func neverResumesALiveSession() async {
        let (bg, runner) = sessions(.windows) { _ in Sample.list(Sample.winIdle) }
        #expect(await bg.resume(SessionResume(sessionID: sid, message: "Volte ao trabalho.")) == .failure(.stillRunning(sid)))
        #expect(runner.recorded.count == 1)
    }

    @Test func aKnownAsleepSessionResumesInItsFolderWithNoFlagsAndKeepsItsId() async throws {
        let woke = "note: woke session 4c86d518 with its saved options (--name, --model).\nbackgrounded · 4c86d518 · side-project-rev\n"
        let (bg, runner) = sessions(.windows) { call in
            (try? windowsJob(call).cmdline) == "agents --json --all" ? Sample.list(Sample.winAsleep) : CommandResult(exitCode: 0, stdout: woke)
        }
        let request = SessionResume(sessionID: sid, message: "Volte ao trabalho.", options: ["--model", "claude-opus-5-5"], name: "side-project-rev")
        let resumed = await bg.resume(request)
        var expected = StartedSession(
            shortID: "4c86d518", name: "side-project-rev", note: "woke session 4c86d518 with its saved options (--name, --model).", sessionID: sid)
        expected.fallen = Fallen()
        #expect(resumed == .success(expected))
        #expect((try? resumed.get())?.isCopy == false)
        #expect(runner.recorded.count == 2)
        let job = try windowsJob(runner.recorded[1])
        #expect(job.dir == #"C:\Users\dev\code\side-project"#)
        #expect(windowsArgv(job.cmdline) == ["--resume", sid, "--bg", "Volte ao trabalho."])
    }

    @Test func aCopyIsToldByItsIdAndBringsItsOwnFullId() async {
        let copyEntry =
            #"{"pid":47750,"id":"c9f0f45b","cwd":"/Users/dev/code/side-project","kind":"background","startedAt":1797552190000,"sessionId":"c9f0f45b-93e9-45c4-bfa1-8236addbc589","name":"side-project-b1","status":"idle","state":"done"}"#
        let copied = """
            note: session 5af853de is already running in the background, so this started a copy as c9f0f45b. `claude attach 5af853de` opens the original.
            backgrounded · c9f0f45b
            """
        let (bg, runner) = sessions(.mac) { call in
            call.arguments.contains("agents") ? Sample.list(Sample.macStopped, copyEntry) : CommandResult(exitCode: 0, stdout: copied)
        }
        let original = "5af853de-38d0-483b-94c0-0f58eb87dc79"
        let resumed = await bg.resume(SessionResume(sessionID: original, message: "Volte."))
        let started = try? resumed.get()
        #expect(started?.isCopy == true)
        #expect(started?.copyOf == original)
        #expect(started?.shortID == "c9f0f45b")
        #expect(started?.sessionID == "c9f0f45b-93e9-45c4-bfa1-8236addbc589")
        #expect(runner.recorded.count == 3)
    }

    private var arrived: StartedSession {
        var session = StartedSession(shortID: "4c86d518", sessionID: sid)
        session.tookOptions = true
        return session
    }

    @Test func arrivingSessionUsesTheGivenFolder() async {
        let (bg, runner) = sessions(.mac) { call in
            call.arguments.contains("agents") ? Sample.list() : CommandResult(exitCode: 0, stdout: "backgrounded · 4c86d518\n")
        }
        let resumed = await bg.resume(SessionResume(sessionID: sid, folder: "/Users/dev/code/side-project", message: "Chegou no Mac."))
        #expect(resumed == .success(arrived))
        #expect(runner.recorded[1].arguments[4] == "/Users/dev/code/side-project")
        #expect(Array(runner.recorded[1].arguments.suffix(4)) == ["--resume", sid, "--bg", "Chegou no Mac."])
    }

    @Test func anUnknownSessionArrivesWithItsNameAndPreset() async {
        let (bg, runner) = sessions(.mac) { call in
            call.arguments.contains("agents") ? Sample.list() : CommandResult(exitCode: 0, stdout: "backgrounded · 4c86d518\n")
        }
        let request = SessionResume(
            sessionID: sid, folder: "/Users/dev/code/side-project", message: "Chegou.", options: ["--model", "claude-opus-5-5"], name: "side-project-b1")
        #expect(await bg.resume(request) == .success(arrived))
        #expect(
            Array(runner.recorded[1].arguments.suffix(8)) == ["--resume", sid, "--bg", "--name", "side-project-b1", "--model", "claude-opus-5-5", "Chegou."])

        let before = runner.recorded.count
        var bad = request
        bad.name = "-x; rm"
        guard case .failure(.invalid) = await bg.resume(bad) else {
            Issue.record("um nome fora da forma não vira opção")
            return
        }
        #expect(runner.recorded.count == before)
    }

    @Test func unknownSessionWithoutFolder() async {
        let (bg, runner) = sessions(.mac) { _ in Sample.list() }
        #expect(await bg.resume(SessionResume(sessionID: sid, message: "oi")) == .failure(.notFound(sid)))
        #expect(runner.recorded.count == 1)
    }

    @Test func listFailureStopsTheResume() async {
        let (bg, runner) = sessions(.windows) { _ in CommandResult(exitCode: 255) }
        #expect(await bg.resume(SessionResume(sessionID: sid, message: "oi")) == .failure(.failed(SessionError.unreachable.description)))
        #expect(runner.recorded.count == 1)
    }

    @Test(arguments: ["", "-h", "a b", "x;rm", String(repeating: "a", count: 65)])
    func badSessionIDsNeverRun(id: String) async {
        let (bg, runner) = sessions(.mac) { _ in Sample.list() }
        #expect(await bg.resume(SessionResume(sessionID: id, message: "oi")) == .failure(.invalid("Agente inválido: \(id)")))
        #expect(runner.recorded.isEmpty)
    }
}

@Suite struct BackgroundStopTests {
    @Test func stopOne() async throws {
        let (bg, runner) = sessions(.windows) { _ in CommandResult(exitCode: 0) }
        #expect(await bg.stop("4c86d518") == nil)
        #expect(try windowsArgv(windowsJob(runner.recorded[0]).cmdline) == ["stop", "4c86d518"])
    }

    @Test func stopAll() async {
        let (bg, runner) = sessions(.mac) { _ in CommandResult(exitCode: 0) }
        #expect(await bg.stopAll() == nil)
        #expect(Array(runner.recorded[0].arguments.suffix(3)) == ["daemon", "stop", "--any"])
    }

    @Test func stopErrors() async {
        let (bg, _) = sessions(.mac) { _ in CommandResult(exitCode: 1, stderr: "no session 4c86d518\n") }
        #expect(await bg.stop("4c86d518") == .failed("Parar o agente saiu com erro 1: no session 4c86d518"))
    }

    @Test(arguments: ["", "-h", "a b", "x;rm", "--any"])
    func badIDsNeverRun(id: String) async {
        let (bg, runner) = sessions(.mac) { _ in CommandResult(exitCode: 0) }
        #expect(await bg.stop(id) == .invalid("Agente inválido: \(id)"))
        #expect(runner.recorded.isEmpty)
    }
}

@Suite struct BackgroundMacShellTests {
    @Test func argumentsAndFolderReachClaudeUntouched() async throws {
        let dir = FileManager.default.temporaryDirectory.appending(path: "kb-bg-\(UUID().uuidString)")
        let project = dir.appending(path: "pasta com espaço")
        defer { try? FileManager.default.removeItem(at: dir) }
        try FileManager.default.createDirectory(at: project, withIntermediateDirectories: true)
        let fake = dir.appending(path: "claude")
        try
            "#!/bin/sh\ncase \"$*\" in *agents*) exit 1 ;; esac\npwd > \"$(dirname \"$0\")/cwd\"\nprintf '%s\\n' \"$@\" > \"$(dirname \"$0\")/args\"\ncat > \"$(dirname \"$0\")/stdin\"\necho 'backgrounded · 7c5dcf5d · x'\n"
            .write(to: fake, atomically: true, encoding: .utf8)
        try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: fake.path)

        var config = BackgroundSessionsConfig.lookingOnce
        config.macClaudePath = fake.path
        let bg = BackgroundSessions(device: .mac, config: config, runner: LimitedRunner())
        let prompt = "Entre: kiwi join 'x\"$(touch /tmp/no)`ls`; rm -rf ~"
        let started = await bg.start(SessionStart(name: "x", folder: project.path, prompt: prompt, options: ["--model", "a b"]))
        let opened = try started.get()
        #expect(opened.shortID == "7c5dcf5d" && opened.name == "x" && opened.seen == .unseen)

        let args = try String(contentsOf: dir.appending(path: "args"), encoding: .utf8)
        #expect(args == ["--bg", "--name", "x", "--model", "a b", prompt].joined(separator: "\n") + "\n")
        let cwd = try String(contentsOf: dir.appending(path: "cwd"), encoding: .utf8)
        #expect(cwd == project.path + "\n")
        #expect(try Data(contentsOf: dir.appending(path: "stdin")).isEmpty)

        let missing = await bg.start(SessionStart(name: "x", folder: dir.appending(path: "nao-existe").path, prompt: "oi"))
        #expect(missing == .failure(.folderMissing(dir.appending(path: "nao-existe").path)))
    }
}
