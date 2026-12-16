import Foundation
import Testing
@testable import BridgeCore

func ccdArgs(window: Int, model: String, effort: String) -> [String] {
    [
        "--tools", "Bash,Read,Edit,Write,Grep,Glob,ToolSearch,WebFetch,WebSearch,Monitor,NotebookEdit,TaskStop",
        "--mcp-config", "MCP", "--strict-mcp-config",
        "--settings", "{\"autoCompactWindow\":\(window),\"modelSettings\":{\"\(model)\":{\"autoCompactWindow\":\(window)}}}",
        "--dangerously-skip-permissions", "--model", model, "--effort", effort,
    ]
}

let ccdPersonas: [(id: String, args: [String])] = [
    ("lead", ccdArgs(window: 600_000, model: "claude-opus-5-5", effort: "high")),
    ("builder", ccdArgs(window: 400_000, model: "claude-opus-5-5", effort: "high")),
    ("reviewer", ccdArgs(window: 600_000, model: "claude-opus-5-5", effort: "high")),
    ("bug", ccdArgs(window: 600_000, model: "claude-opus-5-5", effort: "high")),
    ("explorer", ccdArgs(window: 600_000, model: "claude-fable-5-2", effort: "high")),
    ("releaser", ccdArgs(window: 300_000, model: "claude-opus-5-5", effort: "medium")),
]

func builtIn(_ id: String) -> Preset { Preset.builtIns.first { $0.id == id }! }

func tempPresetStore() -> PresetStore {
    PresetStore(
        url: FileManager.default.temporaryDirectory
            .appending(path: "kiwibridge-tests-\(UUID().uuidString)/presets.json"))
}

@Suite struct PresetCommandTests {
    @Test func sixBuiltInsInCcdOrder() {
        #expect(Preset.builtIns.map(\.name) == ["Lead", "Builder", "Reviewer", "Bug hunter", "Explorer", "Releaser"])
        #expect(Preset.builtIns.allSatisfy { $0.builtIn && $0.skipPermissions && $0.tools == .lean && $0.problem == nil })
        #expect(Set(Preset.builtIns.map(\.shortcut)).count == 6)
    }

    @Test(arguments: ccdPersonas.map(\.id))
    func sameArgumentsAsCcd(id: String) {
        let expected = ccdPersonas.first { $0.id == id }!.args
        #expect(builtIn(id).arguments(mcpConfig: "MCP") == expected)
    }

    @Test func extraGoesLast() {
        let args = builtIn("builder").arguments(mcpConfig: "MCP", extra: ["--resume", "abc"])
        #expect(args.suffix(2) == ["--resume", "abc"])
    }

    @Test func askingPresetHasNoSkipFlag() {
        var p = builtIn("builder")
        p.skipPermissions = false
        #expect(!p.arguments().contains("--dangerously-skip-permissions"))
    }

    @Test func fullHasNoToolListNorMcp() {
        var p = builtIn("reviewer")
        p.tools = .full
        let args = p.arguments()
        #expect(!args.contains("--tools") && !args.contains("--mcp-config") && !args.contains("--strict-mcp-config"))
        #expect(args.contains("--settings"))
        #expect(!p.shellCommand().contains("jq"))
    }

    @Test func extraInstructionsAppendToSystemPrompt() {
        var p = Preset.blank()
        p.extraInstructions = "  Responda em português.\n"
        let args = p.arguments()
        #expect(args.suffix(2) == ["--append-system-prompt", "Responda em português."])
        p.extraInstructions = " \n"
        #expect(!p.arguments().contains("--append-system-prompt"))
    }

    @Test func shellQuote() {
        #expect(Preset.shellQuote("claude-opus-5-5") == "claude-opus-5-5")
        #expect(Preset.shellQuote("{\"a\":1}") == "'{\"a\":1}'")
        #expect(Preset.shellQuote("it's") == "'it'\\''s'")
        #expect(Preset.shellQuote("") == "''")
        #expect(Preset.shellQuote("$HOME") == "'$HOME'")
    }

