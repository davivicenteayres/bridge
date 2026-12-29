import Foundation
import Testing
@testable import BridgeCore

private let builder = Preset.builtIns[1]

private func live(_ name: String, pid: Int? = 4242, kind: BackgroundSession.Kind = .background) -> BackgroundSession {
    BackgroundSession(
        shortID: "1a2b3c4d", name: name, cwd: "/Users/dev/code/side-project", kind: kind, state: .done, pid: pid,
        startedAt: Date(timeIntervalSince1970: 0))
}

private func new(name: String = "b1-side-project", folder: String = "/Users/dev/code/side-project", message: String = "Entre no canal: convite de exemplo")
    -> NewSession
{
    NewSession(device: .mac, preset: builder, folder: folder, name: name, message: message)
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
        #expect(SessionLaunch.clean("---") == "agente")
    }

    @Test(arguments: ["/rename x", "\n!ls", "- x", "a\u{202E}b", String(repeating: "a", count: 4001)])
    func aMessageClaudeWouldRunOrNobodyCanReadIsRefusedHereToo(message: String) throws {
        let why = try #require(Elo.messageProblem(message))
        let result = SessionLaunch.request(new(message: message), among: list(), mcpConfig: nil, models: .inCode)
        #expect(result == .failure(.badMessage(why)))
        #expect("\(SessionLaunch.Refusal.badMessage(why))" == why)
    }

    @Test func theMessageIsTheFirstPromptAndThePresetBecomesTheOptions() throws {
        let start = try SessionLaunch.request(
            new(message: "Entre no canal: convite de exemplo"), among: list(), mcpConfig: "/Users/dev/.claude/ccd-mcp.json",
            models: .inCode
        )
        .get()

        #expect(start.name == "b1-side-project")
        #expect(start.folder == "/Users/dev/code/side-project")
        #expect(start.prompt == "Entre no canal: convite de exemplo")
        #expect(start.options == builder.arguments(models: .inCode, mcpConfig: "/Users/dev/.claude/ccd-mcp.json"))
        #expect(BackgroundSessions.optionsProblem(start.options) == nil)
    }

    @Test func withoutTheLeanToolsFileTheOptionsNameNoFile() {
        var lean = builder
        lean.tools = .lean
        let options = SessionLaunch.options(for: lean, mcpConfig: nil, models: .inCode)
        #expect(!options.contains("--mcp-config"))
        #expect(!options.contains(Preset.mcpConfigPath))
        #expect(options.contains("--strict-mcp-config"))
        #expect(options.contains("--tools"))
        #expect(SessionLaunch.options(for: lean, mcpConfig: "/Users/dev/.claude/ccd-mcp.json", models: .inCode).contains("/Users/dev/.claude/ccd-mcp.json"))
    }

    @Test func aNameOfALiveSessionIsRefusedAndOneThatSleepsOrRunsInATerminalIsNot() {
        let taken = SessionLaunch.request(new(), among: list([live("B1-Side-Project")]), mcpConfig: nil, models: .inCode)
        #expect(taken == .failure(.nameTaken("b1-side-project")))
        #expect((try? SessionLaunch.request(new(), among: list([live("b1-side-project", pid: nil)]), mcpConfig: nil, models: .inCode).get()) != nil)
        #expect((try? SessionLaunch.request(new(), among: list([live("b1-side-project", kind: .interactive)]), mcpConfig: nil, models: .inCode).get()) != nil)
        #expect((try? SessionLaunch.request(new(), among: list([live("outra")]), mcpConfig: nil, models: .inCode).get()) != nil)
        #expect(SessionLaunch.liveNames(in: [live("a"), live("b", pid: nil), live("c", kind: .interactive)]) == ["a"])
    }

    @Test func aListThatCouldNotBeReadStartsNothing() {
        let unread = list(problem: "Não achei o Claude Code nesse computador.")
        let refused = SessionLaunch.request(new(), among: unread, mcpConfig: nil, models: .inCode)
        #expect(refused == .failure(.listUnread("Não achei o Claude Code nesse computador.")))
        #expect(SessionLaunch.Refusal.listUnread("x").description.contains("não abri nada"))
    }

    @Test func noFolderStartsNothingAndNoInviteOpensWithoutAMessage() throws {
        #expect(SessionLaunch.request(new(folder: "  "), among: list(), mcpConfig: nil, models: .inCode) == .failure(.noFolder))
        #expect(try SessionLaunch.request(new(message: " \n "), among: list(), mcpConfig: nil, models: .inCode).get().prompt == nil)
    }

    @Test func onlyTheNotTrustedErrorAsksForTrust() {
        #expect(SessionLaunch.needsTrust(.failed("Abrir o agente saiu com erro 1: Workspace not trusted. Run `claude` in /Users/dev/code once")))
        #expect(!SessionLaunch.needsTrust(.failed("Abrir o agente saiu com erro 1: outra coisa")))
        #expect(!SessionLaunch.needsTrust(.claudeMissing))
        #expect(!SessionLaunch.needsTrust(.unreachable))
    }

    @Test func theTrustCommandOpensClaudeInTheFolderAndNothingElse() {
        #expect(
            SessionLaunch.command(for: .trustFolder, device: .mac, folder: "/Users/dev/code/side-project") == "cd -- /Users/dev/code/side-project && claude")
        #expect(SessionLaunch.command(for: .trustFolder, device: .mac, folder: "/Users/dev/it's; here") == "cd -- '/Users/dev/it'\\''s; here' && claude")
        #expect(
            SessionLaunch.command(for: .trustFolder, device: .windows, folder: #"C:\Users\dev\code\it's"#)
                == #"Set-Location -LiteralPath 'C:\Users\dev\code\it''s'; claude"#)
        #expect(
            SessionLaunch.script(for: .trustFolder, claudePath: "/usr/local/bin/claude", folder: "/Users/dev/code/it's; here")
                == "#!/bin/zsh\ncd -- '/Users/dev/code/it'\\''s; here' && exec '/usr/local/bin/claude'\n")
        #expect(SessionLaunch.script(for: .trustFolder, claudePath: "/usr/local/bin/claude", folder: "relative/folder") == nil)
        #expect(SessionLaunch.script(for: .trustFolder, claudePath: "/usr/local/bin/claude", folder: "/Users/dev/a\nrm -rf ~") == nil)
    }

    @Test func theTrustFileGoesInTheSameOwnerOnlyFolder() throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: "kb-trust-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o755])

        let file = try SessionLaunch.write(.trustFolder, claudePath: "/usr/local/bin/claude", folder: "/Users/dev/code/side-project", in: folder).get()

        #expect(file.lastPathComponent == "confiar.command")
        let folderMode = try #require(try FileManager.default.attributesOfItem(atPath: folder.path)[.posixPermissions] as? NSNumber)
        #expect(folderMode.intValue == 0o700)
        let mode = try #require(try FileManager.default.attributesOfItem(atPath: file.path)[.posixPermissions] as? NSNumber)
        #expect(mode.intValue == 0o700)
        #expect(SessionLaunch.write(.trustFolder, claudePath: "/usr/local/bin/claude", folder: "relative", in: folder) == .failure(.notASession))
    }

    static let bypassRefused = SessionError.failed(
        "Abrir o agente saiu com erro 1: --bg with bypassPermissions requires accepting the disclaimer first. Run claude --dangerously-skip-permissions once interactively."
    )

    @Test func theBypassDisclaimerErrorAsksThePersonToAcceptItOnce() {
        #expect(SessionLaunch.needsBypassAccept(Self.bypassRefused))
        #expect(SessionLaunch.personStep(for: Self.bypassRefused) == .acceptBypass)
        #expect(
            SessionLaunch.personStep(for: .failed("Abrir o agente saiu com erro 1: Workspace not trusted. Run `claude` in the folder once")) == .trustFolder)
        #expect(SessionLaunch.personStep(for: .failed("Abrir o agente saiu com erro 1: read the disclaimer in the docs")) == nil)
        #expect(SessionLaunch.personStep(for: .failed("Abrir o agente saiu com erro 1: outra coisa")) == nil)
        #expect(SessionLaunch.personStep(for: .claudeMissing) == nil)
        #expect(SessionLaunch.personStep(for: .unreachable) == nil)
        #expect(!SessionLaunch.needsTrust(Self.bypassRefused))
    }

    @Test func theAcceptCommandOpensClaudeWithoutConfirmationInTheFolder() {
        #expect(
            SessionLaunch.command(for: .acceptBypass, device: .windows, folder: #"C:\Users\dev\code\it's"#)
                == #"Set-Location -LiteralPath 'C:\Users\dev\code\it''s'; claude --dangerously-skip-permissions"#)
        #expect(
            SessionLaunch.command(for: .acceptBypass, device: .mac, folder: "/Users/dev/it's; here")
                == "cd -- '/Users/dev/it'\\''s; here' && claude --dangerously-skip-permissions")
        #expect(
            SessionLaunch.script(for: .acceptBypass, claudePath: "/usr/local/bin/claude", folder: "/Users/dev/code/side-project")
                == "#!/bin/zsh\ncd -- '/Users/dev/code/side-project' && exec '/usr/local/bin/claude' --dangerously-skip-permissions\n")
        #expect(SessionLaunch.script(for: .acceptBypass, claudePath: "/usr/local/bin/claude", folder: "relative") == nil)
        #expect(SessionLaunch.script(for: .acceptBypass, claudePath: "/usr/local/bin/claude", folder: "/Users/dev/a\nrm -rf ~") == nil)
    }

    @Test func theAcceptFileHasItsOwnNameInTheOwnerOnlyFolder() throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: "kb-accept-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }

        let file = try SessionLaunch.write(.acceptBypass, claudePath: "/usr/local/bin/claude", folder: "/Users/dev/code/side-project", in: folder).get()

        #expect(file.lastPathComponent == "aceitar.command")
        let mode = try #require(try FileManager.default.attributesOfItem(atPath: file.path)[.posixPermissions] as? NSNumber)
        #expect(mode.intValue == 0o700)
        #expect(SessionLaunch.write(.acceptBypass, claudePath: "/usr/local/bin/claude", folder: "relative", in: folder) == .failure(.notASession))
    }

    @Test(arguments: SessionLaunch.PersonStep.allCases, SessionDevice.allCases)
    func everyStepSaysWhyWhereAndWhatToDoNext(step: SessionLaunch.PersonStep, device: SessionDevice) {
        #expect(step.why(on: device).contains(device.label))
        #expect(step.button(on: device).contains(device == .mac ? "terminal" : "PowerShell"))
        #expect(step.copied().contains("PowerShell do Windows"))
        #expect(step.opened().contains("terminal"))
    }

    @Test func theAcceptStepSaysWhatItUnlocks() {
        let why = SessionLaunch.PersonStep.acceptBypass.why(on: .windows)
        #expect(why.contains("sem pedir confirmação"))
        #expect(why.contains("todos os agentes sem confirmação desse computador"))
        #expect(why.contains("preset sem o ⚡"))
    }

    @Test(arguments: ["'", "\u{2018}", "\u{2019}", "\u{201A}", "\u{201B}"])
    func everyQuoteThatPowerShellReadsAsSingleIsDoubled(quote: String) {
        let folder = "C:\\Users\\dev\\it\(quote)s code\(quote); calc \(quote)"

        #expect(PowerShell.singleQuoted(folder) == "'C:\\Users\\dev\\it\(quote)\(quote)s code\(quote)\(quote); calc \(quote)\(quote)'")
        #expect(
            SessionLaunch.command(for: .trustFolder, device: .windows, folder: folder)
                == "Set-Location -LiteralPath 'C:\\Users\\dev\\it\(quote)\(quote)s code\(quote)\(quote); calc \(quote)\(quote)'; claude")
        #expect(
            SessionLaunch.command(for: .acceptBypass, device: .windows, folder: folder)?
                .hasSuffix("\(quote)\(quote)'; claude --dangerously-skip-permissions") == true)
    }

    static func loneQuotes(in quoted: String) -> Int {
        let inside = Array(quoted.unicodeScalars.dropFirst().dropLast())
        var lone = 0
        var run = 0
        for scalar in inside + [" "] {
            if PowerShell.singleQuotes.contains(scalar) {
                run += 1
            } else {
                if run % 2 == 1 { lone += 1 }
                run = 0
            }
        }
        return lone
    }

    @Test func aQuotedPowerShellStringHasNoLoneQuoteInside() {
        let text = "a'b\u{2018}c\u{2019}d\u{201A}e\u{201B}f\u{201C}g\u{201D}h\"i`$(x)"
        let quoted = PowerShell.singleQuoted(text)

        #expect(Self.loneQuotes(in: quoted) == 0)
        #expect(quoted.contains("\u{201C}g\u{201D}h\"i`$(x)"))
        #expect(PowerShell.singleQuoted("") == "''")
        #expect(Self.loneQuotes(in: "'a\u{2019}; calc; \u{2019}'") == 2)
    }

    @Test(arguments: ["'", "\u{2018}", "\u{2019}", "\u{201A}", "\u{201B}"])
    func aQuoteGluedToACombiningAccentIsStillDoubled(quote: String) {
        let folder = "C:\\a\(quote)\u{0301}; calc; \(quote)\u{0301}"
        let quoted = PowerShell.singleQuoted(folder)

        #expect(Self.loneQuotes(in: quoted) == 0)
        #expect(quoted.unicodeScalars.filter { PowerShell.singleQuotes.contains($0) }.count == 6)
        #expect(Array(quoted.unicodeScalars) == Array("'C:\\a\(quote)\(quote)\u{0301}; calc; \(quote)\(quote)\u{0301}'".unicodeScalars))
        #expect(SessionLaunch.command(for: .trustFolder, device: .windows, folder: folder).map(Self.commandQuotes) == 6)
    }

    static func commandQuotes(_ command: String) -> Int {
        command.unicodeScalars.filter { PowerShell.singleQuotes.contains($0) }.count
    }

    @Test func aFolderWithAControlCharacterOrEmptyMakesNoCommand() {
        for device in SessionDevice.allCases {
            #expect(SessionLaunch.command(for: .trustFolder, device: device, folder: "") == nil)
            #expect(SessionLaunch.command(for: .acceptBypass, device: device, folder: "C:\\Users\\dev\ncalc") == nil)
            #expect(SessionLaunch.command(for: .acceptBypass, device: device, folder: "/Users/dev/a\u{1B}b") == nil)
        }
        #expect(SessionLaunch.badFolder.contains("pasta"))
    }
}
