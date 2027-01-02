import Foundation

extension StartedSession {
    public func notOpened(name: String, there: String) -> String? {
        switch seen {
        case .running: nil
        case .notYet: Words.AfterOpening.notYet(name: name, there: there)
        case .failed: Words.AfterOpening.failed(name: name, there: there)
        case .unseen: Words.AfterOpening.unseen(name: name, there: there)
        }
    }
}

public struct NewSession: Sendable, Equatable {
    public var device: SessionDevice
    public var preset: Preset
    public var folder: String
    public var name: String
    public var message: String

    public init(device: SessionDevice, preset: Preset, folder: String, name: String, message: String) {
        self.device = device
        self.preset = preset
        self.folder = folder
        self.name = name
        self.message = message
    }
}

public enum SessionLaunch {
    public enum Refusal: Error, Sendable, Equatable, CustomStringConvertible {
        case noFolder
        case badMessage(String)
        case listUnread(String)
        case nameTaken(String)
        case modelGone(String)

        public var description: String {
            switch self {
            case .noFolder: Words.NewAgent.noFolder
            case .badMessage(let why): why
            case .listUnread(let why): Words.OpeningRefused.listUnread(why: why)
            case .nameTaken(let name): Words.OpeningRefused.nameTaken(name: name)
            case .modelGone(let why): why
            }
        }
    }

    public static func suggestName(preset: Preset, taken: [String]) -> String {
        let base = clean(preset.shortcut)
        let used = Set(taken.map { $0.lowercased() })
        var n = 1
        while used.contains("\(base)-\(n)".lowercased()) { n += 1 }
        return "\(base)-\(n)"
    }

    static func clean(_ text: String) -> String {
        let allowed = CharacterSet(charactersIn: "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789.-_")
        let kept = String(text.unicodeScalars.map { allowed.contains($0) ? Character($0) : "-" })
        let trimmed = kept.drop { !($0.isLetter || $0.isNumber) }
        let short = String(trimmed.prefix(48))
        return short.isEmpty ? Words.OpeningRefused.nameless : short
    }

    public static func liveNames(in sessions: [BackgroundSession]) -> [String] {
        sessions.filter { $0.kind == .background && $0.isAlive }.compactMap(\.name)
    }

    public static func usedNames(in sessions: [BackgroundSession]) -> [String] {
        sessions.filter { $0.kind == .background && ($0.isAlive || $0.isAsleep) }.compactMap(\.name)
    }

    public static func request(_ new: NewSession, among list: BackgroundSessionList, mcpConfig: String?, models: ModelList)
        -> Result<SessionStart, Refusal>
    {
        let sessions = list.sessions
        let folder = new.folder.trimmingCharacters(in: .whitespaces)
        let blank = new.message.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        let name = new.name.trimmingCharacters(in: .whitespaces)
        guard !folder.isEmpty else { return .failure(.noFolder) }
        if !blank, let problem = Elo.messageProblem(new.message) { return .failure(.badMessage(problem)) }
        if let problem = list.problem { return .failure(.listUnread(problem)) }
        if liveNames(in: sessions).contains(where: { $0.lowercased() == name.lowercased() }) { return .failure(.nameTaken(name)) }
        let models = models.opening(on: new.device)
        if let problem = models.problem(new.preset.model) { return .failure(.modelGone(problem)) }
        let options = options(for: new.preset, mcpConfig: mcpConfig, models: models, on: new.device)
        return .success(SessionStart(name: name, folder: folder, prompt: blank ? nil : new.message, options: options))
    }

    public static func options(for preset: Preset, mcpConfig: String?, models: ModelList, on device: SessionDevice) -> [String] {
        guard preset.tools == .lean, mcpConfig == nil else {
            return preset.arguments(models: models, mcpConfig: mcpConfig ?? Preset.mcpConfigPath, on: device)
        }
        return preset.arguments(models: models, on: device).filter { $0 != "--mcp-config" && $0 != Preset.mcpConfigPath }
    }

    public enum PersonStep: Sendable, Hashable, CaseIterable {
        case trustFolder
        case acceptBypass

        var claudeArguments: [String] {
            switch self {
            case .trustFolder: []
            case .acceptBypass: ["--dangerously-skip-permissions"]
            }
        }

        var yesText: String {
            switch self {
            case .trustFolder: "Yes, I trust"
            case .acceptBypass: "Yes, I accept"
            }
        }

