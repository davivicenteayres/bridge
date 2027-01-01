import Foundation

public enum ReturnState: String, Sendable, Codable, Equatable, CaseIterable {
    case returned
    case notSeen
    case pending
}

public struct GameModeAgent: Sendable, Codable, Equatable, Identifiable {
    public var agent: Agent
    public var state: ReturnState

    public var id: String { agent.claudeSessionID.isEmpty ? agent.block : agent.claudeSessionID }

    public init(agent: Agent, state: ReturnState) {
        self.agent = agent
        self.state = state
    }
}

public struct GameModeSession: Sendable, Codable, Equatable, Identifiable {
    public var id: String
    public var startedAt: Date
    public var endedAt: Date?
    public var endedWithoutRestore: Bool
    public var agents: [GameModeAgent]

    public var returnedCount: Int { agents.count { $0.state == .returned } }
    public var isOpen: Bool { endedAt == nil && !endedWithoutRestore }

    public init(id: String, startedAt: Date, endedAt: Date?, endedWithoutRestore: Bool = false, agents: [GameModeAgent]) {
        self.id = id
        self.startedAt = startedAt
        self.endedAt = endedAt
        self.endedWithoutRestore = endedWithoutRestore
        self.agents = agents
    }

    enum CodingKeys: String, CodingKey { case id, startedAt, endedAt, endedWithoutRestore, agents }

    public init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        startedAt = try c.decode(Date.self, forKey: .startedAt)
        endedAt = try c.decodeIfPresent(Date.self, forKey: .endedAt)
        endedWithoutRestore = try c.decodeIfPresent(Bool.self, forKey: .endedWithoutRestore) ?? false
        agents = try c.decode([GameModeAgent].self, forKey: .agents)
    }
}

public struct GameHistory: Sendable, Equatable {
    public var sessions: [GameModeSession]
    public var problems: [String]
    public var checkedAt: Date

    public init(sessions: [GameModeSession], problems: [String] = [], checkedAt: Date = Date()) {
        self.sessions = sessions
        self.problems = problems
        self.checkedAt = checkedAt
    }
}

extension WindowsBridge {
    public func gameHistory(now: Date = Date()) async -> GameHistory {
        guard let history = config.historyStore else { return GameHistory(sessions: []) }
        var problems: [String] = []
        if let parked = config.parkedStore, await parked.presence() == false {
            do {
                try history.closeOpen(at: now)
            } catch {
                problems.append("Não consegui fechar as entradas abertas do histórico: \(error.localizedDescription)")
            }
        }
        return GameHistory(sessions: history.load(), problems: problems)
    }
}

public struct GameHistoryStore: Sendable {
    public let url: URL
    public static let limit = 50

    public init(url: URL = GameHistoryStore.defaultURL) { self.url = url }

    public static var defaultURL: URL {
        URL.applicationSupportDirectory.appending(path: "KiwiBridge/game-history.json")
    }

    public func load() -> [GameModeSession] {
        guard let data = try? Data(contentsOf: url) else { return [] }
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        return (try? decoder.decode([GameModeSession].self, from: data)) ?? []
    }

    public func save(_ sessions: [GameModeSession]) throws {
        let fm = FileManager.default
        let folder = url.deletingLastPathComponent()
        try fm.createDirectory(at: folder, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        let encoder = JSONEncoder()
        encoder.dateEncodingStrategy = .iso8601
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        let temp = folder.appending(path: ".\(url.lastPathComponent).\(UUID().uuidString)")
        guard fm.createFile(atPath: temp.path, contents: try encoder.encode(sessions), attributes: [.posixPermissions: 0o600]) else {
            throw CocoaError(.fileWriteUnknown)
        }
        _ = try fm.replaceItemAt(url, withItemAt: temp, options: .usingNewMetadataOnly)
    }

    public func recordPark(_ parked: ParkedSessions) throws {
        var sessions = load()
        let id = Self.id(parked.parkedAt)
        let agents = parked.sessions.map { GameModeAgent(agent: Agent(parked: $0), state: .pending) }
        if let index = sessions.firstIndex(where: { $0.id == id }) {
            let known = Set(sessions[index].agents.map(\.id))
            sessions[index].agents += agents.filter { !known.contains($0.id) }
            sessions[index].endedAt = nil
        } else {
            for index in sessions.indices where sessions[index].isOpen { sessions[index].endedWithoutRestore = true }
            sessions.append(GameModeSession(id: id, startedAt: parked.parkedAt, endedAt: nil, agents: agents))
        }
        try save(Array(sessions.sorted { $0.startedAt > $1.startedAt }.prefix(Self.limit)))
    }

    public func recordReturn(parkedAt: Date, back: Set<String>, everyoneBack: Bool, at: Date = Date()) throws {
        var sessions = load()
        guard let index = sessions.firstIndex(where: { $0.id == Self.id(parkedAt) }) else { return }
        for agent in sessions[index].agents.indices where back.contains(sessions[index].agents[agent].id) {
            sessions[index].agents[agent].state = .returned
        }
        if everyoneBack { sessions[index].endedAt = at }
        try save(sessions)
    }

    public func closeOpen(at: Date) throws {
        var sessions = load()
        var changed = false
        for index in sessions.indices where sessions[index].isOpen {
            sessions[index].endedAt = max(at, sessions[index].startedAt)
            for agent in sessions[index].agents.indices where sessions[index].agents[agent].state == .pending {
                sessions[index].agents[agent].state = .notSeen
            }
            changed = true
        }
        if changed { try save(sessions) }
    }

    static func id(_ date: Date) -> String { "parked-\(Int(date.timeIntervalSince1970.rounded(.down)))" }
}

extension Agent {
    init(parked: ParkedSession) {
        self.init(
            pid: 0, block: Self.windowsSessionPrefix + (parked.shortID ?? parked.sessionID), claudeSessionID: parked.sessionID,
            cwd: parked.cwd, args: "", source: "claude --bg", sessionName: parked.name)
    }
}
