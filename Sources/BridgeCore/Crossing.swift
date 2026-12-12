import Foundation

// The bridge's engine (T960, spec #689): moves one agent from the Windows (WSL) to the Mac, all or
// nothing. What moves, and how, comes from the T819 test (#840, #849, #856):
//
//   - the Claude Code conversation is one `.jsonl`; `--resume ID` finds it in any project folder,
//     so it is moved (copied, checked, deleted at the origin), never copied;
//   - the agent stays the same member of the channel because its key moves too
//     (`~/.kiwi/identities/<room>/<name>.json`), with its read cursor; on the Mac, `kiwi join <code>`
//     takes the "resumed" path (no invite, no approval);
//   - before the key leaves, the Windows holds the seat (`kiwi seat hold`), so nothing there reads
//     for the agent while it's away; the token is kept on the Mac (0600) for the way back;
//   - the code goes as a local WIP commit on the task branch, fetched straight from the WSL (never
//     GitHub) and undone on arrival, leaving the files as they were.
//
// Each step has an undo. If a step fails, or the person cancels, the steps already done are undone
// in reverse and the agent runs on the Windows again. A journal on the Mac records each step, so a
// crash in the middle is undone on the next launch (`CrossingEngine.recover`).

/// One agent to move, as the app knows it.
public struct CrossingAgent: Sendable, Codable, Equatable {
    /// The agent's name in the channel (`b1`).
    public var handle: String
    /// The channel's join code (`mc2-…`): what `kiwi join` takes on the Mac.
    public var channelCode: String
    /// The channel's room id: the folder of its keys under `~/.kiwi/identities`.
    public var roomId: String
    /// The channel's alias in the Windows' kiwi and in the Mac's (they may differ).
    public var windowsAlias: String
    public var macAlias: String
    /// The Claude Code session and the process running it on the Windows.
    public var sessionID: String
    public var pid: Int
    /// The folder under `~/code` in the WSL (`side-project`, `work/web-server`).
    public var project: String
    /// The same repo on the Mac, absolute.
    public var macFolder: String
    /// The Rex tab on the Windows, and the preset it was started from: to start it again there if
    /// the crossing is undone. Without a preset, the undo gives the seat back but can't reopen the tab.
    public var tab: String
    public var preset: Preset?
    /// Projects marked "nunca sai daqui" (T962) never cross.
    public var neverLeaves: Bool

    public init(
        handle: String, channelCode: String, roomId: String, windowsAlias: String, macAlias: String,
        sessionID: String, pid: Int, project: String, macFolder: String, tab: String, preset: Preset? = nil,
        neverLeaves: Bool = false
    ) {
        self.handle = handle
        self.channelCode = channelCode
        self.roomId = roomId
        self.windowsAlias = windowsAlias
        self.macAlias = macAlias
        self.sessionID = sessionID
        self.pid = pid
        self.project = project
        self.macFolder = macFolder
        self.tab = tab
        self.preset = preset
        self.neverLeaves = neverLeaves
    }

    /// What's wrong with the fields themselves, before anything runs. Everything here ends up in a
    /// shell line on the WSL or in a path, so it's checked like any text from outside.
    public var problem: String? {
        if !CrossingAgent.isName(handle) { return "Nome de agente inválido: \(handle)" }
        if !CrossingAgent.isName(windowsAlias) || !CrossingAgent.isName(macAlias) { return "Canal inválido" }
        if !CrossingAgent.isToken(roomId) || !CrossingAgent.isToken(channelCode) { return "Canal inválido" }
        if !WindowsBridge.isValidSessionID(sessionID) { return "Sessão inválida: \(sessionID)" }
        if pid <= 1 { return "Processo inválido" }
        if !WindowsAgentLaunch.isValidProject(project) { return "Projeto inválido: \(project)" }
        if !macFolder.hasPrefix("/") || macFolder.contains("/../") || macFolder.hasSuffix("/..") { return "Pasta do Mac inválida: \(macFolder)" }
        if !WindowsAgentLaunch.isValidTab(tab) { return "Aba inválida: \(tab)" }
        return nil
    }

    /// A channel name or alias: what kiwi's NAME_RE takes, in ASCII.
    static func isName(_ s: String) -> Bool {
        !s.isEmpty && s.count <= 64 && !s.hasPrefix("-") && s.allSatisfy { $0.isASCII && ($0.isLetter || $0.isNumber || "_.-".contains($0)) }
    }