        public func acceptWhy(on device: SessionDevice) -> String {
            switch self {
            case .trustFolder:
                Words.ClaudeAsks.trustWhy(there: device.label)
            case .acceptBypass:
                Words.ClaudeAsks.bypassWhy(there: device.label)
            }
        }

        public var acceptButton: String {
            switch self {
            case .trustFolder: Words.ClaudeAsks.trustButton
            case .acceptBypass: Words.ClaudeAsks.bypassButton
            }
        }

        public func acceptFailed(on device: SessionDevice) -> String {
            switch self {
            case .trustFolder: Words.ClaudeAsks.trustFailed(there: device.label)
            case .acceptBypass: Words.ClaudeAsks.bypassFailed(there: device.label)
            }
        }

        var fileName: String {
            switch self {
            case .trustFolder: "confiar.command"
            case .acceptBypass: "aceitar.command"
            }
        }

        public func why(on device: SessionDevice) -> String {
            switch self {
            case .trustFolder:
                Words.ClaudeAsks.trustByHand(there: device.label)
            case .acceptBypass:
                Words.ClaudeAsks.bypassByHand(there: device.label)
            }
        }

        public func button(on device: SessionDevice) -> String {
            switch device {
            case .mac: Words.NewAgentOnMac.openTerminal
            case .windows: Words.NewAgentOnMac.copyForWindows
            }
        }

        public func copied() -> String {
            switch self {
            case .trustFolder: Words.NewAgentOnMac.trustCopied
            case .acceptBypass:
                Words.NewAgentOnMac.bypassCopied
            }
        }

        public func opened() -> String {
            switch self {
            case .trustFolder: Words.NewAgentOnMac.trustOpened
            case .acceptBypass:
                Words.NewAgentOnMac.bypassOpened
            }
        }
    }

    public static func personStep(for error: SessionError) -> PersonStep? {
        if needsBypassAccept(error) { return .acceptBypass }
        return needsTrust(error) ? .trustFolder : nil
    }

    public static func needsTrust(_ error: SessionError) -> Bool {
        guard case .failed(let why) = error, !isHomeFolder(error) else { return false }
        return why.localizedCaseInsensitiveContains("not trusted")
    }

    public static func isHomeFolder(_ error: SessionError) -> Bool {
        guard case .failed(let why) = error else { return false }
        return why.localizedCaseInsensitiveContains("home directory")
    }

    public static func homeFolder(on device: SessionDevice) -> String {
        Words.ClaudeAsks.homeFolder(there: device.label)
    }

    public static func explain(_ error: SessionError, on device: SessionDevice) -> String {
        isHomeFolder(error) ? homeFolder(on: device) : error.description
    }

    public static func needsBypassAccept(_ error: SessionError) -> Bool {
        guard case .failed(let why) = error, why.localizedCaseInsensitiveContains("disclaimer") else { return false }
        return why.localizedCaseInsensitiveContains("bypassPermissions") || why.localizedCaseInsensitiveContains("skip-permissions")
    }

    public static func command(for step: PersonStep, device: SessionDevice, folder: String) -> String? {
        guard !folder.isEmpty, !folder.unicodeScalars.contains(where: { CharacterSet.controlCharacters.contains($0) }) else { return nil }
        let claude = (["claude"] + step.claudeArguments).joined(separator: " ")
        switch device {
        case .mac: return "cd -- \(Preset.shellQuote(folder)) && \(claude)"
        case .windows: return "Set-Location -LiteralPath \(PowerShell.singleQuoted(folder)); \(claude)"
        }
    }

    public static var badFolder: String { Words.NewAgentOnMac.badFolder }

    public static func script(for step: PersonStep, claudePath: String, folder: String) -> String? {
        guard folder.hasPrefix("/"), !folder.unicodeScalars.contains(where: { CharacterSet.controlCharacters.contains($0) }) else { return nil }
        let claude = ([Preset.singleQuoted(claudePath)] + step.claudeArguments).joined(separator: " ")
        return "#!/bin/zsh\ncd -- \(Preset.singleQuoted(folder)) && exec \(claude)\n"
    }

    public static func write(
        _ step: PersonStep, claudePath: String, folder: String, in directory: URL = SessionAttach.defaultFolder
    ) -> Result<URL, SessionAttach.Failure> {
        guard let script = script(for: step, claudePath: claudePath, folder: folder) else { return .failure(.notASession) }
        return SessionAttach.save(script, as: step.fileName, in: directory)
    }
}
