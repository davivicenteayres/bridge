import Foundation

public struct NewSession: Sendable, Equatable {
    public var device: SessionDevice
    public var preset: Preset
    public var folder: String
    public var name: String
    public var invite: String

    public init(device: SessionDevice, preset: Preset, folder: String, name: String, invite: String) {
        self.device = device
        self.preset = preset
        self.folder = folder
        self.name = name
        self.invite = invite
    }
}

public enum SessionLaunch {
    public enum Refusal: Error, Sendable, Equatable, CustomStringConvertible {
        case noFolder
        case noInvite
        case listUnread(String)
        case nameTaken(String)

        public var description: String {
            switch self {
            case .noFolder: "Escolha a pasta do projeto."
            case .noInvite: "Cole o convite do canal: ele é a primeira coisa que a sessão lê."
            case .listUnread(let why): "Não consegui conferir as sessões que já rodam nesse computador, então não abri nada: \(why)"
            case .nameTaken(let name): "Já existe uma sessão rodando com o nome \(name) nesse computador. Escolha outro nome."
            }
        }
    }

    public static func suggestName(preset: Preset, folder: String, taken: [String]) -> String {
        let last = folder.split(whereSeparator: { $0 == "/" || $0 == "\\" }).last.map(String.init) ?? ""
        let base = clean("\(preset.shortcut)-\(last)")
        let used = Set(taken.map { $0.lowercased() })
        guard used.contains(base.lowercased()) else { return base }
        var n = 2
        while used.contains("\(base)-\(n)".lowercased()) { n += 1 }
        return "\(base)-\(n)"
    }

    static func clean(_ text: String) -> String {
        let allowed = CharacterSet(charactersIn: "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789.-_")
        let kept = String(text.unicodeScalars.map { allowed.contains($0) ? Character($0) : "-" })
        let trimmed = kept.drop { !($0.isLetter || $0.isNumber) }
        let short = String(trimmed.prefix(48))
        return short.isEmpty ? "sessao" : short
    }

    public static func liveNames(in sessions: [BackgroundSession]) -> [String] {
        sessions.filter { $0.kind == .background && $0.isAlive }.compactMap(\.name)
    }

    public static func request(_ new: NewSession, among list: BackgroundSessionList, mcpConfig: String?) -> Result<SessionStart, Refusal> {
        let sessions = list.sessions
        let folder = new.folder.trimmingCharacters(in: .whitespaces)
        let invite = new.invite.trimmingCharacters(in: .whitespacesAndNewlines)
        let name = new.name.trimmingCharacters(in: .whitespaces)
        guard !folder.isEmpty else { return .failure(.noFolder) }
        guard !invite.isEmpty else { return .failure(.noInvite) }
        if let problem = list.problem { return .failure(.listUnread(problem)) }
        if liveNames(in: sessions).contains(where: { $0.lowercased() == name.lowercased() }) { return .failure(.nameTaken(name)) }
        return .success(SessionStart(name: name, folder: folder, prompt: invite, options: options(for: new.preset, mcpConfig: mcpConfig)))
    }

    public static func options(for preset: Preset, mcpConfig: String?) -> [String] {
        guard preset.tools == .lean, mcpConfig == nil else { return preset.arguments(mcpConfig: mcpConfig ?? Preset.mcpConfigPath) }
        return preset.arguments().filter { $0 != "--mcp-config" && $0 != Preset.mcpConfigPath }
    }

    public static func needsTrust(_ error: SessionError) -> Bool {
        guard case .failed(let why) = error else { return false }
        return why.localizedCaseInsensitiveContains("not trusted")
    }

    public static func trustCommand(device: SessionDevice, folder: String) -> String {
        switch device {
        case .mac: "cd -- \(Preset.shellQuote(folder)) && claude"
        case .windows: "Set-Location -LiteralPath '\(folder.replacingOccurrences(of: "'", with: "''"))'; claude"
        }
    }

    public static func trustScript(claudePath: String, folder: String) -> String? {
        guard folder.hasPrefix("/"), !folder.unicodeScalars.contains(where: { CharacterSet.controlCharacters.contains($0) }) else { return nil }
        let quote = { (text: String) in "'" + text.replacingOccurrences(of: "'", with: "'\\''") + "'" }
        return "#!/bin/zsh\ncd -- \(quote(folder)) && exec \(quote(claudePath))\n"
    }

    public static func writeTrust(claudePath: String, folder: String, in directory: URL = SessionAttach.defaultFolder) -> Result<URL, SessionAttach.Failure> {
        guard let script = trustScript(claudePath: claudePath, folder: folder) else { return .failure(.notASession) }
        return SessionAttach.save(script, as: "confiar.command", in: directory)
    }
}
