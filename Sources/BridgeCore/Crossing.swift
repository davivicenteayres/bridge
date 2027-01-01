import Foundation

public struct OldSeat: Sendable, Codable, Equatable {
    public var channelCode: String
    public var roomId: String
    public var windowsAlias: String
    public var macAlias: String
}

public struct CrossingAgent: Sendable, Equatable {
    public var handle: String
    var oldSeat: OldSeat?
    public var sessionID: String
    public var pid: Int
    public var project: String
    public var macFolder: String
    public var tab: String
    public var preset: Preset?
    public var neverLeaves: Bool
    public var windowsFolder: String?
    public var filesStay: Bool

    public init(
        handle: String, sessionID: String, pid: Int, project: String, macFolder: String, tab: String, preset: Preset? = nil,
        neverLeaves: Bool = false, windowsFolder: String? = nil, filesStay: Bool = false
    ) {
        self.handle = handle
        self.sessionID = sessionID
        self.pid = pid
        self.project = project
        self.macFolder = macFolder
        self.tab = tab
        self.preset = preset
        self.neverLeaves = neverLeaves
        self.windowsFolder = windowsFolder
        self.filesStay = filesStay
    }

    public var problem: String? {
        if !WindowsBridge.isValidSessionID(sessionID) { return "Agente inválido: \(sessionID)" }
        if windowsFolder == nil, pid <= 1 { return "Processo inválido" }
        if filesStay ? WindowsCommands.hasControl(project) : !AgentNames.isValidProject(project) { return "Projeto inválido: \(project)" }
        if !macFolder.hasPrefix("/") || macFolder.contains("/../") || macFolder.hasSuffix("/..") { return "Pasta do Mac inválida: \(macFolder)" }
        if tab.isEmpty || WindowsCommands.hasControl(tab) { return "Aba inválida: \(tab)" }
        if let windowsFolder, let problem = WindowsCommands.folderProblem(windowsFolder) { return problem }
        return nil
    }

    public var sessionName: String? { BackgroundSessions.keptNameProblem(tab) == nil ? tab : nil }

    static func isName(_ s: String) -> Bool {
        !s.isEmpty && s.count <= 64 && !s.hasPrefix("-") && s.allSatisfy { $0.isASCII && ($0.isLetter || $0.isNumber || "_.-".contains($0)) }
    }

    static func isToken(_ s: String) -> Bool {
        !s.isEmpty && s.count <= 200 && !s.hasPrefix("-") && s.allSatisfy { $0.isASCII && ($0.isLetter || $0.isNumber || "_-".contains($0)) }
    }

    public var arrivalPrompt: String {
        if filesStay {
            return """
                A Bridge te trouxe do Windows pro Mac. Tua pasta agora é \(macFolder). Só a conversa veio: os arquivos ficaram no Windows\
                \(windowsFolder.map { ", em \($0)," } ?? "") e não estão aqui. Continue de onde parou, e se precisar de um arquivo de lá, avise.
                """
        }
        return """
            A Bridge te trouxe do Windows pro Mac. Tua pasta agora é \(macFolder) (no Windows era \(windowsFolder ?? "~/code/\(project)")). \
            O código chegou como estava, com as mudanças ainda sem commit. Continue de onde parou; caminhos do Windows \
            nas mensagens antigas agora ficam nesta pasta.
            """
    }
}

extension CrossingAgent: Codable {
    enum CodingKeys: String, CodingKey {
        case handle, channelCode, roomId, windowsAlias, macAlias, sessionID, pid, project, macFolder, tab, preset, neverLeaves, windowsFolder, filesStay
    }

