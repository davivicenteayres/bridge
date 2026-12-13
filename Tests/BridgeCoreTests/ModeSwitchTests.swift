import Foundation
import Synchronization
import Testing
@testable import BridgeCore

/// Answers by host and command prefix; a rule with several answers hands them out in order and then
/// repeats the last. Streams stdout to `onLine` like the real runner.
final class ScriptedRunner: CommandRunner {
    struct Rule {
        var target: String
        var prefix: String
        var answers: [CommandResult]
    }

    private let rules: Mutex<[Rule]>
    private let log = Mutex<[String]>([])

    init(_ rules: [Rule]) { self.rules = Mutex(rules) }

    /// Every call as "target: command", in order.
    var calls: [String] { log.withLock { $0 } }

    func run(
        _ executable: String, _ arguments: [String], stdin: Data?, timeout: Duration,
        onLine: (@Sendable (String) -> Void)?
    ) async -> CommandResult {
        let (target, command) =
            executable.hasSuffix("ssh")
            ? (arguments[arguments.count - 2], arguments[arguments.count - 1])
            : (executable, arguments.joined(separator: " "))
        log.withLock { $0.append("\(target): \(command)") }
        let answer: CommandResult? = rules.withLock { rules in
            guard let i = rules.firstIndex(where: { $0.target == target && command.hasPrefix($0.prefix) }) else { return nil }
            let first = rules[i].answers[0]
            if rules[i].answers.count > 1 { rules[i].answers.removeFirst() }
            return first
        }
        let result = answer ?? CommandResult(exitCode: 255, stderr: "nothing scripted for \(target): \(command)")
        if let onLine {
            for line in result.stdout.split(separator: "\n", omittingEmptySubsequences: false).dropLast() { onLine(String(line)) }
        }
        return result
    }
}

private let ok = CommandResult(exitCode: 0)
private let refused = CommandResult(exitCode: 255, stderr: "Connection refused")
private let rexJSON = """
    {"clients":[{"client_id":"client:app1","info":{"kind":"app"}},
                {"client_id":"client:cli","principal":{"kind":"peer"}},
                {"client_id":"client:app2","info":{"kind":"app"}}]}
    """

private func bridge(_ runner: ScriptedRunner, _ tweak: (inout BridgeConfig) -> Void = { _ in }) -> WindowsBridge {
    var config = BridgeConfig()
    config.rexPath = "/fake/rex"
    config.linuxWaitTimeout = .milliseconds(1500)
    config.historyStore = nil
    tweak(&config)
    return WindowsBridge(config: config, runner: runner)
}

private func collect(_ stream: AsyncStream<ModeEvent>) async -> [ModeEvent] {
    var events: [ModeEvent] = []
    for await e in stream { events.append(e) }
    return events
}

/// The last state each step reached.
private func finalStates(_ events: [ModeEvent]) -> [ModeStep: StepState] {
    var states: [ModeStep: StepState] = [:]
    for case let .step(step, state) in events { states[step] = state }
    return states
}

private func rule(_ target: String, _ prefix: String, _ answers: CommandResult...) -> ScriptedRunner.Rule {
    .init(target: target, prefix: prefix, answers: answers)
}

