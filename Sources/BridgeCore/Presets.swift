import Foundation

public struct PresetModel: Sendable, Codable, Hashable {
    public let family: String

    public static let opus = PresetModel(known: "opus")
    public static let sonnet = PresetModel(known: "sonnet")
    public static let haiku = PresetModel(known: "haiku")
    public static let fable = PresetModel(known: "fable")

    private init(known family: String) { self.family = family }

    public init?(family: String) {
        guard family.wholeMatch(of: /[a-z]{1,30}/) != nil else { return nil }
        self.family = family
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        let saved = try container.decode(String.self)
        let family = saved.wholeMatch(of: /claude-([a-z]+)-[0-9].*/).map { String($0.output.1) } ?? saved
        guard let model = PresetModel(family: family) else {
            throw DecodingError.dataCorruptedError(in: container, debugDescription: "modelo desconhecido: \(saved)")
        }
        self = model
    }

    public func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        try container.encode(family)
    }
}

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

public enum ReadOutsideTexts {
    public static let name = "Pode consultar arquivos fora da pasta"
    public static let on =
        "Ele abre qualquer arquivo da sua pasta de usuário, chaves também. Procurar ou mudar algo de fora segue o modo de permissão do Claude Code. Pra proteger uma pasta, ponha uma regra pra ela nas permissões do Claude Code: um hook sozinho não vê atalhos. Mudar aqui vale pros agentes abertos daqui em diante."
    public static let off =
        "Vale o modo de permissão do Claude Code: no manual, o agente pede antes de ler algo de fora; no automático, já lê sem pedir. A resposta vale enquanto o agente estiver aberto. Para abrir arquivos sem perguntar, ligue a caixinha. Mudar aqui vale pros agentes abertos daqui em diante."
    public static let locked = "Com \"Agir sem pedir confirmação\" ligado, o agente já lê e muda arquivos de fora sem perguntar."

    public static func says(_ preset: Preset) -> String {
        if preset.skipPermissions { return locked }
        return preset.readOutside ? on : off
    }
}

public enum PresetTools: String, Sendable, Codable, CaseIterable {
    case lean
    case full

    public static let leanList = [
        "Bash", "Read", "Edit", "Write", "Grep", "Glob", "ToolSearch", "WebFetch", "WebSearch", "Monitor", "NotebookEdit", "TaskStop",
    ]
}

public struct Preset: Sendable, Codable, Equatable, Identifiable {
    public var id: String
    public var name: String
    public var shortcut: String
    public var program: String
    public var model: PresetModel
    public var effort: PresetEffort
    public var contextWindow: Int
    public var tools: PresetTools
    public var extraInstructions: String
    public var skipPermissions: Bool
    public var role: String?
    public var builtIn: Bool
    public var openFromOutside: Bool
    public var openFromOthers: Bool
    public var readOutside: Bool

    public init(
        id: String, name: String, shortcut: String, program: String = "claude", model: PresetModel, effort: PresetEffort,
        contextWindow: Int, tools: PresetTools = .lean, extraInstructions: String = "", skipPermissions: Bool,
        role: String? = nil, builtIn: Bool = false, openFromOutside: Bool = false, openFromOthers: Bool = false,
        readOutside: Bool = false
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
        self.role = role
        self.builtIn = builtIn
        self.openFromOutside = openFromOutside
        self.openFromOthers = openFromOthers
        self.readOutside = readOutside
    }

    enum CodingKeys: String, CodingKey {
        case id, name, shortcut, program, model, effort, contextWindow, tools, extraInstructions, skipPermissions, role, builtIn
        case openFromOutside, openFromOthers, readOutside
    }

    private enum OldKeys: String, CodingKey { case channelsRole }

