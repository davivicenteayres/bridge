import Foundation
import Synchronization
import Testing
@testable import BridgeCore

/// Answers by the `rex` subcommand (`ls`, `session`, `window`, `new`, `client`, `-C`) or by executable.
final class RexFake: CommandRunner {
    let answers: [String: CommandResult]
    private let calls = Mutex<[(String, [String])]>([])

    init(_ answers: [String: CommandResult]) { self.answers = answers }

    var recorded: [(executable: String, arguments: [String])] { calls.withLock { $0.map { ($0.0, $0.1) } } }
    func call(_ first: String) -> [String]? { recorded.first { $0.arguments.first == first }?.arguments }

    func run(
        _ executable: String, _ arguments: [String], stdin: Data?, timeout: Duration,
        onLine: (@Sendable (String) -> Void)?
    ) async -> CommandResult {
        calls.withLock { $0.append((executable, arguments)) }
        let key = executable.hasSuffix("osascript") ? "osascript" : (arguments.first ?? "")
        return answers[key] ?? CommandResult(exitCode: 1, stderr: "no answer for \(key)")
    }
}

private let folder = FileManager.default.temporaryDirectory.appending(path: "web-server").path

private func ok(_ json: String) -> CommandResult { CommandResult(exitCode: 0, stdout: json) }

