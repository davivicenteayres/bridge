import Foundation

public enum EloSessionTexts {
    public static let presetSwitch = "Pode abrir de outro computador"
    public static let presetOn =
        "Os seus outros computadores podem abrir um agente com este preset aqui, na pasta padrão ou numa das Pastas dos projetos, depois de você confirmar lá."
    public static let presetOff = "Só abre por aqui."
    public static let presetOnlyHome = "Hoje, só o Windows de casa."
    public static let presetAlsoOthers = "Permitir também os outros computadores"

    public static func says(_ preset: BridgeCore.Preset) -> String {
        preset.opensOnlyFromHome ? presetOnlyHome : preset.opensElsewhere ? presetOn : presetOff
    }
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
        public var delivery: String?
        public var asksPermission: Bool?

        public init(shortID: String?, name: String?, note: String? = nil, delivery: String? = nil, asksPermission: Bool? = nil) {
            self.shortID = shortID
            self.name = name
            self.note = note
            self.delivery = delivery
            self.asksPermission = asksPermission
        }
    }
}

public struct StandardFolder: Sendable, Equatable {
    public var path: String
    public var asksTrust: Bool

    public init(path: String, asksTrust: Bool) {
        self.path = path
        self.asksTrust = asksTrust
    }
}

public struct EloSessionFacts: Sendable {
    public var presets: [Preset]
    public var projects: [String: String]
    public var sessions: BackgroundSessionList
    public var opened: [String: OpenedPresets.Entry]
    public var standard: Result<StandardFolder, DefaultFolderProblem>

    public init(
        presets: [Preset], projects: [String: String], sessions: BackgroundSessionList, opened: [String: OpenedPresets.Entry] = [:],
        standard: Result<StandardFolder, DefaultFolderProblem> = .failure(.unreadable(.mac))
    ) {
        self.presets = presets
        self.projects = projects
        self.sessions = sessions
        self.opened = opened
        self.standard = standard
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
    static let standardMoved = Elo.Failure(.notAllowed, "A pasta padrão do Mac mudou depois do pedido. Peça de novo.")
    static let standardGone = Elo.Failure(.failed, "A pasta padrão do Mac não existe mais. Troque nos Ajustes de lá.")
    static let standardUnread = Elo.Failure(.failed, "O Mac não conseguiu ler ou criar a pasta padrão dele. Veja nos Ajustes de lá.")
    static let trust = Elo.Line("mac.trust", "default-folder")

    static func failure(_ problem: DefaultFolderProblem) -> Elo.Failure {
        switch problem {
        case .gone: standardGone
        case .unreadable, .notMade, .silent: standardUnread
        }
    }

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
        let place: Place
        switch self.place(start.project, facts: facts) {
        case .failure(let failure): return .failure(failure)
        case .success(let found): place = found
        }
        if facts.sessions.problem != nil { return .failure(listUnread) }
        let taken = SessionLaunch.liveNames(in: facts.sessions.sessions)
        let name = start.name ?? SessionLaunch.suggestName(preset: preset, taken: SessionLaunch.usedNames(in: facts.sessions.sessions))
        if taken.contains(where: { $0.lowercased() == name.lowercased() }) { return .failure(nameTaken(name)) }
        let power = "Preset: \(shown(preset.name))\(reach(skips: preset.skipPermissions, reads: preset.readOutside))"
        let summary = [
            "Abrir um agente no Mac", power,
            place.summary,
            "Nome: \(name)",
            start.message.map { "Com mensagem inicial, de \($0.unicodeScalars.count) caracteres" } ?? "Sem mensagem inicial: o agente abre e espera",
        ]
        let new = NewSession(device: .mac, preset: preset, folder: place.folder, name: name, message: start.message ?? "")
        let signed = (start.name == nil ? [Elo.Line(chosenName, name)] : []) + (place.trust ? [trust] : [])
        let standard = start.project == nil ? place.folder : nil
        return .success(Planned(new: new, checked: Elo.Checked(summary: summary, signed: signed, message: start.message, folder: standard, holds: [power])))
    }

