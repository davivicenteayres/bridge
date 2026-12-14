import Foundation
import Testing
@testable import BridgeCore

private let builder = Preset.builtIns[1]

private func live(_ name: String, pid: Int? = 4242, kind: BackgroundSession.Kind = .background) -> BackgroundSession {
    BackgroundSession(
        shortID: "1a2b3c4d", name: name, cwd: "/Users/dev/code/side-project", kind: kind, state: .done, pid: pid,
        startedAt: Date(timeIntervalSince1970: 0))
}

private func new(name: String = "b1-side-project", folder: String = "/Users/dev/code/side-project", invite: String = "Entre no canal: convite de exemplo")
    -> NewSession
{
    NewSession(device: .mac, preset: builder, folder: folder, name: name, invite: invite)
}

private func list(_ sessions: [BackgroundSession] = [], problem: String? = nil) -> BackgroundSessionList {
    BackgroundSessionList(device: .mac, sessions: sessions, problem: problem)
}

@Suite struct SessionLaunchTests {
    @Test func theNameComesFromThePresetAndTheFolderAndSkipsTheOnesInUse() {
        let name = SessionLaunch.suggestName(preset: builder, folder: "/Users/dev/code/side-project", taken: [])
        #expect(name == "\(builder.shortcut)-side-project")
        #expect(SessionLaunch.suggestName(preset: builder, folder: "/Users/dev/code/side-project", taken: [name.uppercased()]) == "\(name)-2")
        #expect(SessionLaunch.suggestName(preset: builder, folder: "/Users/dev/code/side-project", taken: [name, "\(name)-2"]) == "\(name)-3")
        #expect(SessionLaunch.suggestName(preset: builder, folder: #"C:\Users\dev\code\web server"#, taken: []) == "\(builder.shortcut)-web-server")
        #expect(BackgroundSessions.nameProblem(SessionLaunch.suggestName(preset: builder, folder: "/Users/dev/code/ação & cia", taken: [])) == nil)
        #expect(SessionLaunch.clean("---") == "sessao")
    }

    @Test func theInviteIsTheFirstPromptAndThePresetBecomesTheOptions() throws {
        let start = try SessionLaunch.request(
            new(invite: "  Entre no canal: convite de exemplo\n"), among: list(), mcpConfig: "/Users/dev/.claude/ccd-mcp.json"
        )
        .get()

        #expect(start.name == "b1-side-project")
        #expect(start.folder == "/Users/dev/code/side-project")
        #expect(start.prompt == "Entre no canal: convite de exemplo")
        #expect(start.options == builder.arguments(mcpConfig: "/Users/dev/.claude/ccd-mcp.json"))
        #expect(BackgroundSessions.optionsProblem(start.options) == nil)
    }

    @Test func withoutTheLeanToolsFileTheOptionsNameNoFile() {
        var lean = builder
        lean.tools = .lean
        let options = SessionLaunch.options(for: lean, mcpConfig: nil)
        #expect(!options.contains("--mcp-config"))
        #expect(!options.contains(Preset.mcpConfigPath))
        #expect(options.contains("--strict-mcp-config"))
        #expect(options.contains("--tools"))
        #expect(SessionLaunch.options(for: lean, mcpConfig: "/Users/dev/.claude/ccd-mcp.json").contains("/Users/dev/.claude/ccd-mcp.json"))
    }

    @Test func aNameOfALiveSessionIsRefusedAndOneThatSleepsOrRunsInATerminalIsNot() {
        #expect(SessionLaunch.request(new(), among: list([live("B1-Side-Project")]), mcpConfig: nil) == .failure(.nameTaken("b1-side-project")))
        #expect((try? SessionLaunch.request(new(), among: list([live("b1-side-project", pid: nil)]), mcpConfig: nil).get()) != nil)
        #expect((try? SessionLaunch.request(new(), among: list([live("b1-side-project", kind: .interactive)]), mcpConfig: nil).get()) != nil)
        #expect((try? SessionLaunch.request(new(), among: list([live("outra")]), mcpConfig: nil).get()) != nil)
        #expect(SessionLaunch.liveNames(in: [live("a"), live("b", pid: nil), live("c", kind: .interactive)]) == ["a"])
    }

    @Test func aListThatCouldNotBeReadStartsNothing() {
        let unread = list(problem: "Não achei o Claude Code nesse computador.")
        #expect(SessionLaunch.request(new(), among: unread, mcpConfig: nil) == .failure(.listUnread("Não achei o Claude Code nesse computador.")))
        #expect(SessionLaunch.Refusal.listUnread("x").description.contains("não abri nada"))
    }

    @Test func noFolderOrNoInviteStartsNothing() {
        #expect(SessionLaunch.request(new(folder: "  "), among: list(), mcpConfig: nil) == .failure(.noFolder))
        #expect(SessionLaunch.request(new(invite: " \n "), among: list(), mcpConfig: nil) == .failure(.noInvite))
    }

    @Test func onlyTheNotTrustedErrorAsksForTrust() {
        #expect(SessionLaunch.needsTrust(.failed("Abrir a sessão saiu com erro 1: Workspace not trusted. Run `claude` in /Users/dev/code once")))
        #expect(!SessionLaunch.needsTrust(.failed("Abrir a sessão saiu com erro 1: outra coisa")))
        #expect(!SessionLaunch.needsTrust(.claudeMissing))
        #expect(!SessionLaunch.needsTrust(.unreachable))
    }

    @Test func theTrustCommandOpensClaudeInTheFolderAndNothingElse() {
        #expect(SessionLaunch.trustCommand(device: .mac, folder: "/Users/dev/code/side-project") == "cd -- /Users/dev/code/side-project && claude")
        #expect(SessionLaunch.trustCommand(device: .mac, folder: "/Users/dev/it's; here") == "cd -- '/Users/dev/it'\\''s; here' && claude")
        #expect(
            SessionLaunch.trustCommand(device: .windows, folder: #"C:\Users\dev\code\it's"#)
                == #"Set-Location -LiteralPath 'C:\Users\dev\code\it''s'; claude"#)
        #expect(
            SessionLaunch.trustScript(claudePath: "/usr/local/bin/claude", folder: "/Users/dev/code/it's; here")
                == "#!/bin/zsh\ncd -- '/Users/dev/code/it'\\''s; here' && exec '/usr/local/bin/claude'\n")
        #expect(SessionLaunch.trustScript(claudePath: "/usr/local/bin/claude", folder: "relative/folder") == nil)
        #expect(SessionLaunch.trustScript(claudePath: "/usr/local/bin/claude", folder: "/Users/dev/a\nrm -rf ~") == nil)
    }

    @Test func theTrustFileGoesInTheSameOwnerOnlyFolder() throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: "kb-trust-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o755])

        let file = try SessionLaunch.writeTrust(claudePath: "/usr/local/bin/claude", folder: "/Users/dev/code/side-project", in: folder).get()

        #expect(file.lastPathComponent == "confiar.command")
        let folderMode = try #require(try FileManager.default.attributesOfItem(atPath: folder.path)[.posixPermissions] as? NSNumber)
        #expect(folderMode.intValue == 0o700)
        let mode = try #require(try FileManager.default.attributesOfItem(atPath: file.path)[.posixPermissions] as? NSNumber)
        #expect(mode.intValue == 0o700)
        #expect(SessionLaunch.writeTrust(claudePath: "/usr/local/bin/claude", folder: "relative", in: folder) == .failure(.notASession))
    }
}