    /// Room ids and join codes: letters, digits, `-` and `_` (base64url and hex).
    static func isToken(_ s: String) -> Bool {
        !s.isEmpty && s.count <= 200 && !s.hasPrefix("-") && s.allSatisfy { $0.isASCII && ($0.isLetter || $0.isNumber || "_-".contains($0)) }
    }

    /// What the agent reads first on the Mac: where it is now, and the one command that puts it back
    /// in its seat.
    public var arrivalPrompt: String {
        """
        A Kiwi Bridge te trouxe do Windows pro Mac. Tua pasta agora é \(macFolder) (no Windows era ~/code/\(project)). \
        O código chegou como estava, com as mudanças ainda sem commit. Antes de qualquer outra coisa, rode daqui \
        `kiwi join \(channelCode)` pra retomar teu assento no canal como \(handle): é a mesma chave, então não precisa de convite. \
        Depois siga a tua tarefa de onde parou; caminhos do Windows (/home/…) nas mensagens antigas agora ficam nesta pasta.
        """
    }
}

/// The steps of one crossing, in the order they run.
public enum CrossingStep: String, Sendable, Codable, CaseIterable {
    case preflight
    case holdSeat
    case stopAgent
    case commitWork
    case bringCode
    case moveConversation
    case moveKey
    case moveCursor
    case startOnMac
    case waitForSeat
    case releaseWindows

    /// What the screen says for each step.
    public var title: String {
        switch self {
        case .preflight: "Conferindo os dois computadores"
        case .holdSeat: "Segurando o assento no canal"
        case .stopAgent: "Pausando o agente no Windows"
        case .commitWork: "Guardando o código como está"
        case .bringCode: "Trazendo o código"
        case .moveConversation: "Trazendo a conversa"
        case .moveKey: "Trazendo a identidade no canal"
        case .moveCursor: "Trazendo o que ele já leu"
        case .startOnMac: "Retomando no Mac"
        case .waitForSeat: "Esperando ele voltar ao canal"
        case .releaseWindows: "Liberando o Windows"
        }
    }
}

/// What the code looked like on the Windows when it left.
public struct CodeSnapshot: Sendable, Codable, Equatable {
    public var branch: String
    /// The commit the branch pointed at before the crossing.
    public var base: String
    /// The WIP commit with the uncommitted changes, if there were any.
    public var wip: String?

    public init(branch: String, base: String, wip: String? = nil) {
        self.branch = branch
        self.base = base
        self.wip = wip
    }

    /// The commit the Mac fetches.
    public var tip: String { wip ?? base }
}

/// How the Mac's checkout was before the code arrived, to put it back.
public struct MacCheckout: Sendable, Codable, Equatable {
    /// `refs/heads/main`, or a sha when it was detached.
    public var head: String
    /// Where the task branch pointed on the Mac before, if it existed.
    public var branchWas: String?

    public init(head: String, branchWas: String? = nil) {
        self.head = head
        self.branchWas = branchWas
    }
}

/// A file that moves: where it is on each side.
public struct CrossingFile: Sendable, Codable, Equatable {
    public enum Kind: String, Sendable, Codable { case conversation, key, cursor, seen }
    public var kind: Kind
    /// On the WSL, relative to the home (`~` is the remote shell's).
    public var windowsPath: String
    /// On the Mac, absolute.
    public var macPath: String
    /// A cursor's `.seen` file may not exist; the others must.
    public var optional: Bool

    public init(kind: Kind, windowsPath: String, macPath: String, optional: Bool = false) {
        self.kind = kind
        self.windowsPath = windowsPath
        self.macPath = macPath
        self.optional = optional
    }
}

/// Why a crossing stopped. The text is for the screen, in Portuguese.
public enum CrossingError: Error, Sendable, Equatable, CustomStringConvertible {
    /// Nothing was touched; the reason says what to fix. `twin` means kiwi doesn't look like the
    /// version this was built for: the app offers the twin instead (spec #689).
    case refused(String, twin: Bool)
    case failed(CrossingStep, String)
    /// A step of the way back (`CrossingEngine.sendBack`).
    case failedBack(ReturnStep, String)
    case cancelled

    public var description: String {
        switch self {
        case .refused(let why, _): why
        case .failed(let step, let why): "\(step.title): \(why)"
        case .failedBack(let step, let why): "\(step.title): \(why)"
        case .cancelled: "Cancelado"
        }
    }
}

