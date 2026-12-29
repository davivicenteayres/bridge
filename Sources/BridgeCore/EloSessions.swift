import Foundation

public enum EloSessionTexts {
    public static let presetSwitch = "Pode abrir pelo Windows"
    public static let presetOn =
        "A Bridge do Windows pode abrir um agente com este preset neste Mac, numa das Pastas dos projetos, depois do seu Windows Hello."
    public static let presetOff = "Só abre por aqui. Ligado, a Bridge do Windows também abre, depois do seu Windows Hello."
}

public protocol EloSessions: Sendable {
    func presets() async -> [Preset]
    func check(_ command: Elo.Command) async -> Result<Elo.Checked, Elo.Failure>
    func run(_ command: Elo.Command, approved: Elo.Checked) async -> Result<EloOut.SessionDone, Elo.Failure>
}

extension EloOut {
    public struct Preset: Sendable, Equatable, Encodable {
        public var id: String
        public var name: String
        public var shortcut: String
        public var model: String
        public var effort: String
        public var skipPermissions: Bool
        public var channelsRole: String?
        public var openFromOutside: Bool

        public init(_ preset: BridgeCore.Preset, models: ModelList = ClaudeModels.shared.list) {
            id = preset.id
            name = preset.name
            shortcut = preset.shortcut
            model = models.argument(preset.model)
            effort = preset.effort.rawValue
            skipPermissions = preset.skipPermissions
            channelsRole = preset.channelsRole
            openFromOutside = preset.openFromOutside
        }
    }

    public struct Presets: Sendable, Equatable, Encodable {
        public var presets: [Preset]
    }

    public struct SessionDone: Sendable, Equatable, Encodable {
        public var shortID: String?
        public var name: String?
        public var note: String?

        public init(shortID: String?, name: String?, note: String? = nil) {
            self.shortID = shortID
            self.name = name
            self.note = note
        }
    }
}

public struct EloSessionFacts: Sendable {
    public var presets: [Preset]
    public var projects: [String: String]
    public var sessions: BackgroundSessionList

    public init(
        presets: [Preset], projects: [String: String], sessions: BackgroundSessionList
    ) {
        self.presets = presets
        self.projects = projects
        self.sessions = sessions
    }
}

public enum EloSessionRules {
    public struct Planned: Sendable, Equatable {
        public var new: NewSession
        public var checked: Elo.Checked
    }

    static let unknownPreset = Elo.Failure(.notFound, "Esse preset não existe neste Mac.")
    static let presetClosed = Elo.Failure(.notAllowed, "Esse preset não pode ser aberto pelo Windows.")
    static let projectOutside = Elo.Failure(.notAllowed, "Esse projeto não está nas Pastas dos projetos do Mac.")
    static let noSession = Elo.Failure(.notFound, "Esse agente não está na lista do Mac.")
    static let notBackground = Elo.Failure(.notAllowed, "Pelo Windows só dá pra parar um agente em segundo plano.")
    public static let needsPerson = Elo.Failure(.needsPerson, "Esse agente precisa de você no Mac pra aceitar o aviso.")

    static let listUnread = Elo.Failure(.failed, "Não consegui conferir os agentes que já rodam no Mac, então não abri nada.")

    static func nameTaken(_ name: String) -> Elo.Failure {
        Elo.Failure(.notAllowed, "Já existe um agente rodando com o nome \(name) no Mac.")
    }

    public static let chosenName = "mac.name"

    public static func approvedStart(_ start: Elo.Start, approved: Elo.Checked) -> Elo.Start {
        guard start.name == nil, let chosen = approved.signed.first(where: { $0.name == chosenName }) else { return start }
        var named = start
        named.name = chosen.value
        return named
    }

    static func shown(_ text: String) -> String {
        String(String.UnicodeScalarView(text.unicodeScalars.map { CharacterSet.controlCharacters.contains($0) ? " " : $0 }))
    }

    public static func start(_ start: Elo.Start, facts: EloSessionFacts) -> Result<Planned, Elo.Failure> {
        guard let preset = facts.presets.first(where: { $0.id == start.preset }) else { return .failure(unknownPreset) }
        guard preset.openFromOutside else { return .failure(presetClosed) }
        guard let folder = facts.projects[start.project], Elo.isFolder(folder) else { return .failure(projectOutside) }
        if facts.sessions.problem != nil { return .failure(listUnread) }
        let taken = SessionLaunch.liveNames(in: facts.sessions.sessions)
        let name = start.name ?? SessionLaunch.suggestName(preset: preset, folder: folder, taken: taken)
        if taken.contains(where: { $0.lowercased() == name.lowercased() }) { return .failure(nameTaken(name)) }
        let summary = [
            "Abrir um agente no Mac",
            "Preset: \(shown(preset.name))" + (preset.skipPermissions ? " (age sem pedir confirmação)" : ""),
            "Pasta do projeto: \(shown(start.project))",
            "Nome: \(name)",
            start.message.map { "Com mensagem inicial, de \($0.unicodeScalars.count) caracteres" } ?? "Sem mensagem inicial: o agente abre e espera",
        ]
        let new = NewSession(device: .mac, preset: preset, folder: folder, name: name, message: start.message ?? "")
        let chosen = start.name == nil ? [Elo.Line(chosenName, name)] : []
        return .success(Planned(new: new, checked: Elo.Checked(summary: summary, signed: chosen, message: start.message)))
    }

