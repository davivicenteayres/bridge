import Foundation

// Presets: how the Bridge starts an agent. The six built-ins are the `ccd` personas from the
// the owner's `~/.zshrc` (`_ccd_persona` + the defaults in `ccd`), with the same model, effort and
// auto-compact window. The Mac is the source of the presets (spec #689): to start an agent on
// Windows, the Bridge builds the whole `claude` command here and sends it over `ssh win`.

/// The models `ccd` knows by name.
public enum PresetModel: String, Sendable, Codable, CaseIterable {
    case opus = "claude-opus-5-5"
    case sonnet = "claude-sonnet-5-5"
    case haiku = "claude-haiku-5-5"
    case fable = "claude-fable-5-2"

    public var label: String {
        switch self {
        case .opus: "Opus 5.5"
        case .sonnet: "Sonnet 5.5"
        case .haiku: "Haiku 5.5"
        case .fable: "Fable 5.2"
        }
    }
}

/// `claude --effort`.
public enum PresetEffort: String, Sendable, Codable, CaseIterable {
    case low, medium, high, xhigh, max

    public var label: String {
        switch self {
        case .low: "baixo"
        case .medium: "médio"
        case .high: "alto"
        case .xhigh: "extra alto"
        case .max: "máximo"
        }
    }
}

/// Which tools the agent gets.
public enum PresetTools: String, Sendable, Codable, CaseIterable {
    /// `ccd` by default: a short list of tools, MCP only context7, compacts at the preset's window.
    case lean
    /// `ccd full`: every tool, MCP server and skill.
    case full

    /// The tools of a lean agent, in `ccd`'s order.
    public static let leanList = [
        "Bash", "Read", "Edit", "Write", "Grep", "Glob", "ToolSearch", "WebFetch", "WebSearch", "Monitor", "NotebookEdit", "TaskStop",
    ]
}

public struct Preset: Sendable, Codable, Equatable, Identifiable {
    /// Stable across renames: the built-ins use the `ccd` persona word (`builder`, `bug`…).
    public var id: String
    public var name: String
    /// The short word typed for it, as in `ccd b1` / `win agente kiwinotes b1`.
    public var shortcut: String
    /// The program that runs the agent. Only `claude` for now.
    public var program: String
    public var model: PresetModel
    public var effort: PresetEffort
    /// Auto-compact window, in tokens (`ccd builder` = 400 000).
    public var contextWindow: Int
    public var tools: PresetTools
    /// Added to the system prompt (`--append-system-prompt`). Empty in every `ccd` persona.
    public var extraInstructions: String
    /// Act without asking for confirmation (`--dangerously-skip-permissions`): the ⚡ badge.
    public var skipPermissions: Bool
    /// The personality it takes in Channels (`lead`, `builder`…), when it joins one.
    public var channelsRole: String?
    /// One of the six that come from `ccd`.
    public var builtIn: Bool

    public init(
        id: String, name: String, shortcut: String, program: String = "claude", model: PresetModel, effort: PresetEffort,
        contextWindow: Int, tools: PresetTools = .lean, extraInstructions: String = "", skipPermissions: Bool,
        channelsRole: String? = nil, builtIn: Bool = false
    ) {
        self.id = id
        self.name = name
        self.shortcut = shortcut
        self.program = program
        self.model = model
        self.effort = effort
        self.contextWindow = contextWindow
        self.tools = tools
        self.extraInstructions = extraInstructions
        self.skipPermissions = skipPermissions
        self.channelsRole = channelsRole
        self.builtIn = builtIn
    }

    /// The limits the editor allows for the window (50k to 1M).
    public static let windowRange = 50_000...1_000_000

    // MARK: - The six from ccd

    /// Same values as `ccd` in `~/.zshrc` (15/11/2026 setup): every persona is lean and runs with
    /// `--dangerously-skip-permissions`.
    public static let builtIns: [Preset] = [
        Preset(
            id: "lead", name: "Lead", shortcut: "lead", model: .opus, effort: .high, contextWindow: 600_000,
            skipPermissions: true, channelsRole: "lead", builtIn: true),
        Preset(
            id: "builder", name: "Builder", shortcut: "b", model: .opus, effort: .high, contextWindow: 400_000,
            skipPermissions: true, channelsRole: "builder", builtIn: true),
        Preset(
            id: "reviewer", name: "Reviewer", shortcut: "rev", model: .opus, effort: .high, contextWindow: 600_000,
            skipPermissions: true, channelsRole: "reviewer", builtIn: true),
        Preset(
            id: "bug", name: "Bug hunter", shortcut: "h", model: .opus, effort: .high, contextWindow: 600_000,
            skipPermissions: true, channelsRole: "bug-hunter", builtIn: true),
        Preset(
            id: "explorer", name: "Explorer", shortcut: "exp", model: .fable, effort: .high, contextWindow: 600_000,
            skipPermissions: true, channelsRole: "explorer", builtIn: true),
        Preset(
            id: "releaser", name: "Releaser", shortcut: "rel", model: .opus, effort: .medium, contextWindow: 300_000,
            skipPermissions: true, channelsRole: "releaser", builtIn: true),
    ]

