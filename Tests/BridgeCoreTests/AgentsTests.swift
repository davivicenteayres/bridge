import Foundation
import Testing
@testable import BridgeCore

/// Real output of the agents command, from `scripts/check-agents-script.sh` (Ubuntu 24.04, fake rex).
let agentsOutput = """
    {"pid":295,"block":"block:aaa","session_id":"sess-a","cwd":"/home/dev/code/kiwinotes","args":"b1","source":"startup","elapsed_s":2,"rex_session_id":"session:S1","rex_session":"kiwinotes","rex_window_id":"window:W1","rex_window":"b1"}
    {"pid":297,"block":"block:bbb","session_id":"sess-b","cwd":"/home/dev/code/kiwinotes","args":"rev --model opus","source":"resume","elapsed_s":2,"rex_session_id":"session:S1","rex_session":"kiwinotes","rex_window_id":"window:W2","rex_window":"rev"}
    {"pid":301,"block":"block:ccc","session_id":"sess-c","cwd":"/home/dev/code/work/web-server","args":"b2","source":"startup","elapsed_s":2,"rex_session_id":"session:S2","rex_session":"web-server","rex_window_id":"window:W3","rex_window":"b2"}
    __end__

    """

@Suite struct AgentsTests {
    @Test func parsesWhatTheScriptPrints() async {
        let runner = ScriptedRunner([.init(target: "win", prefix: "printf %s ", answers: [CommandResult(exitCode: 0, stdout: agentsOutput)])])
        let list = await WindowsBridge(runner: runner).agents()

        #expect(list.problems.isEmpty)
        #expect(list.agents.map(\.pid) == [295, 297, 301])
        let rev = list.agents[1]
        #expect(
            rev
                == Agent(
                    pid: 297, block: "block:bbb", claudeSessionID: "sess-b", cwd: "/home/dev/code/kiwinotes",
                    args: "rev --model opus", source: "resume", runningSeconds: 2,
                    rexSessionID: "session:S1", rexSession: "kiwinotes", rexWindowID: "window:W2", rexWindow: "rev"))
    }

    @Test func groupsBySessionSortedByName() {
        let list = WindowsBridge.parseAgents(CommandResult(exitCode: 0, stdout: agentsOutput))
        let groups = list.groups
        #expect(groups.map(\.name) == ["kiwinotes", "web-server"])
        #expect(groups[0].rexSessionID == "session:S1")
        #expect(groups[0].agents.map(\.rexWindow) == ["b1", "rev"])
        #expect(groups[1].agents.map(\.args) == ["b2"])
    }

    @Test func agentWithoutRexLabelsGroupsByProject() {
        let out = """
            {"pid":1,"block":"block:x","session_id":"s","cwd":"/home/dev/code/side-project","args":"b1","source":"startup","elapsed_s":null,"rex_session_id":"","rex_session":"","rex_window_id":"","rex_window":""}
            __end__
            """
        let list = WindowsBridge.parseAgents(CommandResult(exitCode: 0, stdout: out))
        #expect(list.agents[0].rexSessionID == nil)
        #expect(list.agents[0].runningSeconds == nil)
        #expect(list.groups.map(\.name) == ["side-project"])
        #expect(list.groups[0].rexSessionID == nil)
    }

    @Test func projectAndDisplayCwd() {
        func agent(_ cwd: String) -> Agent { Agent(pid: 1, block: "b", claudeSessionID: "s", cwd: cwd, args: "") }
        #expect(agent("/home/dev/code/kiwinotes").project == "kiwinotes")
        #expect(agent("/home/dev/code/work/web-server").project == "work/web-server")
        #expect(agent("/home/dev/other/thing").project == "thing")
        #expect(agent("/home/dev/code/work/web-server").displayCwd == "~/code/work/web-server")
        #expect(agent("/tmp/x").displayCwd == "/tmp/x")
    }

    @Test func noAgentsIsEmptyWithoutProblems() {
        let list = WindowsBridge.parseAgents(CommandResult(exitCode: 0, stdout: "__end__\n"))
        #expect(list.agents.isEmpty)
        #expect(list.problems.isEmpty)
    }

    @Test func linuxDownMeansGameMode() {
        let list = WindowsBridge.parseAgents(CommandResult(exitCode: 255, stderr: "Operation timed out"))
        #expect(list.agents.isEmpty)
        #expect(list.problems == ["O lado dos agentes do Windows não respondeu (ssh win). O Windows está livre?"])
    }

    @Test func cutShortKeepsWhatCameAndSaysSo() {
        let firstLine = agentsOutput.split(separator: "\n")[0]
        let list = WindowsBridge.parseAgents(CommandResult(exitCode: 1, stdout: "\(firstLine)\n", stderr: "jq: error\n"))
        #expect(list.agents.map(\.pid) == [295])
        #expect(list.problems == ["A lista de agentes veio pela metade (erro 1): jq: error"])
    }

    @Test func commandCarriesTheScriptIntact() throws {
        let command = WindowsBridge.agentsCommand
        #expect(command.hasPrefix("printf %s "))
        #expect(command.hasSuffix(" | base64 -d | bash"))
        let b64 = command.dropFirst("printf %s ".count).dropLast(" | base64 -d | bash".count)
        #expect(!b64.contains("'") && !b64.contains("\"") && !b64.contains(" "))
        let script = try #require(Data(base64Encoded: String(b64)).map { String(decoding: $0, as: UTF8.self) })
        #expect(script == WindowsBridge.agentsScript)
    }

    @Test func openInRexSelectsSessionAndTabInEveryRexApp() async {
        let runner = ScriptedRunner([
            .init(
                target: "/fake/rex", prefix: "-S win client ls",
                answers: [
                    CommandResult(
                        exitCode: 0,
                        stdout: """
                            {"clients":[{"client_id":"client:app1","info":{"kind":"app"}},{"client_id":"client:cli"}]}
                            """)
                ]),
            .init(target: "/fake/rex", prefix: "-S win -C", answers: [CommandResult(exitCode: 0)]),
        ])
        var config = BridgeConfig()
        config.rexPath = "/fake/rex"
        let agent = WindowsBridge.parseAgents(CommandResult(exitCode: 0, stdout: agentsOutput)).agents[1]

        let opened = await WindowsBridge(config: config, runner: runner).openInRex(agent)
        #expect(opened)
        #expect(runner.calls.last == "/fake/rex: -S win -C client:app1 do session.select session_id=session:S1 window_id=window:W2")
    }

    @Test func openInRexNeedsASession() async {
        var config = BridgeConfig()
        config.rexPath = "/fake/rex"
        let runner = ScriptedRunner([])
        let agent = Agent(pid: 1, block: "b", claudeSessionID: "s", cwd: "/x", args: "")
        #expect(await WindowsBridge(config: config, runner: runner).openInRex(agent) == false)
        #expect(runner.calls.isEmpty)
    }
}

