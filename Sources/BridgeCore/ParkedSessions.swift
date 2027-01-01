import Foundation

public struct ParkedSeat: Sendable, Codable, Equatable {
    public var channel: String
    public var handle: String
    public var token: String?

    public init(channel: String, handle: String, token: String? = nil) {
        self.channel = channel
        self.handle = handle
        self.token = token
    }
}

public struct ParkedSession: Sendable, Codable, Equatable, Identifiable {
    public var sessionID: String
    public var shortID: String?
    public var name: String?
    public var cwd: String
    public var seat: ParkedSeat?
    public var options: [String]?

    public var id: String { sessionID }

    public init(sessionID: String, shortID: String? = nil, name: String? = nil, cwd: String, seat: ParkedSeat? = nil, options: [String]? = nil) {
        self.sessionID = sessionID
        self.shortID = shortID
        self.name = name
        self.cwd = cwd
        self.seat = seat
        self.options = options
    }

    public func resumeMessage(after opening: String) -> String {
        "\(opening) Você foi parado num ponto seguro e voltou de onde estava: confira se ficou algo pela metade."
    }
}

extension ParkedSession {
    static let withoutOptions = "voltou sem as opções dele: confira o modelo e as permissões"

    func lostOptions(among listed: [BackgroundSession]) -> Bool { options == nil && !listed.contains { $0.sessionID == sessionID } }

    func resume(after opening: String) -> SessionResume {
        SessionResume(sessionID: sessionID, folder: cwd, message: resumeMessage(after: opening), options: options ?? [], name: resumableName)
    }

    var resumableName: String? { name.flatMap { BackgroundSessions.keptNameProblem($0) == nil ? $0 : nil } }
}

public struct ParkedSessions: Sendable, Codable, Equatable {
    public var version: Int
    public var parkedAt: Date
    public var sessions: [ParkedSession]

    public static let currentVersion = 1

    public init(parkedAt: Date = Date(), sessions: [ParkedSession]) {
        self.version = Self.currentVersion
        self.parkedAt = parkedAt
        self.sessions = sessions
    }

    mutating func keep(_ now: ParkedSession) {
        guard let place = sessions.firstIndex(where: { $0.sessionID == now.sessionID }) else { return sessions.append(now) }
        let seat = sessions[place].seat
        sessions[place] = now
        if now.seat == nil { sessions[place].seat = seat }
    }
}

public protocol ParkedJournal: Sendable {
    func presence() async -> Bool?
    func load() async throws(ParkedSessionsError) -> ParkedSessions?
    func save(_ parked: ParkedSessions) async throws(ParkedSessionsError)
    func clear() async throws(ParkedSessionsError)
}

public struct ParkedSessionsStore: ParkedJournal {
    public let url: URL

    public init(url: URL = ParkedSessionsStore.defaultURL) { self.url = url }

    public static var macURL: URL { URL.applicationSupportDirectory.appending(path: "KiwiBridge/game-mode/mac-parked.json") }

    public static var defaultURL: URL {
        URL.applicationSupportDirectory.appending(path: "KiwiBridge/game-mode/windows-parked.json")
    }

    public var exists: Bool { FileManager.default.fileExists(atPath: url.path) }

    public func presence() async -> Bool? { exists }

    public func load() throws(ParkedSessionsError) -> ParkedSessions? {
        guard exists else { return nil }
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        guard let data = try? Data(contentsOf: url), let parked = try? decoder.decode(ParkedSessions.self, from: data),
            parked.version == ParkedSessions.currentVersion
        else { throw .unreadable(url.path) }
        return parked
    }

    public func save(_ parked: ParkedSessions) throws(ParkedSessionsError) {
        let fm = FileManager.default
        let dir = url.deletingLastPathComponent()
        let encoder = JSONEncoder()
        encoder.dateEncodingStrategy = .iso8601
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        do {
            try fm.createDirectory(at: dir, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
            try fm.setAttributes([.posixPermissions: 0o700], ofItemAtPath: dir.path)
            let data = try encoder.encode(parked)
            let temp = dir.appending(path: ".\(url.lastPathComponent).\(UUID().uuidString)")
            guard fm.createFile(atPath: temp.path, contents: data, attributes: [.posixPermissions: 0o600]) else {
                throw CocoaError(.fileWriteUnknown)
            }
            _ = try fm.replaceItemAt(url, withItemAt: temp, options: .usingNewMetadataOnly)
        } catch {
            throw .unwritable(url.path)
        }
    }

    public func clear() throws(ParkedSessionsError) {
        guard exists else { return }
        do { try FileManager.default.removeItem(at: url) } catch { throw .unwritable(url.path) }
    }
}

public enum ParkedSessionsError: Error, Sendable, Equatable, CustomStringConvertible {
    case unreadable(String)
    case unwritable(String)
    case windowsSilent(String)

    public var description: String {
        switch self {
        case .windowsSilent(let why): "O Windows não respondeu, então não sei quem está estacionado lá (\(why))."
        case .unreadable(let path): "Não consegui ler o diário de quem está estacionado (\(path)); nada foi retomado."
        case .unwritable(let path): "Não consegui gravar o diário de quem está estacionado (\(path))."
        }
    }
}

extension BackgroundSessions {
    public func seats() async -> Result<[ChannelSeat], SessionError> {
        let result = await run(.kiwi, ChannelSeats.arguments, in: nil, timeout: config.listTimeout)
        if let error = Self.error(result, doing: "A lista de assentos") { return .failure(error) }
        guard let seats = ChannelSeats.parse(result) else {
            return .failure(.failed("O kiwi do \(device.label) respondeu num formato que não conheço."))
        }
        return .success(seats.seats)
    }

    func giveOldSeatsBack(to back: [ParkedSession]) async -> [ParkedSession] {
        var left: [ParkedSession] = []
        for session in back {
            guard let seat = session.seat, seat.token != nil else { continue }
            let error = await bindSeat(seat, sessionID: session.sessionID, in: session.cwd)
            if let error, error != .claudeMissing { left.append(session) }
        }
        return left
    }

    public func bindSeat(_ seat: ParkedSeat, sessionID: String, in folder: String) async -> SessionError? {
        guard let token = seat.token, CrossingAgent.isToken(token) else { return .invalid("Assento de @\(seat.handle) sem token.") }
        if let problem = Self.seatProblem(seat) ?? folderProblem(folder) { return .invalid(problem) }
        guard Self.isValidSessionID(sessionID) else { return .invalid("Agente inválido: \(sessionID)") }
        let arguments = ["-c", seat.channel, "--as", seat.handle, "seat", "bind", "--harness", "claude", "--session", sessionID]
        return Self.error(
            await run(.kiwi, arguments, in: folder, seatToken: token, timeout: config.stopTimeout), doing: "Devolver o assento de @\(seat.handle)",
            folder: folder)
    }

    static func seatProblem(_ seat: ParkedSeat) -> String? {
        isValidShortID(seat.channel) && isValidShortID(seat.handle) ? nil : "Assento inválido: \(seat.channel) @\(seat.handle)"
    }
}