    /// `ccd` with no persona: what a new preset starts from, but asking before it acts.
    public static func blank(id: String = UUID().uuidString, name: String = "Novo preset") -> Preset {
        Preset(id: id, name: name, shortcut: "", model: .opus, effort: .medium, contextWindow: 200_000, skipPermissions: false)
    }

    /// What's wrong with it, in Portuguese, for the editor. `nil` when it can be saved.
    public var problem: String? {
        if name.trimmingCharacters(in: .whitespaces).isEmpty { return "O preset precisa de um nome." }
        if !shortcut.isEmpty, !Self.isValidShortcut(shortcut) {
            return "O atalho só pode ter letras minúsculas e hífen, sem número no fim (o número é da aba: b1, b2)."
        }
        if program != "claude" { return "Por enquanto o único programa é o claude." }
        if !Self.windowRange.contains(contextWindow) { return "A janela vai de 50k a 1M tokens." }
        return nil
    }

    /// Lowercase letters and hyphens, so `b1`/`rev2` still read as shortcut + number.
    static func isValidShortcut(_ s: String) -> Bool {
        guard let first = s.first, ("a"..."z").contains(first), !s.hasSuffix("-") else { return false }
        return s.allSatisfy { ("a"..."z").contains($0) || $0 == "-" }
    }

    // MARK: - The command

    /// Where the lean agent's MCP list lives, as `ccd` writes it: only context7, read from
    /// `~/.claude.json`, in a fixed file so a resumed session finds it again.
    public static let mcpConfigPath = "$HOME/.claude/ccd-mcp.json"

    /// The `claude` arguments, as `ccd` passes them. `extra` goes last (`--resume ID`, a first message).
    public func arguments(mcpConfig: String = Preset.mcpConfigPath, extra: [String] = []) -> [String] {
        var args: [String] = []
        if tools == .lean {
            args += ["--tools", PresetTools.leanList.joined(separator: ","), "--mcp-config", mcpConfig, "--strict-mcp-config"]
        }
        args += ["--settings", settingsJSON]
        if skipPermissions { args.append("--dangerously-skip-permissions") }
        args += ["--model", model.rawValue, "--effort", effort.rawValue]
        let instructions = extraInstructions.trimmingCharacters(in: .whitespacesAndNewlines)
        if !instructions.isEmpty { args += ["--append-system-prompt", instructions] }
        return args + extra
    }

    /// `{"autoCompactWindow":N,"modelSettings":{"<model>":{"autoCompactWindow":N}}}`, as `ccd` writes it.
    public var settingsJSON: String {
        "{\"autoCompactWindow\":\(contextWindow),\"modelSettings\":{\"\(model.rawValue)\":{\"autoCompactWindow\":\(contextWindow)}}}"
    }

    /// The whole line for a shell (zsh or bash, on the Mac or in the WSL), ready to go over `ssh win`.
    /// A lean agent first refreshes its MCP file from `~/.claude.json`, like `ccd` does; if that fails,
    /// `claude` still starts with the file from last time.
    public func shellCommand(extra: [String] = []) -> String {
        // The MCP path goes in double quotes, so "$HOME" is each computer's own home.
        let mcp = "\"\(Self.mcpConfigPath)\""
        let args = arguments(extra: extra)
        let words = args.indices.map { i in
            i > 0 && args[i - 1] == "--mcp-config" && i < args.count - extra.count ? mcp : Self.shellQuote(args[i])
        }
        let claude = ([program] + words).joined(separator: " ")
        guard tools == .lean else { return claude }
        let refresh = "( umask 077; jq -c '{mcpServers:{context7:.mcpServers.context7}}' ~/.claude.json > \(mcp).tmp && mv \(mcp).tmp \(mcp) )"
        return "\(refresh); \(claude)"
    }

    /// Single quotes, except for words that need none.
    public static func shellQuote(_ word: String) -> String {
        let safe = CharacterSet(charactersIn: "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_./,=:@%+")
        if !word.isEmpty, word.unicodeScalars.allSatisfy({ safe.contains($0) }) { return word }
        return "'" + word.replacingOccurrences(of: "'", with: "'\\''") + "'"
    }
}

// MARK: - Store

/// The presets on the Mac: `~/Library/Application Support/KiwiBridge/presets.json`. Without the
/// file, the six from `ccd`. An edited built-in stays edited; one this version adds shows up too.
public struct PresetStore: Sendable {
    public let url: URL