/// With KIWIBRIDGE_LIVE=1 and the Windows in code mode: the list must match `pc-agents list` (what `win ls` shows).
@Suite(.enabled(if: ProcessInfo.processInfo.environment["KIWIBRIDGE_LIVE"] == "1"))
struct LiveAgentsTests {
    @Test func matchesWinLs() async throws {
        let bridge = WindowsBridge()
        try #require(await bridge.status().mode == .code, "o Windows precisa estar no modo código")

        let list = await bridge.agents()
        #expect(list.problems.isEmpty, "\(list.problems)")

        let winLs = await ProcessRunner().run(
            "/usr/bin/ssh", ["-o", "BatchMode=yes", "win", "~/.local/bin/pc-agents list"], timeout: .seconds(20))
        let pids = winLs.stdout.split(whereSeparator: \.isNewline).compactMap { line in
            line.split(whereSeparator: \.isWhitespace).first.flatMap { Int($0) }
        }
        #expect(list.agents.map(\.pid).sorted() == pids.sorted())
        for agent in list.agents {
            #expect(agent.rexSession != nil, "sem sessão do Rex: \(agent.block)")
            #expect(agent.rexWindow != nil, "sem aba do Rex: \(agent.block)")
        }
    }

    /// Opens a throwaway Rex session on the `win` host, shows it in the Mac's Rex app, then kills it.
    @Test func openInRexShowsAWinSession() async throws {
        let bridge = WindowsBridge()
        try #require(await bridge.status().mode == .code, "o Windows precisa estar no modo código")
        let rex = try #require(bridge.config.rexPath)
        let made = await ProcessRunner().run(rex, ["-S", "win", "new", "kb-live-test", "--window", "aba", "--json"], timeout: .seconds(15))
        let json = try #require(try JSONSerialization.jsonObject(with: Data(made.stdout.utf8)) as? [String: Any])
        let session = try #require(json["session_id"] as? String)
        let window = ((json["initial_windows"] as? [[String: Any]])?.first?["window_id"] as? String)
        defer { _ = ProcessRunner.runAndForget(rex, ["-S", "win", "kill", session]) }

        let agent = Agent(
            pid: 0, block: "b", claudeSessionID: "s", cwd: "/", args: "",
            rexSessionID: session, rexSession: "kb-live-test", rexWindowID: window, rexWindow: "aba")
        #expect(await bridge.openInRex(agent))
    }
}

extension ProcessRunner {
    /// For cleanup in `defer`, which can't await.
    static func runAndForget(_ executable: String, _ arguments: [String]) -> Bool {
        let p = Process()
        p.executableURL = URL(fileURLWithPath: executable)
        p.arguments = arguments
        guard (try? p.run()) != nil else { return false }
        p.waitUntilExit()
        return p.terminationStatus == 0
    }
}
