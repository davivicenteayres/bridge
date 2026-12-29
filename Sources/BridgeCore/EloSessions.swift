import Foundation

public enum EloSessionTexts {
    public static let presetSwitch = "Pode abrir pelo Windows"
    public static let presetOn =
        "A Bridge do Windows pode abrir uma sessão com este preset neste Mac, numa das Pastas dos projetos, depois do seu Windows Hello."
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

public struct KnownChannel: Sendable, Equatable {
    public var roomId: String
    public var title: String

    public init(roomId: String, title: String) {
        self.roomId = roomId
        self.title = title
    }
}

public struct EloSessionFacts: Sendable {
    public var presets: [Preset]
    public var projects: [String: String]
    public var channels: [String: KnownChannel]
    public var sessions: BackgroundSessionList

    public init(
        presets: [Preset], projects: [String: String], channels: [String: KnownChannel], sessions: BackgroundSessionList
    ) {
        self.presets = presets
        self.projects = projects
        self.channels = channels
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
    static let unknownChannel = Elo.Failure(.notAllowed, "O kiwi do Mac não conhece esse canal.")
    static let badInvite = Elo.Failure(.badArgs, "O convite não tem a forma de um convite do kiwi.")
    static let otherRoom = Elo.Failure(.notAllowed, "Esse convite é de outro canal.")
    static let noSession = Elo.Failure(.notFound, "Essa sessão não está na lista do Mac.")
    static let notBackground = Elo.Failure(.notAllowed, "Pelo Windows só dá pra parar uma sessão em segundo plano.")
    public static let needsPerson = Elo.Failure(.needsPerson, "Essa sessão precisa de você no Mac pra aceitar o aviso.")

    static let listUnread = Elo.Failure(.failed, "Não consegui conferir as sessões que já rodam no Mac, então não abri nada.")

    static func nameTaken(_ name: String) -> Elo.Failure {
        Elo.Failure(.notAllowed, "Já existe uma sessão rodando com o nome \(name) no Mac.")
    }

    public static let chosenName = "mac.name"

    public static func approvedStart(_ start: Elo.Start, approved: Elo.Checked) -> Elo.Start {
        guard start.name == nil, let chosen = approved.signed.first(where: { $0.name == chosenName }) else { return start }
        var named = start
        named.name = chosen.value
        return named
    }

    static let noChannel = "Canal: nenhum, a sessão abre sem mensagem"

    public static func joinLine(_ join: Elo.Join) -> String {
        "kiwi join \(join.code) --nick \(join.nick) --invite \(join.invite)"
    }

    public static func inviteRoom(_ invite: String) -> String? {
        struct Invite: Decodable {
            let what: String
            let room: String
        }
        var base64 = invite.replacing("-", with: "+").replacing("_", with: "/")
        base64 += String(repeating: "=", count: (4 - base64.count % 4) % 4)
        guard let data = Data(base64Encoded: base64), let decoded = try? JSONDecoder().decode(Invite.self, from: data),
            decoded.what == "kiwi-invite", CrossingAgent.isToken(decoded.room)
        else { return nil }
        return decoded.room
    }

    static func shown(_ text: String) -> String {
        String(String.UnicodeScalarView(text.unicodeScalars.map { CharacterSet.controlCharacters.contains($0) ? " " : $0 }))
    }

    public static func start(_ start: Elo.Start, facts: EloSessionFacts) -> Result<Planned, Elo.Failure> {
        guard let preset = facts.presets.first(where: { $0.id == start.preset }) else { return .failure(unknownPreset) }
        guard preset.openFromOutside else { return .failure(presetClosed) }
        guard let folder = facts.projects[start.project], Elo.isFolder(folder) else { return .failure(projectOutside) }
        var channelLine = noChannel
        if let join = start.join {
            guard let channel = facts.channels[join.code] else { return .failure(unknownChannel) }
            guard let room = inviteRoom(join.invite) else { return .failure(badInvite) }
            guard room == channel.roomId else { return .failure(otherRoom) }
            channelLine = "Canal: \(shown(channel.title)), como @\(join.nick)"
        }
        if facts.sessions.problem != nil { return .failure(listUnread) }
        let taken = SessionLaunch.liveNames(in: facts.sessions.sessions)
        let name = start.name ?? SessionLaunch.suggestName(preset: preset, folder: folder, taken: taken)
        if taken.contains(where: { $0.lowercased() == name.lowercased() }) { return .failure(nameTaken(name)) }
        let summary = [
            "Abrir uma sessão no Mac",
            "Preset: \(shown(preset.name))" + (preset.skipPermissions ? " (age sem pedir confirmação)" : ""),
            "Pasta do projeto: \(shown(start.project))",
            "Nome: \(name)",
            channelLine,
        ]
        let new = NewSession(device: .mac, preset: preset, folder: folder, name: name, invite: start.join.map(joinLine) ?? "")
        let chosen = start.name == nil ? [Elo.Line(chosenName, name)] : []
        return .success(Planned(new: new, checked: Elo.Checked(summary: summary, signed: chosen)))
    }

    public static func stop(session id: String, facts: EloSessionFacts) -> Result<(BackgroundSession, Elo.Checked), Elo.Failure> {
        guard let session = facts.sessions.sessions.first(where: { $0.sessionID == id }) else {
            if facts.sessions.problem != nil { return .failure(Elo.Failure(.failed, Elo.sessionsUnread)) }
            return .failure(noSession)
        }
        guard SessionEnd.canEnd(session) else { return .failure(notBackground) }
        let verb = session.isAlive ? "Parar a sessão" : "Tirar da lista a sessão"
        let summary = ["\(verb) \(shown(session.label)) no Mac", "Pasta: \(Elo.folderName(session.cwd))"]
        return .success((session, Elo.Checked(summary: summary)))
    }

    public static func failure(_ refusal: SessionLaunch.Refusal) -> Elo.Failure {
        switch refusal {
        case .nameTaken(let name): nameTaken(name)
        case .listUnread: listUnread
        case .noFolder: Elo.Failure.badArgs
        case .modelGone(let why): Elo.Failure(.failed, why)
        }
    }

    static let notOpened = Elo.Failure(.failed, "O Claude Code não abriu a sessão no Mac.")

    public static func stopNote(_ outcome: SessionEnd.Outcome, session: BackgroundSession) -> String {
        var text =
            switch outcome.state {
            case .removed: "A sessão \(session.label) saiu da lista do Mac."
            case .stoppedButListed: "A sessão \(session.label) parou, mas continua na lista do Mac."
            case .failed: "Não parei a sessão \(session.label) no Mac."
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
    let kiwiConfig: URL
    let background: @Sendable () -> BackgroundSessions
    let renewModels: @Sendable () async -> Void

    public init(
        presetStore: PresetStore = PresetStore(), folders: ProjectFoldersStore = ProjectFoldersStore(),
        kiwiConfig: URL = FileManager.default.homeDirectoryForCurrentUser.appending(path: ".kiwi/config.json"),
        background: @escaping @Sendable () -> BackgroundSessions = { BackgroundSessions(device: .mac) },
        renewModels: @escaping @Sendable () async -> Void = {}
    ) {
        self.presetStore = presetStore
        self.folders = folders
        self.kiwiConfig = kiwiConfig
        self.background = background
        self.renewModels = renewModels
    }

    public func presets() async -> [Preset] {
        Task { [renewModels] in await renewModels() }
        return (try? presetStore.load()) ?? Preset.builtIns
    }

    static func channels(in config: Data?) -> [String: KnownChannel] {
        struct Channel: Decodable {
            let code: String?
            let roomId: String?
            let title: String?
        }
        struct Root: Decodable { let channels: [String: Lenient<Channel>] }
        guard let config, let root = JSONDecoder.lenient(Root.self, from: config) else { return [:] }
        var known: [String: KnownChannel] = [:]
        for (alias, entry) in root.channels {
            guard let channel = entry.value, let code = channel.code, let roomId = channel.roomId, CrossingAgent.isToken(code) else { continue }
            known[code] = KnownChannel(roomId: roomId, title: channel.title ?? alias)
        }
        return known
    }

    func facts() async -> EloSessionFacts {
        EloSessionFacts(
            presets: await presets(), projects: folders.load(),
            channels: Self.channels(in: try? Data(contentsOf: kiwiConfig)), sessions: await background().list())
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
            case .success(let started): return .success(EloOut.SessionDone(shortID: started.shortID, name: started.name, note: nil))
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