    public init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.init(
            handle: try c.decode(String.self, forKey: .handle),
            sessionID: try c.decode(String.self, forKey: .sessionID), pid: try c.decode(Int.self, forKey: .pid),
            project: try c.decode(String.self, forKey: .project), macFolder: try c.decode(String.self, forKey: .macFolder),
            tab: try c.decode(String.self, forKey: .tab), preset: try c.decodeIfPresent(Preset.self, forKey: .preset),
            neverLeaves: try c.decode(Bool.self, forKey: .neverLeaves), windowsFolder: try c.decodeIfPresent(String.self, forKey: .windowsFolder),
            filesStay: try c.decodeIfPresent(Bool.self, forKey: .filesStay) ?? false)
        oldSeat = c.contains(.channelCode) ? try OldSeat(from: decoder) : nil
    }

    public func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(handle, forKey: .handle)
        try oldSeat?.encode(to: encoder)
        try c.encode(sessionID, forKey: .sessionID)
        try c.encode(pid, forKey: .pid)
        try c.encode(project, forKey: .project)
        try c.encode(macFolder, forKey: .macFolder)
        try c.encode(tab, forKey: .tab)
        try c.encodeIfPresent(preset, forKey: .preset)
        try c.encode(neverLeaves, forKey: .neverLeaves)
        try c.encodeIfPresent(windowsFolder, forKey: .windowsFolder)
        if filesStay { try c.encode(filesStay, forKey: .filesStay) }
    }
}

public enum CrossingStep: String, Sendable, Codable, CaseIterable {
    case preflight
    case stopAgent
    case commitWork
    case bringCode
    case moveConversation
    case startOnMac
    case confirmAwake = "waitForSeat"
    case releaseWindows

    var needsFiles: Bool { [.commitWork, .bringCode].contains(self) }

    func applies(to agent: CrossingAgent) -> Bool { !(agent.filesStay && needsFiles) }

    public static func steps(of agent: CrossingAgent) -> [CrossingStep] { allCases.filter { $0.applies(to: agent) } }

    public var title: String {
        switch self {
        case .preflight: "Conferindo os dois computadores"
        case .stopAgent: "Pausando o agente no Windows"
        case .commitWork: "Guardando o código como está"
        case .bringCode: "Trazendo o código"
        case .moveConversation: "Trazendo a conversa"
        case .startOnMac: "Retomando no Mac"
        case .confirmAwake: "Conferindo se ele voltou"
        case .releaseWindows: "Liberando o Windows"
        }
    }
}

public struct CodeSnapshot: Sendable, Codable, Equatable {
    public var branch: String
    public var base: String
    public var wip: String?

    public init(branch: String, base: String, wip: String? = nil) {
        self.branch = branch
        self.base = base
        self.wip = wip
    }

    public var tip: String { wip ?? base }
}

public struct MacCheckout: Sendable, Codable, Equatable {
    public var head: String
    public var branchWas: String?
    public var isUntouched: Bool?

    public init(head: String, branchWas: String? = nil) {
        self.head = head
        self.branchWas = branchWas
    }

    func untouched(by code: CodeSnapshot) -> Self? {
        guard code.wip == nil, head == "refs/heads/\(code.branch)", branchWas == code.base else { return nil }
        var same = self
        same.isUntouched = true
        return same
    }
}

public struct CrossingFile: Sendable, Codable, Equatable {
    public enum Kind: String, Sendable, Codable, CaseIterable { case conversation, key, cursor, seen }
    public var kind: Kind
    public var windowsPath: String
    public var macPath: String
    public var optional: Bool

    public init(kind: Kind, windowsPath: String, macPath: String, optional: Bool = false) {
        self.kind = kind
        self.windowsPath = windowsPath
        self.macPath = macPath
        self.optional = optional
    }
}

public enum CrossingError: Error, Sendable, Equatable, CustomStringConvertible {
    case refused(String, twin: Bool)
    case failed(CrossingStep, String)
    case failedBack(ReturnStep, String)
    case cancelled

    public var holdsTheOthers: Bool {
        if case .refused = self { return false }
        return true
    }

    public var description: String {
        switch self {
        case .refused(let why, _): why
        case .failed(let step, let why): "\(step.title): \(why)"
        case .failedBack(let step, let why): "\(step.title): \(why)"
        case .cancelled: "Cancelado"
        }
    }
}

public struct CrossingRecord: Sendable, Codable, Equatable {
    public enum Phase: String, Sendable, Codable, CaseIterable {
        case crossing
        case arrived
        case returning
    }