    public static func stop(session id: String, facts: EloSessionFacts) -> Result<(BackgroundSession, Elo.Checked), Elo.Failure> {
        guard let session = facts.sessions.sessions.first(where: { $0.sessionID == id }) else {
            if facts.sessions.problem != nil { return .failure(Elo.Failure(.failed, Elo.sessionsUnread)) }
            return .failure(noSession)
        }
        guard SessionEnd.canEnd(session) else { return .failure(notBackground) }
        let verb = session.isAlive ? "Parar o agente" : "Tirar da lista o agente"
        let summary = ["\(verb) \(shown(session.label)) no Mac", "Pasta: \(Elo.folderName(session.cwd))"]
        return .success((session, Elo.Checked(summary: summary)))
    }

    public static func failure(_ refusal: SessionLaunch.Refusal) -> Elo.Failure {
        switch refusal {
        case .nameTaken(let name): nameTaken(name)
        case .listUnread: listUnread
        case .noFolder: Elo.Failure.badArgs
        case .badMessage(let why): Elo.Failure(.badArgs, why)
        case .modelGone(let why): Elo.Failure(.failed, why)
        }
    }

    static let notOpened = Elo.Failure(.failed, "O Claude Code não abriu o agente no Mac.")

    public static func stopNote(_ outcome: SessionEnd.Outcome, session: BackgroundSession) -> String {
        var text =
            switch outcome.state {
            case .removed: "O agente \(session.label) saiu da lista do Mac."
            case .stoppedButListed: "O agente \(session.label) parou, mas continua na lista do Mac."
            case .failed: "Não parei o agente \(session.label) no Mac."
            }
        if let handle = outcome.freedSeat { text += " O assento de @\(handle) ficou livre." }
        if outcome.seatProblem != nil { text += " O assento do Channels ficou segurado: veja na Bridge do Mac." }
        return text
    }

    static func folderGone(_ project: String) -> Elo.Failure {
        Elo.Failure(.failed, "A pasta do projeto \(shown(project)) não existe no Mac.")
    }

    public static func failure(_ error: SessionError, project: String) -> Elo.Failure {
        guard SessionLaunch.personStep(for: error) == nil else { return needsPerson }
        switch error {
        case .folderMissing: return folderGone(project)
        case .claudeMissing: return Elo.Failure(.failed, SessionLaunch.explain(error, on: .mac))
        case .invalid, .unreachable, .stillRunning, .notFound, .timedOut, .failed: return notOpened
        }
    }
}

public struct LiveEloSessions: EloSessions {
    let presetStore: PresetStore
    let folders: ProjectFoldersStore
    let opened: OpenedPresets
    let background: @Sendable () -> BackgroundSessions
    let renewModels: @Sendable () async -> Void

    public init(
        presetStore: PresetStore = PresetStore(), folders: ProjectFoldersStore = ProjectFoldersStore(),
        opened: OpenedPresets = OpenedPresets(),
        background: @escaping @Sendable () -> BackgroundSessions = { BackgroundSessions(device: .mac) },
        renewModels: @escaping @Sendable () async -> Void = {}
    ) {
        self.presetStore = presetStore
        self.folders = folders
        self.opened = opened
        self.background = background
        self.renewModels = renewModels
    }

    public func presets() async -> [Preset] {
        Task { [renewModels] in await renewModels() }
        return (try? presetStore.load()) ?? Preset.builtIns
    }

    func facts() async -> EloSessionFacts {
        EloSessionFacts(
            presets: await presets(), projects: folders.load(), sessions: await background().list())
    }

    public func check(_ command: Elo.Command) async -> Result<Elo.Checked, Elo.Failure> {
        switch command {
        case .sessionStart(let start): EloSessionRules.start(start, facts: await facts()).map(\.checked)
        case .sessionStop(let id): EloSessionRules.stop(session: id, facts: await facts()).map(\.1)
        default: .failure(.notServed)
        }
    }

    public func run(_ command: Elo.Command, approved: Elo.Checked) async -> Result<EloOut.SessionDone, Elo.Failure> {
        let facts = await facts()
        switch command {
        case .sessionStart(let start):
            let planned: EloSessionRules.Planned
            switch EloSessionRules.start(EloSessionRules.approvedStart(start, approved: approved), facts: facts) {
            case .failure(let failure): return .failure(failure)
            case .success(let value): planned = value
            }
            let request: SessionStart
            switch SessionLaunch.request(planned.new, among: facts.sessions, mcpConfig: Self.leanToolsFile(), models: ClaudeModels.shared.list) {
            case .failure(let refusal): return .failure(EloSessionRules.failure(refusal))
            case .success(let value): request = value
            }
            switch await background().start(request) {
            case .success(let started):
                opened.remember(started.shortID, preset: planned.new.preset.id)
                return .success(EloOut.SessionDone(shortID: started.shortID, name: started.name, note: nil))
            case .failure(let error): return .failure(EloSessionRules.failure(error, project: start.project))
            }
        case .sessionStop(let id):
            let session: BackgroundSession
            switch EloSessionRules.stop(session: id, facts: facts) {
            case .failure(let failure): return .failure(failure)
            case .success(let value): session = value.0
            }
            let outcome = await background().end(session)
            let note = EloSessionRules.stopNote(outcome, session: session)
            if case .failed = outcome.state { return .failure(Elo.Failure(.failed, note)) }
            return .success(EloOut.SessionDone(shortID: session.shortID, name: session.name, note: note))
        default:
            return .failure(.notServed)
        }
    }

    static func leanToolsFile() -> String? {
        let file = FileManager.default.homeDirectoryForCurrentUser.appending(path: ".claude/ccd-mcp.json").path
        return FileManager.default.isReadableFile(atPath: file) ? file : nil
    }
}
