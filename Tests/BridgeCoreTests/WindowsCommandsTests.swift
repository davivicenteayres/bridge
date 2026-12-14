import Foundation
import Testing

@testable import BridgeCore

struct CommandsJob: Decodable, Equatable {
    var op: String
    var exe: String?
    var argline: String?
    var dir: String?
    var token: String?
    var branch: String?
    var haves: [String]?
    var out: String?
    var pid: Int?
    var bundle: String?
    var ref: String?
}

@Suite struct WindowsCommandsTests {
    func commands(_ runner: ScriptedCommands) -> WindowsCommands {
        var config = BridgeConfig()
        config.historyStore = nil
        return WindowsCommands(bridge: WindowsBridge(config: config, runner: runner))
    }

    func job(_ call: ScriptedCommands.Call) throws -> CommandsJob {
        let line = try #require(call.stdin.flatMap { String(data: $0, encoding: .utf8) })
        let json = try #require(Data(base64Encoded: line.trimmingCharacters(in: .whitespacesAndNewlines)))
        return try JSONDecoder().decode(CommandsJob.self, from: json)
    }

    @Test func theTokenGoesInTheJobNeverOnTheCommandLine() async throws {
        let runner = ScriptedCommands([("windows", CommandResult(exitCode: 0))])
        _ = await commands(runner).run(.kiwi, ["seat", "bind", "--as", "b1"], in: "C:\\Users\\dev\\code\\side-project", token: "tok_secret")
        let call = try #require(runner.calls.first)
        #expect(!call.arguments.joined(separator: " ").contains("tok_secret"))
        #expect(call.arguments.last == WindowsCommands.command)
        let sent = try job(call)
        #expect(sent == CommandsJob(op: "run", exe: "kiwi", argline: "seat bind --as b1", dir: "C:\\Users\\dev\\code\\side-project", token: "tok_secret"))
    }

    @Test func badFoldersAndArgumentsNeverReachTheWindows() async throws {
        let runner = ScriptedCommands([("windows", CommandResult(exitCode: 0))])
        let c = commands(runner)
        for folder in ["code\\x", "C:", "C:/x", "C:\\a\\..\\b", "C:\\a\"b", "C:\\a\nb", "\\\\server\\share", "1:\\x"] {
            #expect(await c.run(.git, ["status"], in: folder).exitCode == WindowsCommands.folderMissing, "\(folder)")
        }
        #expect(await c.run(.git, ["commit", "-m", "a\u{0}b"], in: nil).exitCode == 2)
        #expect(await c.bundle(folder: "C:\\x", branch: "-x", haves: [], to: ".kiwibridge/a.bundle").exitCode == 2)
        #expect(await c.bundle(folder: "C:\\x", branch: "main", haves: ["HEAD"], to: ".kiwibridge/a.bundle").exitCode == 2)
        #expect(await c.bundle(folder: "C:\\x", branch: "main", haves: [], to: "../a.bundle").exitCode == 2)
        #expect(await c.isRunning(pid: 1) == nil)
        #expect(runner.calls.isEmpty)
    }

    @Test func theBundleJobCarriesTheHavesAndAnswersWithTheTip() async throws {
        let tip = String(repeating: "a", count: 40), have = String(repeating: "b", count: 40)
        let runner = ScriptedCommands([("windows", CommandResult(exitCode: 0, stdout: "tip=\(tip)\nexcluded=1\n"))])
        let r = await commands(runner).bundle(folder: "C:\\x", branch: "t12-fix", haves: [have], to: ".kiwibridge/s.bundle")
        #expect(MacCrossingSide.fields(r.stdout)["tip"] == [tip])
        #expect(try job(#require(runner.calls.first)) == CommandsJob(op: "bundle", dir: "C:\\x", branch: "t12-fix", haves: [have], out: ".kiwibridge/s.bundle"))
    }

    @Test func theFetchTakesOnlyABundleFromTheProfileIntoAKiwibridgeRef() async throws {
        let runner = ScriptedCommands([("windows", CommandResult(exitCode: 0))])
        let c = commands(runner)
        let ref = "refs/kiwibridge/chegada/\(crossingAgent.sessionID)"
        #expect(await c.fetchBundle(folder: "C:\\x", bundle: ".kiwibridge/v.bundle", branch: "t12-fix", into: "refs/heads/main").exitCode == 2)
        #expect(await c.fetchBundle(folder: "C:\\x", bundle: "../v.bundle", branch: "t12-fix", into: ref).exitCode == 2)
        #expect(await c.fetchBundle(folder: "C:\\x", bundle: ".kiwibridge/v.bundle", branch: "-x", into: ref).exitCode == 2)
        #expect(runner.calls.isEmpty)
        _ = await c.fetchBundle(folder: "C:\\x", bundle: ".kiwibridge/v.bundle", branch: "t12-fix", into: ref)
        #expect(
            try job(#require(runner.calls.first))
                == CommandsJob(op: "fetch", dir: "C:\\x", branch: "t12-fix", bundle: ".kiwibridge/v.bundle", ref: ref))
        #expect(WindowsCommands.script.contains("transfer.fsckObjects=true fetch"))
    }

    @Test func aliveReadsYesNoAndUnknown() async throws {
        for (out, expected) in [("alive=1\n", true), ("alive=0\n", false), ("", nil)] as [(String, Bool?)] {
            let runner = ScriptedCommands([("windows", CommandResult(exitCode: 0, stdout: out))])
            #expect(await commands(runner).isRunning(pid: 4242) == expected)
            #expect(try job(#require(runner.calls.first)) == CommandsJob(op: "alive", pid: 4242))
        }
    }

    @Test func theScriptClosesStdinAndFindsTheKiwiOfTheUser() {
        let script = WindowsCommands.script
        #expect(script.contains("$p.StandardInput.Close()"))
        #expect(script.contains("'.kiwi\\bin\\kiwi.exe'"))
        #expect(script.contains("KIWI_SEAT_TOKEN"))
        #expect(script.contains("GIT_TERMINAL_PROMPT"))
        for word in ["Invoke-Expression", "iex ", "cmd.exe", "cmd /c", "Start-Process", "Get-Content", "Set-Content", "Out-File"] {
            #expect(!script.contains(word), "\(word)")
        }
    }
}
