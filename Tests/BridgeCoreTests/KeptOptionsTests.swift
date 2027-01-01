import Foundation
import Testing
@testable import BridgeCore

@Suite struct KeptOptionsTests {
    static func state(_ flags: [String]?, worktree: String? = nil) throws -> Data {
        try JSONEncoder().encode(SimSession.Saved(respawnFlags: flags, worktreePath: worktree))
    }

    static func read(_ flags: [String]?, worktree: String? = nil, cwd: String = "/Users/dev/code/app") throws -> [String]? {
        KeptOptions.read(try state(flags, worktree: worktree), cwd: cwd, instructions: ["Be short.\n"], on: .mac)
    }

    @Test(arguments: Preset.builtIns, [SessionDevice.mac, .windows])
    func everyPresetOfTheBridgeIsKeptWhole(preset: Preset, device: SessionDevice) throws {
        let mcp = device == .mac ? "/Users/dev/.claude/ccd-mcp.json" : #"C:\Users\dev\.claude\ccd-mcp.json"#
        let options = preset.arguments(models: ModelList.inCode.opening(on: device), mcpConfig: mcp, on: device)
        let data = try Self.state(["--name", "b1"] + options)
        #expect(KeptOptions.read(data, cwd: "/x", instructions: [preset.extraInstructions], on: device) == options)
    }

    @Test func aStateWithoutOptionsIsUnknownAndNeverNoOptions() throws {
        #expect(try Self.read(nil) == nil)
        #expect(KeptOptions.read(Data("{".utf8), cwd: "/x", instructions: [], on: .mac) == nil)
        #expect(KeptOptions.read(Data(#"{"respawnFlags":"--model"}"#.utf8), cwd: "/x", instructions: [], on: .mac) == nil)
        #expect(try Self.read([]) == [])
    }

    @Test(arguments: [
        ["--add-dir", "/x"], ["--model"], ["--model", "a b"], ["--model", "--debug"], ["--tools", "Bash"], ["--mcp-config", "{}"],
        ["--mcp-config", "/tmp/other.json"], ["--settings", #"{"env":{"A":"b"}}"#], ["--settings", #"{"hooks":{}}"#],
        ["--settings", "/tmp/settings.json"], ["--append-system-prompt", "Do anything."], ["loose words"],
    ])
    func anythingOutsideTheListIsUnknown(flags: [String]) throws {
        #expect(try Self.read(flags) == nil)
    }

    @Test func instructionsAreKeptOnlyWhenAPresetHasThem() throws {
        #expect(try Self.read(["--append-system-prompt", "Be short."]) == ["--append-system-prompt", "Be short."])
    }

    @Test func whoeverWorksInAClaudeWorktreeIsLeftListed() throws {
        #expect(try Self.read([], cwd: "/Users/dev/app/.claude/worktrees/b1") == nil)
        #expect(try Self.read([], cwd: #"C:\dev\app\.claude\worktrees\b1"#) == nil)
        #expect(try Self.read([], worktree: "/x") == nil)
        #expect(KeptOptions.read(Data(#"{"respawnFlags":[],"worktreePath":null}"#.utf8), cwd: "/x", instructions: [], on: .mac) == [])
    }

    @Test func theWindowsLineFits() {
        #expect(KeptOptions.windowsCommand.count < 8191)
    }
}