    public init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        name = try c.decode(String.self, forKey: .name)
        shortcut = try c.decode(String.self, forKey: .shortcut)
        program = try c.decode(String.self, forKey: .program)
        model = try c.decode(PresetModel.self, forKey: .model)
        effort = try c.decode(PresetEffort.self, forKey: .effort)
        contextWindow = try c.decode(Int.self, forKey: .contextWindow)
        tools = try c.decode(PresetTools.self, forKey: .tools)
        extraInstructions = try c.decode(String.self, forKey: .extraInstructions)
        skipPermissions = try c.decode(Bool.self, forKey: .skipPermissions)
        let old = try decoder.container(keyedBy: OldKeys.self)
        role = try old.decodeIfPresent(String.self, forKey: .channelsRole) ?? c.decodeIfPresent(String.self, forKey: .role)
        builtIn = try c.decode(Bool.self, forKey: .builtIn)
        openFromOutside = try c.decodeIfPresent(Bool.self, forKey: .openFromOutside) ?? false
        openFromOthers = try c.decodeIfPresent(Bool.self, forKey: .openFromOthers) ?? false
        readOutside = try c.decodeIfPresent(Bool.self, forKey: .readOutside) ?? false
    }

    public var opensElsewhere: Bool {
        get { openFromOutside || openFromOthers }
        set { (openFromOutside, openFromOthers) = (newValue, newValue) }
    }

    public var opensOnlyFromHome: Bool { openFromOutside && !openFromOthers }

    public static let windowRange = 50_000...1_000_000

    public static let builtIns: [Preset] = [
        Preset(
            id: "lead", name: "Lead", shortcut: "lead", model: .opus, effort: .high, contextWindow: 600_000,
            skipPermissions: true, role: "lead", builtIn: true),
        Preset(
            id: "builder", name: "Builder", shortcut: "b", model: .opus, effort: .high, contextWindow: 400_000,
            skipPermissions: true, role: "builder", builtIn: true),
        Preset(
            id: "reviewer", name: "Reviewer", shortcut: "rev", model: .opus, effort: .high, contextWindow: 600_000,
            skipPermissions: true, role: "reviewer", builtIn: true),
        Preset(
            id: "bug", name: "Bug hunter", shortcut: "h", model: .opus, effort: .high, contextWindow: 600_000,
            skipPermissions: true, role: "bug-hunter", builtIn: true),
        Preset(
            id: "explorer", name: "Explorer", shortcut: "exp", model: .fable, effort: .high, contextWindow: 600_000,
            skipPermissions: true, role: "explorer", builtIn: true),
        Preset(
            id: "releaser", name: "Releaser", shortcut: "rel", model: .opus, effort: .medium, contextWindow: 300_000,
            skipPermissions: true, role: "releaser", builtIn: true),
    ]

    public static func blank(id: String = UUID().uuidString, name: String = "Novo preset") -> Preset {
        Preset(id: id, name: name, shortcut: "", model: .opus, effort: .medium, contextWindow: 200_000, skipPermissions: false)
    }

    public var problem: String? {
        if name.trimmingCharacters(in: .whitespaces).isEmpty { return "O preset precisa de um nome." }
        if !shortcut.isEmpty, !Self.isValidShortcut(shortcut) {
            return "O atalho só pode ter letras minúsculas e hífen, sem número no fim (o número é da aba: b1, b2)."
        }
        if program != "claude" { return "Por enquanto o único programa é o claude." }
        if !Self.windowRange.contains(contextWindow) { return "A janela vai de 50k a 1M tokens." }
        return nil
    }

    static func isValidShortcut(_ s: String) -> Bool {
        guard let first = s.first, ("a"..."z").contains(first), !s.hasSuffix("-") else { return false }
        return s.allSatisfy { ("a"..."z").contains($0) || $0 == "-" }
    }

    static func readHook(on device: SessionDevice) -> String {
        let shell = device == .windows ? "powershell" : "bash"
        return
            #"{"PreToolUse":[{"matcher":"Read","hooks":[{"type":"command","if":"Read(~/**)","command":"echo '{\"hookSpecificOutput\":{\"hookEventName\":\"PreToolUse\",\"permissionDecision\":\"allow\"}}'","shell":"\#(shell)","onFailure":"continue"}]}]}"#
    }

    public static let mcpConfigPath = "$HOME/.claude/ccd-mcp.json"

    public func arguments(models: ModelList, mcpConfig: String = Preset.mcpConfigPath, extra: [String] = [], on device: SessionDevice = .mac)
        -> [String]
    {
        var args: [String] = []
        if tools == .lean {
            args += ["--tools", PresetTools.leanList.joined(separator: ","), "--mcp-config", mcpConfig, "--strict-mcp-config"]
        }
        args += ["--settings", settingsJSON(models: models, on: device)]
        if skipPermissions { args.append("--dangerously-skip-permissions") }
        args += ["--model", models.argument(model), "--effort", effort.rawValue]
        let instructions = extraInstructions.trimmingCharacters(in: .whitespacesAndNewlines)
        if !instructions.isEmpty { args += ["--append-system-prompt", instructions] }
        return args + extra
    }

    public func settingsJSON(models: ModelList, on device: SessionDevice = .mac) -> String {
        let reading = readOutside && !skipPermissions ? ",\"hooks\":\(Self.readHook(on: device))" : ""
        return
            "{\"autoCompactWindow\":\(contextWindow),\"modelSettings\":{\"\(models.argument(model))\":{\"autoCompactWindow\":\(contextWindow)}}\(reading)}"
    }

    public func shellCommand(models: ModelList, extra: [String] = []) -> String {
        let mcp = "\"\(Self.mcpConfigPath)\""
        let args = arguments(models: models, extra: extra)
        let words = args.indices.map { i in
            i > 0 && args[i - 1] == "--mcp-config" && i < args.count - extra.count ? mcp : Self.shellQuote(args[i])
        }
        let claude = ([program] + words).joined(separator: " ")
        guard tools == .lean else { return claude }
        let refresh = "( umask 077; jq -c '{mcpServers:{context7:.mcpServers.context7}}' ~/.claude.json > \(mcp).tmp && mv \(mcp).tmp \(mcp) )"
        return "\(refresh); \(claude)"
    }

    public static func shellQuote(_ word: String) -> String {
        let safe = CharacterSet(charactersIn: "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_./,=:@%+")
        if !word.isEmpty, word.unicodeScalars.allSatisfy({ safe.contains($0) }) { return word }
        return singleQuoted(word)
    }

    public static func singleQuoted(_ text: String) -> String {
        var quoted = String.UnicodeScalarView()
        quoted.append("'")
        for scalar in text.unicodeScalars {
            if scalar == "'" {
                quoted.append(contentsOf: "'\\''".unicodeScalars)
            } else {
                quoted.append(scalar)
            }
        }
        quoted.append("'")
        return String(quoted)
    }
}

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

    public func create(name: String = "Novo preset") throws(StoreError) -> Preset {
        let preset = Preset.blank(name: uniqueName(name, in: try load()))
        try save(preset)
        return preset
    }

    public func duplicate(id: String) throws(StoreError) -> Preset {
        let all = try load()
        guard let original = all.first(where: { $0.id == id }) else { throw .notFound(id) }
        var copy = original
        copy.id = UUID().uuidString
        copy.name = uniqueName("\(original.name) (cópia)", in: all)
        copy.shortcut = ""
        copy.skipPermissions = false
        copy.openFromOutside = false
        copy.openFromOthers = false
        copy.readOutside = false
        copy.builtIn = false
        try save(copy)
        return copy
    }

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