    public init(url: URL = PresetStore.defaultURL) { self.url = url }

    public static var defaultURL: URL {
        URL.applicationSupportDirectory.appending(path: "KiwiBridge/presets.json")
    }

    struct File: Codable {
        var version: Int
        var presets: [Preset]
    }

    public enum StoreError: Error, Equatable, CustomStringConvertible {
        case invalid(String)
        case duplicateShortcut(String)
        case notFound(String)
        case builtInCannotBeDeleted(String)
        case unreadable(String)
        case unwritable(String)

        public var description: String {
            switch self {
            case .invalid(let why): why
            case .duplicateShortcut(let s): "O atalho \"\(s)\" já é de outro preset."
            case .notFound(let id): "Não achei o preset \(id)."
            case .builtInCannotBeDeleted(let name): "O \(name) vem do ccd e não pode ser apagado; dá pra voltar aos valores dele."
            case .unreadable(let why): "Não consegui ler os presets: \(why)"
            case .unwritable(let why): "Não consegui gravar os presets: \(why)"
            }
        }
    }

    /// Built-ins first, in `ccd`'s order, then the ones created here, in the order they were made.
    public func load() throws(StoreError) -> [Preset] {
        guard FileManager.default.fileExists(atPath: url.path) else { return Preset.builtIns }
        let saved: [Preset]
        do {
            saved = try JSONDecoder().decode(File.self, from: Data(contentsOf: url)).presets
        } catch {
            throw .unreadable(error.localizedDescription)
        }
        let builtIns = Preset.builtIns.map { builtIn in
            saved.first { $0.id == builtIn.id }.map {
                var p = $0; p.builtIn = true; return p
            } ?? builtIn
        }
        let created = saved.filter { p in !Preset.builtIns.contains { $0.id == p.id } }.map {
            var p = $0; p.builtIn = false; return p
        }
        return builtIns + created
    }

    /// Saves an edited or new preset (by `id`).
    @discardableResult
    public func save(_ preset: Preset) throws(StoreError) -> [Preset] {
        if let problem = preset.problem { throw .invalid(problem) }
        var all = try load()
        if !preset.shortcut.isEmpty, all.contains(where: { $0.id != preset.id && $0.shortcut == preset.shortcut }) {
            throw .duplicateShortcut(preset.shortcut)
        }
        if let i = all.firstIndex(where: { $0.id == preset.id }) {
            var kept = preset
            kept.builtIn = all[i].builtIn
            all[i] = kept
        } else {
            var created = preset
            created.builtIn = false
            all.append(created)
        }
        try write(all)
        return all
    }

    /// A new preset from `ccd`'s defaults, asking before it acts. Returns it, already saved.
    public func create(name: String = "Novo preset") throws(StoreError) -> Preset {
        let preset = Preset.blank(name: uniqueName(name, in: try load()))
        try save(preset)
        return preset
    }

    /// A copy under a new name and no shortcut. Like every new preset, it asks before it acts:
    /// the ⚡ is turned on by hand, never inherited.
    public func duplicate(id: String) throws(StoreError) -> Preset {
        let all = try load()
        guard let original = all.first(where: { $0.id == id }) else { throw .notFound(id) }
        var copy = original
        copy.id = UUID().uuidString
        copy.name = uniqueName("\(original.name) (cópia)", in: all)
        copy.shortcut = ""
        copy.skipPermissions = false
        copy.builtIn = false
        try save(copy)
        return copy
    }

    /// Puts a built-in back to `ccd`'s values.
    @discardableResult
    public func reset(id: String) throws(StoreError) -> [Preset] {
        guard let original = Preset.builtIns.first(where: { $0.id == id }) else { throw .notFound(id) }
        return try save(original)
    }

    @discardableResult
    public func delete(id: String) throws(StoreError) -> [Preset] {
        var all = try load()
        guard let i = all.firstIndex(where: { $0.id == id }) else { throw .notFound(id) }
        if all[i].builtIn { throw .builtInCannotBeDeleted(all[i].name) }
        all.remove(at: i)
        try write(all)
        return all
    }

    func uniqueName(_ name: String, in all: [Preset]) -> String {
        guard all.contains(where: { $0.name == name }) else { return name }
        var n = 2
        while all.contains(where: { $0.name == "\(name) \(n)" }) { n += 1 }
        return "\(name) \(n)"
    }

    private func write(_ presets: [Preset]) throws(StoreError) {
        do {
            try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
            let encoder = JSONEncoder()
            encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
            try encoder.encode(File(version: 1, presets: presets)).write(to: url, options: .atomic)
        } catch {
            throw .unwritable(error.localizedDescription)
        }
    }
}
