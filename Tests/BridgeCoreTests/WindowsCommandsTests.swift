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
    var src: String?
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

    @Test func theMirrorJobTakesAPathInsideTheProfileAndCapsTheHaves() async throws {
        let runner = ScriptedCommands([("windows", CommandResult(exitCode: 0))])
        let c = commands(runner)
        for source in ["../x", "C:\\x", "code\\x", "/code/x", "-code", "code/a b", "code/~x"] {
            #expect(await c.mirrorBundle(source: source, haves: [], to: ".kiwibridge/g.bundle").exitCode == 2, "\(source)")
        }
        #expect(await c.mirrorBundle(source: "code/x", haves: ["HEAD"], to: ".kiwibridge/g.bundle").exitCode == 2)
        #expect(runner.calls.isEmpty)

        let haves = (0..<150).map { String(format: "%040x", $0) }
        _ = await c.mirrorBundle(source: "code/side-project", haves: haves, to: ".kiwibridge/g.bundle")
        let sent = try job(try #require(runner.calls.first))
        #expect(sent == CommandsJob(op: "mirror", haves: Array(haves.prefix(100)), out: ".kiwibridge/g.bundle", src: "code/side-project"))
    }

    @Test(arguments: [("WindowsCommands", WindowsCommands.script), ("WindowsFiles", WindowsFiles.script)])
    func everySlashInAWindowsPathBecomesABackslash(name: String, script: String) {
        let replaces = script.components(separatedBy: "-replace '/', ").dropFirst()
        #expect(!replaces.isEmpty, "\(name)")
        for rest in replaces {
            #expect(rest.hasPrefix("'\\')"), "\(name): -replace '/', \(rest.prefix(8))")
        }
    }

    @Test func theBranchListFromTheWindowsKeepsOnlyCleanBranches() {
        let a = String(repeating: "a", count: 40), b = String(repeating: "b", count: 40)
        let out = [
            "branch=\(a) refs/heads/main", "branch=\(b) refs/heads/t12/fix", "branch=\(a) refs/heads/../evil", "branch=\(a) refs/heads/-x",
            "branch=\(a) refs/tags/v1", "branch=HEAD refs/heads/x", "branch=\(a.uppercased()) refs/heads/y", "branch=\(a) refs/heads/a b",
            "branch=\(a) refs/heads/café", "tip=\(a)", "",
        ].joined(separator: "\r\n")
        #expect(WindowsCommands.mirrorBranches(out) == ["main": a, "t12/fix": b])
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
        #expect(WindowsCommands.command.utf8.count < 30_000)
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
        #expect(script.contains("$p.StandardInput.BaseStream.Close()"))
        #expect(script.contains("'.kiwi\\bin\\kiwi.exe'"))
        #expect(script.contains("KIWI_SEAT_TOKEN"))
        #expect(script.contains("GIT_TERMINAL_PROMPT"))
        for word in ["Invoke-Expression", "iex ", "cmd.exe", "cmd /c", "Start-Process", "Get-Content", "Set-Content", "Out-File"] {
            #expect(!script.contains(word), "\(word)")
        }
    }
}