@Suite struct CodeModeTests {
    @Test func happyPathRunsWhatWinUpRuns() async throws {
        let runner = ScriptedRunner([
            rule("windows", "exit", ok),
            rule("windows", "wsl -d Ubuntu-24.04 -- true", ok),
            rule("win", "true", refused, refused, ok),
            rule("/fake/rex", "client ls --json", CommandResult(exitCode: 0, stdout: rexJSON)),
            rule("/fake/rex", "-C", ok),
            rule("win", "~/.local/bin/pc-agents restore", CommandResult(exitCode: 0, stdout: "retomando kiwinotes b1\nretomando side-project rev\n")),
        ])
        let events = await collect(bridge(runner) { $0.linuxWaitTimeout = .seconds(10) }.switchMode(to: .code))

        #expect(events.first == .plan([.reachWindows, .startWSL, .waitLinux, .connectRex, .restoreAgents]))
        #expect(events.last == .finished(ok: true, message: "O Windows voltou ao trabalho: agentes retomados"))
        let states = finalStates(events)
        #expect(states[.reachWindows] == .done(nil))
        #expect(states[.connectRex] == .done("Rex: Windows conectado"))
        #expect(states[.restoreAgents] == .done(nil))
        guard case .done(let waited)? = states[.waitLinux] else { Issue.record("waitLinux not done"); return }
        #expect(waited?.hasPrefix("respondeu em") == true)
        #expect(events.contains(.output(.restoreAgents, "retomando kiwinotes b1")))
        #expect(events.contains(.output(.restoreAgents, "retomando side-project rev")))

        // Rex: only the app clients, not the CLI one.
        #expect(
            runner.calls.filter { $0.hasPrefix("/fake/rex: -C") } == [
                "/fake/rex: -C client:app1 do client.host.connect host=win",
                "/fake/rex: -C client:app2 do client.host.connect host=win",
            ])
        #expect(runner.calls.filter { $0 == "win: true" }.count == 3)
    }

    @Test func unreachableWindowsStopsAtTheFirstStep() async {
        let runner = ScriptedRunner([rule("windows", "exit", refused)])
        let events = await collect(bridge(runner).switchMode(to: .code))

        #expect(finalStates(events)[.reachWindows] == .failed("Não alcancei o Windows. Ele está ligado e na mesma rede de casa?"))
        #expect(events.last == .finished(ok: false, message: "Não alcancei o Windows"))
        #expect(runner.calls == ["windows: exit"])
    }

    @Test func linuxThatNeverAnswersFailsBeforeRestore() async {
        let runner = ScriptedRunner([
            rule("windows", "exit", ok),
            rule("windows", "wsl -d", ok),
            rule("win", "true", refused),
        ])
        let events = await collect(bridge(runner).switchMode(to: .code))

        #expect(finalStates(events)[.waitLinux] == .failed("O lado dos agentes ligou, mas não respondeu (ssh win, porta 2222)"))
        #expect(events.last == .finished(ok: false, message: "O lado dos agentes ligou, mas não respondeu (ssh win, porta 2222)"))
        #expect(!runner.calls.contains { $0.contains("pc-agents") })
        #expect(!runner.calls.contains { $0.contains("rex") })
    }

    @Test func rexFailingOnlyWarns() async {
        let runner = ScriptedRunner([
            rule("windows", "exit", ok),
            rule("windows", "wsl -d", ok),
            rule("win", "true", ok),
            rule("/fake/rex", "client ls", CommandResult(exitCode: 1, stderr: "no server")),
            rule("win", "~/.local/bin/pc-agents restore", ok),
        ])
        let events = await collect(bridge(runner).switchMode(to: .code))

        #expect(finalStates(events)[.connectRex] == .warning("Rex: não consegui conectar o Windows (o Remote Control do Rex está ligado?)"))
        #expect(events.last == .finished(ok: true, message: "O Windows voltou ao trabalho: agentes retomados"))
    }

    @Test func noRexOnThisMacOnlyWarns() async {
        let runner = ScriptedRunner([
            rule("windows", "exit", ok), rule("windows", "wsl -d", ok), rule("win", "true", ok),
            rule("win", "~/.local/bin/pc-agents restore", ok),
        ])
        let events = await collect(bridge(runner) { $0.rexPath = nil }.switchMode(to: .code))
        #expect(finalStates(events)[.connectRex] == .warning("Não achei o comando rex neste Mac"))
        #expect(events.last == .finished(ok: true, message: "O Windows voltou ao trabalho: agentes retomados"))
    }

    @Test func restoreFailureFailsTheSwitch() async {
        let runner = ScriptedRunner([
            rule("windows", "exit", ok), rule("windows", "wsl -d", ok), rule("win", "true", ok),
            rule("/fake/rex", "client ls", CommandResult(exitCode: 0, stdout: rexJSON)), rule("/fake/rex", "-C", ok),
            rule("win", "~/.local/bin/pc-agents restore", CommandResult(exitCode: 2, stderr: "sem snapshot\n")),
        ])
        let events = await collect(bridge(runner).switchMode(to: .code))
        #expect(finalStates(events)[.restoreAgents] == .failed("pc-agents restore saiu com erro 2: sem snapshot"))
        #expect(events.last == .finished(ok: false, message: "pc-agents restore saiu com erro 2: sem snapshot"))
    }
}