/// The journal of one crossing, saved after every step. Holds the seat token, so it is private.
public struct CrossingRecord: Sendable, Codable, Equatable {
    public enum Phase: String, Sendable, Codable {
        /// Going: steps after `done.last` may have started; on a restart it is undone.
        case crossing
        /// Arrived: the agent runs on the Mac. Kept for the way back (the token), deleted once it's back.
        case arrived
        /// On its way back to the Windows (`sendBack`); on a restart, the way back is undone and it
        /// stays `arrived` on the Mac.
        case returning
    }

    public var agent: CrossingAgent
    public var phase: Phase
    public var done: [CrossingStep] = []
    /// `KIWI_SEAT_TOKEN` of the hold on the Windows: gives the seat back there.
    public var seatToken: String?
    public var code: CodeSnapshot?
    public var macCheckout: MacCheckout?
    public var files: [CrossingFile] = []
    /// Files already on the Mac and gone from the Windows.
    public var moved: [CrossingFile.Kind] = []
    /// Where it runs on the Mac (a Rex block, a pid): closed if the crossing is undone.
    public var macHandle: String?
    public var startedAt: Date
    public var arrivedAt: Date?
    /// What didn't work after arrival and needs a look (the Windows side of the cleanup).
    public var warnings: [String] = []
    /// The way back, while it runs.
    public var back: WayBack?

    public init(agent: CrossingAgent, startedAt: Date = Date()) {
        self.agent = agent
        self.phase = .crossing
        self.startedAt = startedAt
    }
}

/// The journals on disk: `~/Library/Application Support/KiwiBridge/crossings/<session>.json`, 0600,
/// in a 0700 folder, outside any repo (#851).
public struct CrossingStore: Sendable {
    public let folder: URL

    public init(folder: URL = CrossingStore.defaultFolder) { self.folder = folder }

    public static var defaultFolder: URL {
        URL.applicationSupportDirectory.appending(path: "KiwiBridge/crossings")
    }

    func url(_ sessionID: String) -> URL { folder.appending(path: "\(sessionID).json") }

    public func save(_ record: CrossingRecord) throws {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: folder.path)
        let data = try Self.encoder.encode(record)
        try PrivateFile.write(data, to: url(record.agent.sessionID).path)
    }

    public func load(_ sessionID: String) -> CrossingRecord? {
        guard let data = try? Data(contentsOf: url(sessionID)) else { return nil }
        return try? Self.decoder.decode(CrossingRecord.self, from: data)
    }

    public func all() -> [CrossingRecord] {
        let names = (try? FileManager.default.contentsOfDirectory(atPath: folder.path)) ?? []
        return names.filter { $0.hasSuffix(".json") }.compactMap { load(String($0.dropLast(5))) }
    }

    /// Deletes the journal, and with it the token. After the way back, or after an undo.
    public func delete(_ sessionID: String) {
        try? FileManager.default.removeItem(at: url(sessionID))
    }

    static let encoder: JSONEncoder = {
        let e = JSONEncoder()
        e.dateEncodingStrategy = .iso8601
        e.outputFormatting = [.sortedKeys, .prettyPrinted]
        return e
    }()

    static let decoder: JSONDecoder = {
        let d = JSONDecoder()
        d.dateDecodingStrategy = .iso8601
        return d
    }()
}

/// Writes a file only its owner reads: a temp file created 0600, then renamed over the target.
enum PrivateFile {
    static func write(_ data: Data, to path: String) throws {
        let dir = (path as NSString).deletingLastPathComponent
        try FileManager.default.createDirectory(atPath: dir, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        let tmp = "\(path).kb-\(UUID().uuidString.prefix(8))"
        guard FileManager.default.createFile(atPath: tmp, contents: data, attributes: [.posixPermissions: 0o600]) else {
            throw CocoaError(.fileWriteUnknown, userInfo: [NSFilePathErrorKey: path])
        }
        guard rename(tmp, path) == 0 else {
            let why = String(cString: strerror(errno))
            try? FileManager.default.removeItem(atPath: tmp)
            throw CocoaError(.fileWriteUnknown, userInfo: [NSFilePathErrorKey: path, NSLocalizedDescriptionKey: why])
        }
    }
}

/// What the screen hears while a crossing runs.
public enum CrossingEvent: Sendable, Equatable {
    case step(CrossingStep)
    case stepDone(CrossingStep)
    /// Undoing, step by step, after a failure or a cancel.
    case undoing(CrossingStep)
    case arrived(CrossingRecord)
    /// The agent is back on the Windows (or never left). `undoProblems` lists undos that didn't
    /// work: those need a person.
    case returned(CrossingError, undoProblems: [String])
}