    static let nasty = [
        "/tmp/a'\u{0301}; echo INJETADO; '\u{0301}", "it's", "'", "''", "a'b'c", "$(id) `id` \"x\" \\ !", "linha 1\nlinha 2",
        "\u{2019}\u{0301}", "ação & cia", "",
    ]

    @Test func aQuoteGluedToACombiningAccentIsStillEscapedForZsh() {
        let text = "/tmp/a'\u{0301}; echo INJETADO; '\u{0301}"
        let expected = "'/tmp/a'\\''\u{0301}; echo INJETADO; '\\''\u{0301}'"
        #expect(Array(Preset.singleQuoted(text).unicodeScalars) == Array(expected.unicodeScalars))
        #expect(Array(Preset.shellQuote(text).unicodeScalars) == Array(expected.unicodeScalars))
    }

    @Test(arguments: nasty)
    func zshReadsAQuotedTextBackAsOneArgument(text: String) async throws {
        let ran = try await TestProcess.run("/bin/zsh", ["-f", "-c", "printf '%s|' \(Preset.singleQuoted(text)) fim"])

        #expect(ran.status == 0)
        #expect(ran.out == "\(text)|fim|")
    }

    @Test(arguments: ["/bin/zsh", "/bin/bash"])
    func shellCommandRunsLikeCcd(shell: String) async throws {
        let dir = FileManager.default.temporaryDirectory.appending(path: "kiwibridge-preset-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: dir) }
        let bin = dir.appending(path: "bin"), home = dir.appending(path: "home")
        try FileManager.default.createDirectory(at: bin, withIntermediateDirectories: true)
        try FileManager.default.createDirectory(at: home.appending(path: ".claude"), withIntermediateDirectories: true)
        try #"{"mcpServers":{"context7":{"command":"x"},"other":{}}}"#.write(to: home.appending(path: ".claude.json"), atomically: true, encoding: .utf8)
        try "#!/bin/sh\nfor a in \"$@\"; do printf '%s\\n' \"$a\"; done\n".write(to: bin.appending(path: "claude"), atomically: true, encoding: .utf8)
        try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: bin.appending(path: "claude").path)

        var p = builtIn("explorer")
        p.extraInstructions = "Diga \"oi\" e não use $HOME nem `ls`; it's fine."
        let ran = try await TestProcess.run(
            shell, ["-c", p.shellCommand(extra: ["--resume", "s-1"])],
            environment: ["HOME": home.path, "PATH": "\(bin.path):/opt/homebrew/bin:/usr/bin:/bin"])
        let lines = ran.out
            .split(separator: "\n", omittingEmptySubsequences: false).dropLast().map(String.init)

        let mcp = home.appending(path: ".claude/ccd-mcp.json").path
        let expected =
            ccdPersonas.first { $0.id == "explorer" }!.args.map { $0 == "MCP" ? mcp : $0 }
            + ["--append-system-prompt", p.extraInstructions, "--resume", "s-1"]
        #expect(ran.status == 0)
        #expect(lines == expected)
        if ["/opt/homebrew/bin/jq", "/usr/bin/jq"].contains(where: FileManager.default.isExecutableFile(atPath:)) {
            let written = try String(contentsOfFile: mcp, encoding: .utf8)
            #expect(written.trimmingCharacters(in: .whitespacesAndNewlines) == #"{"mcpServers":{"context7":{"command":"x"}}}"#)
            let mode = try FileManager.default.attributesOfItem(atPath: mcp)[.posixPermissions] as? Int
            #expect(mode == 0o600)
        }
    }
}

@Suite struct PresetValidationTests {
    @Test func blankAsksBeforeActing() {
        let p = Preset.blank()
        #expect(!p.skipPermissions && !p.builtIn)
        #expect(p.model == .opus && p.effort == .medium && p.contextWindow == 200_000 && p.tools == .lean)
        #expect(p.problem == nil)
    }

