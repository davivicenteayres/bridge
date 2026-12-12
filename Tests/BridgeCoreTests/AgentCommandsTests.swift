import Foundation
import Testing
@testable import BridgeCore

func builderLaunch(invite: String? = nil, project: String = "kiwinotes", tab: String = "b1") -> WindowsAgentLaunch {
    WindowsAgentLaunch(project: project, tab: tab, preset: Preset.builtIns[1], invite: invite)
}

@Suite struct AgentLaunchValidationTests {
    @Test(arguments: ["kiwinotes", "work/web-server", "side-project", "a.b_c"])
    func goodProjects(p: String) { #expect(WindowsAgentLaunch.isValidProject(p)) }

    @Test(arguments: ["", "../x", "a/../b", "/abs", "a//b", "a/", "x y", "a;b", "$(x)", "proj\u{00e9}"])
    func badProjects(p: String) { #expect(!WindowsAgentLaunch.isValidProject(p)) }

    @Test(arguments: ["b1", "rev", "bug_hunter-2"])
    func goodTabs(t: String) { #expect(WindowsAgentLaunch.isValidTab(t)) }

    @Test(arguments: ["", "a b", "a'b", String(repeating: "x", count: 31)])
    func badTabs(t: String) { #expect(!WindowsAgentLaunch.isValidTab(t)) }

    @Test func badPresetStopsBeforeSsh() async {
        var launch = builderLaunch()
        launch.preset.name = ""
        let fake = FakeRunner([:])
        let error = await WindowsBridge(runner: fake).startAgent(launch)
        #expect(error == "O preset precisa de um nome.")
        #expect(fake.recorded.isEmpty)
    }

    @Test func sessionIDs() {
        #expect(WindowsBridge.isValidSessionID("3f2a9c1e-0b4d-4f6a-9b8c-9d0e1f2a3b4c"))
        #expect(!WindowsBridge.isValidSessionID("a b"))
        #expect(!WindowsBridge.isValidSessionID("x;rm"))
        #expect(!WindowsBridge.isValidSessionID(""))
    }
}

@Suite struct StartAgentTests {
    @Test func goesToLinuxWithLongTimeout() async {
        let fake = FakeRunner(["win": CommandResult(exitCode: 0, stdout: "aberto\n")])
        #expect(await WindowsBridge(runner: fake).startAgent(builderLaunch()) == nil)
        #expect(fake.hostsCalled == ["win"])
        let line = fake.recorded[0].last!
        #expect(line.hasPrefix("printf %s "))
        #expect(line.hasSuffix(" | base64 -d | ~/.local/bin/pc-agents rodar kiwinotes b1"))
    }

    @Test func sshDownSaysCodeModeOff() async {
        let error = await WindowsBridge(runner: FakeRunner([:])).startAgent(builderLaunch())
        #expect(error == "O Linux do Windows não respondeu (o modo código está ligado?)")
    }

    @Test func pcAgentsErrorShowsItsFirstLine() async {
        let fake = FakeRunner(["win": CommandResult(exitCode: 2, stderr: "pc-agents: não existe ~/code/x\n")])
        let error = await WindowsBridge(runner: fake).startAgent(builderLaunch(project: "x"))
        #expect(error == "pc-agents rodar saiu com erro 2: pc-agents: não existe ~/code/x")
    }

    /// The remote line goes through a real shell and reaches a fake `pc-agents` with the project, the
    /// tab and a JSON whose `cmd` is the preset's line, byte for byte, whatever the invite holds.
    @Test(arguments: ["/bin/bash", "/bin/zsh"])
    func payloadSurvivesTheShell(shell: String) throws {
        let dir = FileManager.default.temporaryDirectory.appending(path: "kiwibridge-rodar-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: dir) }
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let fakePCA = dir.appending(path: "pc-agents")
        try "#!/bin/sh\nprintf '%s\\n' \"$1\" \"$2\" \"$3\" > \"$(dirname \"$0\")/args\"\ncat > \"$(dirname \"$0\")/stdin\"\n"
            .write(to: fakePCA, atomically: true, encoding: .utf8)
        try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: fakePCA.path)

        var config = BridgeConfig()
        config.pcAgentsPath = fakePCA.path
        let invite = "eyJ3aGF0Ijo'x\"$(touch /tmp/no)`ls`\n; rm -rf ~"
        var launch = WindowsAgentLaunch(project: "work/web-server", tab: "rev2", preset: Preset.builtIns[2], invite: invite, extra: ["--resume", "s-1"])
        launch.preset.extraInstructions = "Use 'aspas' e \"duplas\" e $HOME."
        let line = WindowsBridge(config: config, runner: FakeRunner([:])).startCommand(launch)

        let process = Process()
        process.executableURL = URL(fileURLWithPath: shell)
        process.arguments = ["-c", line]
        process.environment = ["PATH": "/usr/bin:/bin"]
        try process.run()
        process.waitUntilExit()
        #expect(process.terminationStatus == 0)

        let args = try String(contentsOf: dir.appending(path: "args"), encoding: .utf8)
        #expect(args == "rodar\nwork/web-server\nrev2\n")
        let json = try JSONDecoder().decode([String: String].self, from: Data(contentsOf: dir.appending(path: "stdin")))
        #expect(json == ["cmd": launch.preset.shellCommand(extra: ["--resume", "s-1"]), "convite": invite])
    }

    @Test func noInviteNoKey() throws {
        let json = try JSONDecoder().decode([String: String].self, from: builderLaunch(invite: "").payload)
        #expect(Set(json.keys) == ["cmd"])
    }
}

@Suite struct ReleaseAgentTests {
    @Test(arguments: [
        (Int32(0), ReleaseOutcome.released),
        (Int32(3), ReleaseOutcome.stillRunning),
        (Int32(4), ReleaseOutcome.notFound),
    ])
    func exitCodes(code: Int32, outcome: ReleaseOutcome) async {
        let fake = FakeRunner(["win": CommandResult(exitCode: code)])
        #expect(await WindowsBridge(runner: fake).releaseAgent(sessionID: "s-1") == outcome)
        #expect(fake.recorded[0].last == "~/.local/bin/pc-agents soltar s-1")
    }

    @Test func otherErrors() async {
        let fake = FakeRunner(["win": CommandResult(exitCode: 1, stderr: "rex: no server\n")])
        #expect(await WindowsBridge(runner: fake).releaseAgent(sessionID: "s-1") == .failed("pc-agents soltar saiu com erro 1: rex: no server"))
        #expect(await WindowsBridge(runner: FakeRunner([:])).releaseAgent(sessionID: "s-1")
            == .failed("O Linux do Windows não respondeu (o modo código está ligado?)"))
        let timedOut = FakeRunner(["win": CommandResult(exitCode: 15, timedOut: true)])
        #expect(await WindowsBridge(runner: timedOut).releaseAgent(sessionID: "s-1") == .failed("pc-agents soltar passou do tempo"))
    }

    @Test func badSessionNeverReachesSsh() async {
        let fake = FakeRunner([:])
        #expect(await WindowsBridge(runner: fake).releaseAgent(sessionID: "x; reboot") == .failed("Sessão inválida: x; reboot"))
        #expect(fake.recorded.isEmpty)
    }
}