@Suite struct GameModeTests {
    private func runner(wslRunning: Bool, down: CommandResult = ok) -> ScriptedRunner {
        ScriptedRunner([
            rule("windows", "exit", ok),
            rule(
                "windows", "powershell",
                CommandResult(exitCode: 0, stdout: "wsl_running=\(wslRunning ? "Ubuntu-24.04" : "")\r\nfree_kb=20000000\r\ntotal_kb=33315772\r\n"),
                CommandResult(exitCode: 0, stdout: "wsl_running=\r\nfree_kb=30000000\r\ntotal_kb=33315772\r\n")),
            rule("win", "free -b", CommandResult(exitCode: 0, stdout: "Mem: 100 40 60\n")),
            rule("win", "~/.local/bin/pc-agents down", down),
            rule("windows", "wsl --shutdown", ok),
            rule("/fake/rex", "client ls", CommandResult(exitCode: 0, stdout: rexJSON)),
            rule("/fake/rex", "-C", ok),
        ])
    }

    @Test func happyPathRunsWhatWinDownRuns() async {
        let r = runner(wslRunning: true, down: CommandResult(exitCode: 0, stdout: "avisando 3 agentes\nesperando 20 s\nsalvo\n"))
        let events = await collect(bridge(r).switchMode(to: .game(now: false)))

        #expect(events.first == .plan([.reachWindows, .stopAgents, .shutdownWSL, .disconnectRex]))
        let states = finalStates(events)
        #expect(states[.stopAgents] == .done(nil))
        #expect(states[.disconnectRex] == .done("Rex: Windows desconectado"))
        guard case .done(let took)? = states[.shutdownWSL] else { Issue.record("shutdown not done"); return }
        #expect(took?.hasPrefix("memória livre em") == true)
        #expect(events.contains(.output(.stopAgents, "esperando 20 s")))
        #expect(events.last == .finished(ok: true, message: "O Windows está livre · 28,6 GB livres de 31,8 GB"))

        #expect(r.calls.contains("win: ~/.local/bin/pc-agents down"))
        // Agents first, then the shutdown, then Rex.
        let down = r.calls.firstIndex(of: "win: ~/.local/bin/pc-agents down")
        let shutdown = r.calls.firstIndex(of: "windows: wsl --shutdown")
        let disconnect = r.calls.firstIndex { $0.hasSuffix("client.host.disconnect host=win") }
        #expect(down != nil && shutdown != nil && disconnect != nil)
        if let down, let shutdown, let disconnect { #expect(down < shutdown && shutdown < disconnect) }
    }

    @Test func historyIsCopiedAfterAgentsAndBeforeShutdown() async throws {
        let dir = FileManager.default.temporaryDirectory.appending(path: "kb-history-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: dir) }
        let store = GameHistoryStore(url: dir.appending(path: "game-history.json"))
        let r = runner(wslRunning: true)
        _ = await collect(bridge(r) { $0.historyStore = store }.switchMode(to: .game(now: false)))

        let down = try #require(r.calls.firstIndex(of: "win: ~/.local/bin/pc-agents down"))
        let history = try #require(r.calls.firstIndex { $0.hasPrefix("win: printf %s ") })
        let shutdown = try #require(r.calls.firstIndex(of: "windows: wsl --shutdown"))
        #expect(down < history && history < shutdown)
    }

    @Test func noStoreNoHistoryRead() async {
        let r = runner(wslRunning: true)
        _ = await collect(bridge(r).switchMode(to: .game(now: false)))
        #expect(!r.calls.contains { $0.hasPrefix("win: printf %s ") })
    }

    @Test func nowSkipsTheWait() async {
        let r = runner(wslRunning: true)
        _ = await collect(bridge(r).switchMode(to: .game(now: true)))
        #expect(r.calls.contains("win: ~/.local/bin/pc-agents down --now"))
    }

    @Test func alreadyOffSkipsAgentsAndShutdown() async {
        let r = runner(wslRunning: false)
        let events = await collect(bridge(r).switchMode(to: .game(now: false)))

        let states = finalStates(events)
        #expect(states[.stopAgents] == .skipped("O Windows já estava livre"))
        #expect(states[.shutdownWSL] == .skipped("O Windows já estava livre"))
        #expect(states[.disconnectRex] == .done("Rex: Windows desconectado"))
        #expect(!r.calls.contains { $0.contains("pc-agents") || $0.contains("--shutdown") })
        guard case .finished(true, _)? = events.last else { Issue.record("should finish ok"); return }
    }

    @Test func agentsFailingStillShutsDownLikeWin() async {
        let r = runner(wslRunning: true, down: CommandResult(exitCode: 1, stderr: "tmux: no server\n"))
        let events = await collect(bridge(r).switchMode(to: .game(now: false)))

        #expect(finalStates(events)[.stopAgents] == .warning("pc-agents down saiu com erro 1: tmux: no server"))
        #expect(r.calls.contains("windows: wsl --shutdown"))
        guard case .finished(true, _)? = events.last else { Issue.record("should finish ok"); return }
    }

    @Test func unreachableWindows() async {
        let r = ScriptedRunner([rule("windows", "exit", refused)])
        let events = await collect(bridge(r).switchMode(to: .game(now: false)))
        #expect(events.last == .finished(ok: false, message: "Não alcancei o Windows"))
        #expect(r.calls == ["windows: exit"])
    }
}

@Suite struct ModeHelpersTests {
    @Test func rexAppClientsKeepsOnlyApps() {
        #expect(ModeRun.rexAppClients(rexJSON) == ["client:app1", "client:app2"])
        #expect(ModeRun.rexAppClients("not json") == [])
    }

    @Test func streamingDeliversLinesAsTheyCome() async {
        let lines = Mutex<[String]>([])
        let result = await ProcessRunner().run(
            "/bin/sh", ["-c", "printf 'um\\r\\ndois\\n'; sleep 0.1; echo erro >&2; printf 'tres'"],
            timeout: .seconds(5), onLine: { line in lines.withLock { $0.append(line) } })
        #expect(result.succeeded)
        #expect(result.stdout == "um\r\ndois\ntres")
        #expect(lines.withLock { $0 }.sorted() == ["dois", "erro", "tres", "um"])
        #expect(Array(lines.withLock { $0 }.filter { $0 != "erro" }) == ["um", "dois", "tres"])
    }

    @Test func droppingTheStreamCancelsTheSwitch() async {
        let runner = ScriptedRunner([rule("windows", "exit", ok), rule("windows", "wsl -d", ok), rule("win", "true", refused)])
        let b = bridge(runner) { $0.linuxWaitTimeout = .seconds(30) }
        let clock = ContinuousClock()
        let start = clock.now
        let task = Task { await collect(b.switchMode(to: .code)) }
        try? await Task.sleep(for: .milliseconds(300))
        task.cancel()
        _ = await task.value
        #expect(clock.now - start < .seconds(5))
    }
}