    struct Place {
        var folder: String
        var summary: String
        var trust: Bool
    }

    static func place(_ project: String?, facts: EloSessionFacts) -> Result<Place, Elo.Failure> {
        guard let project else {
            return facts.standard.mapError(failure).map {
                Place(folder: $0.path, summary: "Pasta padrão do Mac: \(shown(Elo.folderName($0.path)))", trust: $0.asksTrust)
            }
        }
        guard let folder = facts.projects[project], Elo.isFolder(folder) else { return .failure(projectOutside) }
        return .success(Place(folder: folder, summary: "Pasta do projeto: \(shown(project))", trust: false))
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

    static let agentChanged = Elo.Failure(.notAllowed, "O agente mudou depois do pedido. Peça de novo.")
    static let notForMessages = Elo.Failure(.notAllowed, "Pelo Windows só dá pra mandar mensagem a um agente em segundo plano.")

    static func reach(skips: Bool, reads: Bool) -> String {
        if skips { return " (age sem pedir confirmação)" }
        return reads ? " (abre sem pedir qualquer arquivo da sua pasta de usuário no Mac, chaves também)" : ""
    }

    static func power(of session: BackgroundSession, facts: EloSessionFacts) -> String {
        let entry = session.sessionID.flatMap { facts.opened[String($0.prefix(OpenedPresets.idLength))] }
        let preset = facts.presets.first { $0.id == entry?.preset }.map { "Preset: \(shown($0.name))" }
        return switch entry?.skipPermissions {
        case true?: preset.map { $0 + reach(skips: true, reads: false) } ?? "Age sem pedir confirmação"
        case false?: (preset ?? "Abriu sem o ⚡") + reach(skips: false, reads: entry?.readOutside == true)
        case nil: "Não sei se ele pede confirmação antes de agir"
        }
    }

    public static func message(_ said: Elo.Said, facts: EloSessionFacts, hold: String?) -> Result<(BackgroundSession, Elo.Checked), Elo.Failure> {
        guard let session = facts.sessions.sessions.first(where: { $0.sessionID == said.session }) else {
            if facts.sessions.problem != nil { return .failure(Elo.Failure(.failed, Elo.sessionsUnread)) }
            return .failure(noSession)
        }
        guard session.kind == .background else { return .failure(notForMessages) }
        if let hold { return .failure(Elo.Failure(.busy, "Agora não dá: \(hold)")) }
        let summary = [
            "Enviar uma mensagem ao agente \(shown(session.label)) no Mac", "Pasta: \(Elo.folderName(session.cwd))", power(of: session, facts: facts),
            "Mensagem de \(said.message.unicodeScalars.count) caracteres",
        ]
        return .success((session, Elo.Checked(summary: summary, message: said.message, holds: summary)))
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

    public static func failure(_ error: SessionError, project: String?) -> Elo.Failure {
        guard SessionLaunch.personStep(for: error) == nil else { return needsPerson }
        switch error {
        case .folderMissing: return project.map(folderGone) ?? standardGone
        case .claudeMissing: return Elo.Failure(.failed, SessionLaunch.explain(error, on: .mac))
        case .invalid, .unreachable, .stillRunning, .notFound, .timedOut, .failed: return notOpened
        }
    }
}

public struct LiveEloSessions: EloSessions {
    let presetStore: PresetStore
    let folders: ProjectFoldersStore
    let opened: OpenedPresets
    let standard: DefaultFolderStore
    let used: OpenedFolders
    let trust: ClaudeTrust
    let background: @Sendable () -> BackgroundSessions
    let renewModels: @Sendable () async -> Void
    let messageHold: @Sendable (String) async -> String?

    public init(
        presetStore: PresetStore = PresetStore(), folders: ProjectFoldersStore = ProjectFoldersStore(),
        opened: OpenedPresets = OpenedPresets(), standard: DefaultFolderStore = DefaultFolderStore(), used: OpenedFolders = OpenedFolders(),
        trust: ClaudeTrust = ClaudeTrust(),
        background: @escaping @Sendable () -> BackgroundSessions = { BackgroundSessions(device: .mac) },
        renewModels: @escaping @Sendable () async -> Void = {},
        messageHold: @escaping @Sendable (String) async -> String? = { _ in nil }
    ) {
        self.presetStore = presetStore
        self.folders = folders
        self.opened = opened
        self.standard = standard
        self.used = used
        self.trust = trust
        self.background = background
        self.renewModels = renewModels
        self.messageHold = messageHold
    }

    public func presets() async -> [Preset] {
        Task { [renewModels] in await renewModels() }
        return (try? presetStore.load()) ?? Preset.builtIns
    }

    func facts() async -> EloSessionFacts {
        EloSessionFacts(
            presets: await presets(), projects: folders.load(), sessions: await background().list(), opened: opened.entries(),
            standard: standardFolder())
    }

    func standardFolder() -> Result<StandardFolder, DefaultFolderProblem> {
        Result { () throws(DefaultFolderProblem) in
            StandardFolder(path: try standard.folder(), asksTrust: standard.trustable(known: trust))
        }
    }

    func trusts(_ planned: EloSessionRules.Planned, approved: Elo.Checked) -> Bool {
        approved.signed.contains(EloSessionRules.trust) && approved.folder == planned.new.folder && standard.trustable(known: trust)
    }

    public func check(_ command: Elo.Command) async -> Result<Elo.Checked, Elo.Failure> {
        switch command {
        case .sessionStart(let start): EloSessionRules.start(start, facts: await facts()).map(\.checked)
        case .sessionStop(let id): EloSessionRules.stop(session: id, facts: await facts()).map(\.1)
        case .sessionMessage(let said):
            EloSessionRules.message(said, facts: await facts(), hold: await messageHold(said.session)).map(\.1)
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
            guard planned.checked.folder == approved.folder else { return .failure(EloSessionRules.standardMoved) }
            guard planned.checked.holds == approved.holds else { return .failure(EloSessionRules.agentChanged) }
            if start.project == nil {
                do {
                    guard try standard.ready() == planned.new.folder else { return .failure(EloSessionRules.standardMoved) }
                } catch { return .failure(EloSessionRules.failure(error)) }
            }
            let request: SessionStart
            switch SessionLaunch.request(planned.new, among: facts.sessions, mcpConfig: Self.leanToolsFile(), models: ClaudeModels.shared.list) {
            case .failure(let refusal): return .failure(EloSessionRules.failure(refusal))
            case .success(let value): request = value
            }
            let steps: Set<SessionLaunch.PersonStep> = trusts(planned, approved: approved) ? [.trustFolder] : []
            switch await background().accepting(steps).start(request) {
            case .success(let started):
                if start.project != nil { used.remember(planned.new.folder, on: .mac) }
                let note = started.withoutReading.map { "O agente \(started.name ?? started.shortID) abriu no Mac. \($0)" }
                opened.remember(started, preset: planned.new.preset)
                return .success(EloOut.SessionDone(shortID: started.shortID, name: started.name, note: note))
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
        case .sessionMessage(let said):
            let session: BackgroundSession
            switch EloSessionRules.message(said, facts: facts, hold: await messageHold(said.session)) {
            case .failure(let failure): return .failure(failure)
            case .success(let value):
                guard value.1.holds == approved.holds else { return .failure(EloSessionRules.agentChanged) }
                session = value.0
            }
            let outcome = await background().send(said.message, to: said.session)
            let delivery = outcome.delivery
            return .success(
                EloOut.SessionDone(
                    shortID: session.shortID, name: session.name, note: delivery.why, delivery: delivery.kind,
                    asksPermission: outcome == .queuedBehindPermission ? true : nil))
        default:
            return .failure(.notServed)
        }
    }

    static func leanToolsFile() -> String? {
        let file = FileManager.default.homeDirectoryForCurrentUser.appending(path: ".claude/ccd-mcp.json").path
        return FileManager.default.isReadableFile(atPath: file) ? file : nil
    }
}