    @Test(arguments: ["b", "rev", "bug-hunter", "lead"])
    func goodShortcuts(s: String) { #expect(Preset.isValidShortcut(s)) }

    @Test(arguments: ["B", "b1", "1b", "-b", "b-", "ré", "b c", "b/x"])
    func badShortcuts(s: String) { #expect(!Preset.isValidShortcut(s)) }

    @Test func problems() {
        var p = Preset.blank()
        p.name = "  "
        #expect(p.problem != nil)
        p = Preset.blank()
        p.contextWindow = 10_000
        #expect(p.problem != nil)
        p = Preset.blank()
        p.program = "codex"
        #expect(p.problem != nil)
        p = Preset.blank()
        p.shortcut = "b2"
        #expect(p.problem != nil)
    }
}

@Suite struct PresetStoreTests {
    @Test func withoutFileTheSixFromCcd() throws {
        #expect(try tempPresetStore().load() == Preset.builtIns)
    }

    @Test func editBuiltInKeepsItBuiltInAndInPlace() throws {
        let store = tempPresetStore()
        var b = builtIn("builder")
        b.effort = .xhigh
        b.builtIn = false
        try store.save(b)
        let all = try store.load()
        #expect(all.map(\.id) == Preset.builtIns.map(\.id))
        #expect(all[1].effort == .xhigh && all[1].builtIn)
    }

    @Test func createStartsWithoutSkipPermissions() throws {
        let store = tempPresetStore()
        let a = try store.create()
        let b = try store.create()
        #expect(!a.skipPermissions && !a.builtIn)
        #expect(a.name == "Novo preset" && b.name == "Novo preset 2")
        #expect(try store.load().suffix(2).map(\.id) == [a.id, b.id])
    }

    @Test func duplicateNeverInheritsSkipPermissions() throws {
        let store = tempPresetStore()
        let copy = try store.duplicate(id: "lead")
        #expect(copy.name == "Lead (cópia)" && copy.shortcut == "" && !copy.skipPermissions && !copy.builtIn)
        #expect(copy.model == .opus && copy.contextWindow == 600_000 && copy.channelsRole == "lead")
        #expect(try store.duplicate(id: "lead").name == "Lead (cópia) 2")
    }

    @Test func shortcutsAreUnique() throws {
        let store = tempPresetStore()
        var p = try store.create()
        p.shortcut = "b"
        #expect(throws: PresetStore.StoreError.duplicateShortcut("b")) { try store.save(p) }
        p.shortcut = "doc"
        try store.save(p)
        #expect(try store.load().last?.shortcut == "doc")
    }

    @Test func invalidIsNotSaved() throws {
        let store = tempPresetStore()
        var p = Preset.blank()
        p.name = ""
        #expect(throws: PresetStore.StoreError.self) { try store.save(p) }
        #expect(!FileManager.default.fileExists(atPath: store.url.path))
    }

    @Test func builtInsCannotBeDeletedButReset() throws {
        let store = tempPresetStore()
        #expect(throws: PresetStore.StoreError.builtInCannotBeDeleted("Lead")) { try store.delete(id: "lead") }
        var lead = builtIn("lead")
        lead.model = .sonnet
        try store.save(lead)
        try store.reset(id: "lead")
        #expect(try store.load() == Preset.builtIns)
    }

    @Test func deleteCreated() throws {
        let store = tempPresetStore()
        let p = try store.create()
        try store.delete(id: p.id)
        #expect(try store.load() == Preset.builtIns)
        #expect(throws: PresetStore.StoreError.notFound(p.id)) { try store.delete(id: p.id) }
    }

    @Test func missingBuiltInsComeBack() throws {
        let store = tempPresetStore()
        var custom = Preset.blank(id: "x", name: "Meu")
        custom.builtIn = true
        let file = PresetStore.File(version: 1, presets: [builtIn("lead"), custom])
        try FileManager.default.createDirectory(at: store.url.deletingLastPathComponent(), withIntermediateDirectories: true)
        try JSONEncoder().encode(file).write(to: store.url)
        let all = try store.load()
        #expect(all.map(\.id) == Preset.builtIns.map(\.id) + ["x"])
        #expect(!all.last!.builtIn)
    }

    @Test func brokenFileSaysSo() throws {
        let store = tempPresetStore()
        try FileManager.default.createDirectory(at: store.url.deletingLastPathComponent(), withIntermediateDirectories: true)
        try "not json".write(to: store.url, atomically: true, encoding: .utf8)
        #expect(throws: PresetStore.StoreError.self) { try store.load() }
    }
}