    public var agent: CrossingAgent
    public var phase: Phase
    public var done: [CrossingStep] = []
    public var seatToken: String?
    public var code: CodeSnapshot?
    public var macCheckout: MacCheckout?
    public var files: [CrossingFile] = []
    public var moved: [CrossingFile.Kind] = []
    public var macHandle: String?
    public var startedAt: Date
    public var arrivedAt: Date?
    public var warnings: [String] = []
    public var back: WayBack?
    public var undone: [CrossingStep]?
    var options: [String]?
    var stopAsked: Bool?
    var mayWake: Bool?

    public init(agent: CrossingAgent, startedAt: Date = Date()) {
        self.agent = agent
        self.phase = .crossing
        self.startedAt = startedAt
    }
}

extension CrossingRecord {
    public init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        agent = try c.decode(CrossingAgent.self, forKey: .agent)
        phase = try c.decode(Phase.self, forKey: .phase)
        done = try c.decode([Lenient<CrossingStep>].self, forKey: .done).values()
        seatToken = try c.decodeIfPresent(String.self, forKey: .seatToken)
        code = try c.decodeIfPresent(CodeSnapshot.self, forKey: .code)
        macCheckout = try c.decodeIfPresent(MacCheckout.self, forKey: .macCheckout)
        files = try c.decode([CrossingFile].self, forKey: .files)
        moved = try c.decode([CrossingFile.Kind].self, forKey: .moved)
        macHandle = try c.decodeIfPresent(String.self, forKey: .macHandle)
        startedAt = try c.decode(Date.self, forKey: .startedAt)
        arrivedAt = try c.decodeIfPresent(Date.self, forKey: .arrivedAt)
        warnings = try c.decode([String].self, forKey: .warnings)
        back = try c.decodeIfPresent(WayBack.self, forKey: .back)
        undone = try c.decodeIfPresent([Lenient<CrossingStep>].self, forKey: .undone)?.values()
        options = try c.decodeIfPresent([String].self, forKey: .options)
        stopAsked = try c.decodeIfPresent(Bool.self, forKey: .stopAsked)
        mayWake = try c.decodeIfPresent(Bool.self, forKey: .mayWake)
    }

    public var lastStepDone: CrossingStep? { done.last { $0 != .preflight } }

    public var partlyUndone: Bool { (undone ?? []).contains { $0 != .preflight } }

    public func brought(_ here: Agent) -> Bool {
        if here.isInTerminal { return false }
        if !here.claudeSessionID.isEmpty, here.claudeSessionID == agent.sessionID { return true }
        guard let macHandle, !macHandle.isEmpty else { return false }
        return here.block == Agent.macSessionPrefix + macHandle
    }

    public static func migrated(_ macAgents: [Agent], arrived: [CrossingRecord]) -> [(agent: Agent, record: CrossingRecord)] {
        macAgents.compactMap { here in arrived.first { $0.brought(here) }.map { (here, $0) } }
    }
}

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

    private var kept: [String] {
        let names = (try? FileManager.default.contentsOfDirectory(atPath: folder.path)) ?? []
        return names.filter { $0.hasSuffix(".json") }.map { String($0.dropLast(5)) }
    }

    public func all() -> [CrossingRecord] { kept.compactMap(load) }

    public var unreadLine: String? {
        switch kept.count(where: { load($0) == nil }) {
        case 0: nil
        case 1: "Não consigo ler uma mudança guardada neste Mac, e não mexi nela. Se voltou a uma versão antiga da Bridge, atualize-a."
        case let many: "Não consigo ler \(many) mudanças guardadas neste Mac, e não mexi nelas. Se voltou a uma versão antiga da Bridge, atualize-a."
        }
    }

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

public enum CrossingEvent: Sendable, Equatable {
    case step(CrossingStep)
    case stepDone(CrossingStep)
    case undoing(CrossingStep)
    case arrived(CrossingRecord)
    case returned(CrossingError, undoProblems: [String])
}
