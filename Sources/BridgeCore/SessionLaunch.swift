import Foundation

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
            case .noFolder: "Escolha uma pasta."
            case .badMessage(let why): why
            case .listUnread(let why): "Não consegui conferir os agentes que já rodam nesse computador, então não abri nada: \(why)"
            case .nameTaken(let name): "Já existe um agente rodando com o nome \(name) nesse computador. Escolha outro nome."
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
        return short.isEmpty ? "agente" : short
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
                "O Claude Code ainda não conhece essa pasta no \(device.label). Confiar libera, sem perguntar de novo, as permissões e os comandos que a própria pasta traz (em .claude e .mcp.json). Só confie em pasta sua ou de quem você conhece."
            case .acceptBypass:
                "Esse preset age sem pedir confirmação (⚡), e o Claude Code do \(device.label) ainda não teve o aviso desse modo aceito. Aceitar vale pra todos os agentes sem confirmação desse computador: eles rodam comandos e mexem em arquivos sem perguntar. Se não quiser, escolha um preset sem o ⚡."
            }
        }

        public var acceptButton: String {
            switch self {
            case .trustFolder: "Confiar na pasta e abrir"
            case .acceptBypass: "Aceitar o modo sem confirmação e abrir"
            }
        }

        public func acceptFailed(on device: SessionDevice) -> String {
            switch self {
            case .trustFolder: "A Bridge tentou aceitar a pasta por você no \(device.label) e não conseguiu."
            case .acceptBypass: "A Bridge tentou aceitar o aviso por você no \(device.label) e não conseguiu."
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
                "O Claude Code ainda não conhece essa pasta no \(device.label). Ele só abre em segundo plano depois que você aceitar a pasta uma vez."
            case .acceptBypass:
                "Esse preset age sem pedir confirmação (⚡), e o Claude Code do \(device.label) só abre assim em segundo plano depois que você aceitar o aviso dele uma vez, no terminal. Aceitar vale pra todos os agentes sem confirmação desse computador: eles rodam comandos e mexem em arquivos sem perguntar. Se não quiser, escolha um preset sem o ⚡."
            }
        }

        public func button(on device: SessionDevice) -> String {
            switch device {
            case .mac: "Abrir no terminal pra aceitar"
            case .windows: "Copiar o comando pra colar no PowerShell do Windows"
            }
        }

        public func copied() -> String {
            switch self {
            case .trustFolder: "Copiei o comando. Cole no PowerShell do Windows, aceite a pasta no Claude Code e volte aqui pra abrir o agente."
            case .acceptBypass:
                "Copiei o comando. Cole no PowerShell do Windows, aceite o aviso do Claude Code (e a pasta, se ele perguntar), saia com /exit e volte aqui pra abrir o agente."
            }
        }

        public func opened() -> String {
            switch self {
            case .trustFolder: "Abri o Claude Code nessa pasta no terminal. Aceite a pasta lá, feche a janela e volte aqui pra abrir o agente."
            case .acceptBypass:
                "Abri o Claude Code no terminal. Aceite o aviso lá (e a pasta, se ele perguntar), saia com /exit e volte aqui pra abrir o agente."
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
        "O Claude Code não guarda confiança pra pasta pessoal do \(device.label), então não abre agente em segundo plano nela. Escolha a pasta de um projeto."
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

    public static let badFolder = "Essa pasta tem um caractere que a Bridge não põe num comando. Confira o caminho."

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
