import Foundation

public struct Agent: Sendable, Codable, Equatable, Identifiable {
    public var pid: Int
    public var block: String
    public var claudeSessionID: String
    public var cwd: String
    public var args: String
    public var source: String?
    public var runningSeconds: Int?
    public var groupID: String?
    public var groupName: String?
    public var tabID: String?
    public var sessionName: String?

    public var id: String { block }

    public var project: String {
        if isWindowsPath {
            let parts = cwd.split(whereSeparator: { $0 == "\\" || $0 == "/" })
            if parts.count >= 5, parts[1].lowercased() == "users", parts[3].lowercased() == "code" {
                return parts[4...].joined(separator: "/")
            }
            return parts.count > 1 ? parts.last.map(String.init) ?? cwd : cwd
        }
        let parts = cwd.split(separator: "/", omittingEmptySubsequences: true)
        if parts.count >= 4, parts[0] == "home", parts[2] == "code" {
            return parts[3...].joined(separator: "/")
        }
        return parts.last.map(String.init) ?? cwd
    }

    public var isWindowsPath: Bool {
        let chars = Array(cwd)
        return chars.count >= 3 && chars[0].isASCII && chars[0].isLetter && chars[1] == ":" && chars[2] == "\\"
    }

    public static let windowsSessionPrefix = "win-bg:"
    public static let macSessionPrefix = "mac-bg:"
    public static let terminalSessionPrefix = "mac-term:"

    public init?(session: BackgroundSession, on device: SessionDevice) {
        guard session.kind == .background, let sessionID = session.sessionID, session.state != .failed, session.state != .stopped
        else { return nil }
        let prefix = device == .mac ? Self.macSessionPrefix : Self.windowsSessionPrefix
        self.init(
            pid: session.pid ?? 0, block: prefix + (session.shortID ?? sessionID), claudeSessionID: sessionID,
            cwd: session.cwd, args: "", source: "claude --bg",
            runningSeconds: session.pid == nil ? nil : max(0, Int(Date().timeIntervalSince(session.startedAt))), sessionName: session.name)
    }

    public init?(terminalSession session: BackgroundSession) {
        guard session.kind == .interactive, let pid = session.pid, session.state != .failed, session.state != .stopped else { return nil }
        self.init(
            pid: pid, block: Self.terminalSessionPrefix + (session.shortID ?? String(pid)), claudeSessionID: session.sessionID ?? "",
            cwd: session.cwd, args: "", source: "terminal", runningSeconds: max(0, Int(Date().timeIntervalSince(session.startedAt))),
            sessionName: session.name)
    }

    public var isInTerminal: Bool { block.hasPrefix(Self.terminalSessionPrefix) }

    enum CodingKeys: String, CodingKey {
        case pid, block, claudeSessionID, cwd, args, source, runningSeconds, groupID, groupName, tabID, sessionName
    }

    enum BeforeT2337Keys: String, CodingKey {
        case groupID = "rexSessionID"
        case groupName = "rexSession"
        case tabID = "rexWindowID"
        case sessionName = "rexWindow"
    }

    public init(from decoder: any Decoder) throws {
        let keys = try decoder.container(keyedBy: CodingKeys.self)
        let old = try decoder.container(keyedBy: BeforeT2337Keys.self)
        pid = try keys.decode(Int.self, forKey: .pid)
        block = try keys.decode(String.self, forKey: .block)
        claudeSessionID = try keys.decode(String.self, forKey: .claudeSessionID)
        cwd = try keys.decode(String.self, forKey: .cwd)
        args = try keys.decode(String.self, forKey: .args)
        source = try keys.decodeIfPresent(String.self, forKey: .source)
        runningSeconds = try keys.decodeIfPresent(Int.self, forKey: .runningSeconds)
        groupID = try keys.decodeIfPresent(String.self, forKey: .groupID) ?? old.decodeIfPresent(String.self, forKey: .groupID)
        groupName = try keys.decodeIfPresent(String.self, forKey: .groupName) ?? old.decodeIfPresent(String.self, forKey: .groupName)
        tabID = try keys.decodeIfPresent(String.self, forKey: .tabID) ?? old.decodeIfPresent(String.self, forKey: .tabID)
        sessionName = try keys.decodeIfPresent(String.self, forKey: .sessionName) ?? old.decodeIfPresent(String.self, forKey: .sessionName)
    }

    public var displayCwd: String {
        let parts = cwd.split(separator: "/", omittingEmptySubsequences: true)
        guard parts.count >= 2, parts[0] == "home" || parts[0] == "Users" else { return cwd }
        return parts.count == 2 ? "~" : "~/" + parts[2...].joined(separator: "/")
    }

    public init(
        pid: Int, block: String, claudeSessionID: String, cwd: String, args: String,
        source: String? = nil, runningSeconds: Int? = nil,
        groupID: String? = nil, groupName: String? = nil, tabID: String? = nil, sessionName: String? = nil
    ) {
        self.pid = pid
        self.block = block
        self.claudeSessionID = claudeSessionID
        self.cwd = cwd
        self.args = args
        self.source = source
        self.runningSeconds = runningSeconds
        self.groupID = groupID
        self.groupName = groupName
        self.tabID = tabID
        self.sessionName = sessionName
    }
}

public struct AgentGroup: Sendable, Equatable, Identifiable {
    public var groupID: String?
    public var name: String
    public var agents: [Agent]

    public var id: String { groupID ?? "name:\(name)" }
}

public struct AgentList: Sendable, Equatable {
    public var agents: [Agent]
    public var problems: [String]
    public var checkedAt: Date

    public init(agents: [Agent], problems: [String] = [], checkedAt: Date = Date()) {
        self.agents = agents
        self.problems = problems
        self.checkedAt = checkedAt
    }

    public var groups: [AgentGroup] {
        var order: [String] = []
        var byKey: [String: AgentGroup] = [:]
        for agent in agents {
            let name = agent.groupName.flatMap { $0.isEmpty ? nil : $0 } ?? agent.project
            let sessionID = agent.groupID.flatMap { $0.isEmpty ? nil : $0 }
            let key = sessionID ?? "name:\(name)"
            if byKey[key] == nil {
                order.append(key)
                byKey[key] = AgentGroup(groupID: sessionID, name: name, agents: [])
            }
            byKey[key]!.agents.append(agent)
        }
        return order.compactMap { byKey[$0] }
            .map { group in
                var g = group
                g.agents.sort { ($0.sessionName ?? $0.args, $0.pid) < ($1.sessionName ?? $1.args, $1.pid) }
                return g
            }
            .sorted { $0.name.localizedStandardCompare($1.name) == .orderedAscending }
    }
}

public struct SessionGroups: Sendable, Equatable {
    public var agents: [Agent]
    public var inTerminal: [Agent]
    public var others: [BackgroundSession]

    public init(_ sessions: [BackgroundSession], on device: SessionDevice) {
        agents = sessions.compactMap { Agent(session: $0, on: device) }
        inTerminal = device == .mac ? sessions.compactMap(Agent.init(terminalSession:)) : []
        others = sessions.filter { $0.kind == .background && Agent(session: $0, on: device) == nil }
    }
}