private let lsWithProject = ok(#"{"sessions":[{"session_id":"session:other","label":"notes"},{"session_id":"session:ws","label":"web-server"}]}"#)
private let lsEmpty = ok(#"{"sessions":[]}"#)
private let inspectWS = ok(#"{"session_id":"session:ws","label":"web-server","windows":[{"window_id":"window:1","label":"b1"},{"window_id":"window:2","label":"rev1"}]}"#)
private let clients = ok(#"{"clients":[{"client_id":"client:app","info":{"kind":"app"}},{"client_id":"client:cli","info":{"kind":"cli"}}]}"#)

@Suite(.serialized) struct MacLauncherTests {
    init() throws { try FileManager.default.createDirectory(atPath: folder, withIntermediateDirectories: true) }

    let builder = Preset.builtIns[1]

    @Test func tabNamesFollowCcd() {
        let lead = Preset.builtIns[0]
        #expect(MacLauncher.suggestTab(for: lead, taken: []) == "lead")
        #expect(MacLauncher.suggestTab(for: lead, taken: ["lead"]) == "lead")
        #expect(MacLauncher.suggestTab(for: builder, taken: []) == "b1")
        #expect(MacLauncher.suggestTab(for: builder, taken: ["b1", "B2", "rev1"]) == "b3")
        #expect(MacLauncher.suggestTab(for: Preset.blank(), taken: ["agente1"]) == "agente2")
    }

    @Test func newTabInTheProjectsSession() async throws {
        let fake = RexFake([
            "ls": lsWithProject, "session": inspectWS,
            "window": ok(#"{"window_id":"window:9","block_ids":["block:new"]}"#),
            "client": clients, "-C": ok("{}"),
        ])
        let result = await MacLauncher(rexPath: "/rex", runner: fake).start(MacAgentLaunch(folder: folder, preset: builder))
        let launched = try result.get()
        #expect(launched == MacLaunched(place: .rex(session: "session:ws", window: "window:9", block: "block:new"), tab: "b2", shown: true))

        let window = try #require(fake.call("window"))
        #expect(Array(window.prefix(7)) == ["window", "new", "-s", "session:ws", "b2", "-c", folder])
        #expect(window.contains("--interactive"))
        // The preset's whole line goes to zsh as one argument, after `--`.
        let dash = try #require(window.firstIndex(of: "--"))
        #expect(Array(window[(dash + 1)...]) == ["/bin/zsh", "-c", builder.shellCommand()])
        #expect(fake.call("new") == nil)
        // Shown only through the app client, on the new tab.
        let select = try #require(fake.call("-C"))
        #expect(select == ["-C", "client:app", "do", "session.select", "session_id=session:ws", "window_id=window:9"])
    }

    @Test func newSessionWhenTheProjectHasNone() async throws {
        let fake = RexFake([
            "ls": lsEmpty,
            "new": ok(#"{"session_id":"session:fresh","initial_windows":[{"window_id":"window:1","block_ids":["block:1"]}]}"#),
            "client": ok(#"{"clients":[]}"#),
        ])
        let launched = try await MacLauncher(rexPath: "/rex", runner: fake).start(MacAgentLaunch(folder: folder, preset: Preset.builtIns[0])).get()
        #expect(launched == MacLaunched(place: .rex(session: "session:fresh", window: "window:1", block: "block:1"), tab: "lead", shown: false))
        let new = try #require(fake.call("new"))
        #expect(Array(new.prefix(6)) == ["new", "web-server", "-c", folder, "--window", "lead"])
        #expect(fake.call("session") == nil)
    }

    @Test func aSecondLeadIsRefused() async {
        let inspect = ok(#"{"windows":[{"window_id":"window:1","label":"lead"}]}"#)
        let fake = RexFake(["ls": lsWithProject, "session": inspect])
        let result = await MacLauncher(rexPath: "/rex", runner: fake).start(MacAgentLaunch(folder: folder, preset: Preset.builtIns[0]))
        #expect(result == .failure(LaunchFailure("Já existe uma aba lead na sessão web-server do Rex.")))
        #expect(fake.call("window") == nil)
    }

    @Test func refusesATabThatExists() async {
        let fake = RexFake(["ls": lsWithProject, "session": inspectWS])
        let result = await MacLauncher(rexPath: "/rex", runner: fake).start(MacAgentLaunch(folder: folder, tab: "REV1", preset: builder))
        #expect(result == .failure(LaunchFailure("Já existe uma aba REV1 na sessão web-server do Rex.")))
        #expect(fake.call("window") == nil)
    }

    @Test func checksBeforeRunningAnything() async {
        let fake = RexFake([:])
        let launcher = MacLauncher(rexPath: "/rex", runner: fake)
        let missing = await launcher.start(MacAgentLaunch(folder: "/nao/existe/x", preset: builder))
        #expect(missing == .failure(LaunchFailure("A pasta do projeto não existe: /nao/existe/x")))
        let relative = await launcher.start(MacAgentLaunch(folder: "code/x", preset: builder))
        #expect(relative == .failure(LaunchFailure("A pasta do projeto não existe: code/x")))
        let badTab = await launcher.start(MacAgentLaunch(folder: folder, tab: "-x", preset: builder))
        #expect(badTab == .failure(LaunchFailure("Nome de aba inválido: use letras, números, - e _ (até 30), sem - no começo.")))
        var nameless = builder
        nameless.name = " "
        let badPreset = await launcher.start(MacAgentLaunch(folder: folder, preset: nameless))
        #expect(badPreset == .failure(LaunchFailure("O preset precisa de um nome.")))
        #expect(fake.recorded.isEmpty)
    }

    @Test func rexErrorsComeBackInPortuguese() async {
        let fake = RexFake(["ls": lsEmpty, "new": CommandResult(exitCode: 1, stderr: "rex: server not running\n")])
        let result = await MacLauncher(rexPath: "/rex", runner: fake).start(MacAgentLaunch(folder: folder, preset: builder))
        #expect(result == .failure(LaunchFailure("O Rex não abriu a aba: rex: server not running")))
    }

    @Test func terminalWhenThereIsNoRex() async throws {
        let fake = RexFake(["osascript": ok("")])
        var preset = builder
        preset.extraInstructions = #"diga "oi" e use \n"#
        let launched = try await MacLauncher(rexPath: nil, runner: fake).start(MacAgentLaunch(folder: folder, preset: preset)).get()
        #expect(launched == MacLaunched(place: .terminal, tab: "b1", shown: true))
        let script = try #require(fake.recorded.first?.arguments.last)
        #expect(script.contains("tell application \"Terminal\""))
        // What AppleScript hands to the shell is exactly the cd + the preset's line.
        let line = "cd \(Preset.shellQuote(folder)) && \(preset.shellCommand())"
        #expect(script.contains("do script \"\(MacLauncher.appleScriptEscaped(line))\""))
    }

    // MARK: - Arriving from the other computer (the Ponte)

    @Test func anArrivingAgentOpensInItsProjectsSessionAndCanBeClosed() async throws {
        let fake = RexFake([
            "ls": lsWithProject, "session": inspectWS,
            "window": ok(#"{"window_id":"window:9","block_ids":["block:new"]}"#),
            "client": clients, "-C": ok("{}"), "block": ok(""),
        ])
        let launcher = MacLauncher(rexPath: "/rex", runner: fake)
        let arguments = builder.arguments(extra: ["--resume", "sess-1", "A Kiwi Bridge te trouxe do Windows pro Mac. It's here."])
        let handle = try await launcher.launch(folder: folder, tab: "exp1", program: "claude", arguments: arguments)

        #expect(handle == "rex:block:new")
        let window = try #require(fake.call("window"))
        #expect(Array(window.prefix(7)) == ["window", "new", "-s", "session:ws", "exp1", "-c", folder])
        let line = try #require(window.last)
        #expect(line.hasPrefix("claude "))
        #expect(line.contains(#"--mcp-config "$HOME/.claude/ccd-mcp.json""#))                       // the shell expands the home
        #expect(line.hasSuffix(#"--resume sess-1 'A Kiwi Bridge te trouxe do Windows pro Mac. It'\''s here.'"#))

        await launcher.stop(handle)
        #expect(fake.call("block") == ["block", "close", "block:new"])
    }

    /// The tab keeps its name from the other computer; when that name is taken here it gets a number.
    @Test func anArrivingAgentKeepsItsTabNameWhenFree() async throws {
        let fake = RexFake([
            "ls": lsWithProject, "session": inspectWS,
            "window": ok(#"{"window_id":"window:9","block_ids":["block:new"]}"#), "client": clients, "-C": ok("{}"),
        ])
        _ = try await MacLauncher(rexPath: "/rex", runner: fake).launch(folder: folder, tab: "b1", program: "claude", arguments: ["--resume", "s"])
        #expect(fake.call("window")?[4] == "b1-2")
        #expect(MacLauncher.freeTab("b1", taken: ["B1", "b1-2"]) == "b1-3")
        #expect(MacLauncher.freeTab("rev", taken: ["b1"]) == "rev")
    }

    /// A Terminal window can't be closed from here, so a crossing never opens one.
    @Test func withoutRexAnArrivalIsRefusedAndNothingRuns() async {
        let fake = RexFake([:])
        await #expect(throws: CrossingError.self) {
            _ = try await MacLauncher(rexPath: nil, runner: fake).launch(folder: folder, tab: "b1", program: "claude", arguments: [])
        }
        #expect(fake.recorded.isEmpty)
    }

    @Test func anArrivalWithoutAPaneToCloseFails() async {
        let fake = RexFake(["ls": lsWithProject, "session": inspectWS, "window": ok(#"{"window_id":"window:9"}"#), "client": clients, "-C": ok("{}")])
        do {
            _ = try await MacLauncher(rexPath: "/rex", runner: fake).launch(folder: folder, tab: "exp1", program: "claude", arguments: [])
            Issue.record("devia ter recusado")
        } catch {
            #expect(error.description.contains("não disse qual"))
        }
    }

    @Test func stoppingAnUnknownHandleRunsNothing() async {
        let fake = RexFake([:])
        await MacLauncher(rexPath: "/rex", runner: fake).stop("pid:42")
        #expect(fake.recorded.isEmpty)
    }

    @Test func appleScriptEscapingRoundTrips() throws {
        let tricky = #"a "b" \c 'd' $(e)"#
        let script = "return \"\(MacLauncher.appleScriptEscaped(tricky))\""
        let process = Process()
        process.executableURL = URL(fileURLWithPath: "/usr/bin/osascript")
        process.arguments = ["-e", script]
        let out = Pipe()
        process.standardOutput = out
        try process.run()
        process.waitUntilExit()
        let text = String(decoding: out.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
        #expect(text.trimmingCharacters(in: .newlines) == tricky)
    }

    @Test func parsesRexOutput() {
        #expect(MacLauncher.session(labelled: "web-server", in: lsWithProject.stdout) == "session:ws")
        #expect(MacLauncher.session(labelled: "nope", in: lsWithProject.stdout) == nil)
        #expect(MacLauncher.windowLabels(inspectWS.stdout) == ["b1", "rev1"])
        #expect(MacLauncher.windowLabels(#"{"session":{"windows":[{"label":"x"}]}}"#) == ["x"])
        #expect(MacLauncher.windowLabels("not json").isEmpty)
    }

    @Test func sessionIsTheFolderName() {
        #expect(MacAgentLaunch(folder: "/Users/dev/code/web-server", preset: builder).sessionLabel == "web-server")
        #expect(MacAgentLaunch(folder: "/Users/dev/code/web-server/", preset: builder).sessionLabel == "web-server")
    }
}

@Suite struct LaunchedAgentsStoreTests {
    @Test func remembersLivePanesAndRecentOnes() {
        let url = FileManager.default.temporaryDirectory.appending(path: "kb-launched-\(UUID().uuidString).json")
        defer { try? FileManager.default.removeItem(at: url) }
        let store = LaunchedAgentsStore(url: url)
        let t0 = Date(timeIntervalSince1970: 1_800_000_000)
        #expect(store.load().isEmpty)
        store.record(block: "block:a", presetID: "builder", alive: [], now: t0)
        // Seconds later, before `a` shows in the list: `a` stays.
        store.record(block: "block:b", presetID: "custom-1", alive: [], now: t0 + 3)
        #expect(store.load() == ["block:a": "builder", "block:b": "custom-1"])
        // Much later: `a` is gone from the list and old, so it goes; `b` is alive and stays.
        let later = t0 + LaunchedAgentsStore.grace + 60
        store.record(block: "block:c", presetID: "lead", alive: ["block:b"], now: later)
        #expect(store.load() == ["block:b": "custom-1", "block:c": "lead"])
    }
}
