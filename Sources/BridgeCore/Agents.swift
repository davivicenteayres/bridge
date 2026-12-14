import Foundation

public struct Agent: Sendable, Codable, Equatable, Identifiable {
    public var pid: Int
    public var block: String
    public var claudeSessionID: String
    public var cwd: String
    public var args: String
    public var source: String?
    public var runningSeconds: Int?
    public var rexSessionID: String?
    public var rexSession: String?
    public var rexWindowID: String?
    public var rexWindow: String?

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
            runningSeconds: session.pid == nil ? nil : max(0, Int(Date().timeIntervalSince(session.startedAt))), rexWindow: session.name)
    }

    public init?(terminalSession session: BackgroundSession) {
        guard session.kind == .interactive, let pid = session.pid, session.state != .failed, session.state != .stopped else { return nil }
        self.init(
            pid: pid, block: Self.terminalSessionPrefix + (session.shortID ?? String(pid)), claudeSessionID: session.sessionID ?? "",
            cwd: session.cwd, args: "", source: "terminal", runningSeconds: max(0, Int(Date().timeIntervalSince(session.startedAt))),
            rexWindow: session.name)
    }

    public var isInTerminal: Bool { block.hasPrefix(Self.terminalSessionPrefix) }

    public var displayCwd: String {
        let parts = cwd.split(separator: "/", omittingEmptySubsequences: true)
        guard parts.count >= 2, parts[0] == "home" || parts[0] == "Users" else { return cwd }
        return parts.count == 2 ? "~" : "~/" + parts[2...].joined(separator: "/")
    }

    public init(
        pid: Int, block: String, claudeSessionID: String, cwd: String, args: String,
        source: String? = nil, runningSeconds: Int? = nil,
        rexSessionID: String? = nil, rexSession: String? = nil, rexWindowID: String? = nil, rexWindow: String? = nil
    ) {
        self.pid = pid
        self.block = block
        self.claudeSessionID = claudeSessionID
        self.cwd = cwd
        self.args = args
        self.source = source
        self.runningSeconds = runningSeconds
        self.rexSessionID = rexSessionID
        self.rexSession = rexSession
        self.rexWindowID = rexWindowID
        self.rexWindow = rexWindow
    }
}

public struct AgentGroup: Sendable, Equatable, Identifiable {
    public var rexSessionID: String?
    public var name: String
    public var agents: [Agent]

    public var id: String { rexSessionID ?? "name:\(name)" }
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
            let name = agent.rexSession.flatMap { $0.isEmpty ? nil : $0 } ?? agent.project
            let sessionID = agent.rexSessionID.flatMap { $0.isEmpty ? nil : $0 }
            let key = sessionID ?? "name:\(name)"
            if byKey[key] == nil {
                order.append(key)
                byKey[key] = AgentGroup(rexSessionID: sessionID, name: name, agents: [])
            }
            byKey[key]!.agents.append(agent)
        }
        return order.compactMap { byKey[$0] }
            .map { group in
                var g = group
                g.agents.sort { ($0.rexWindow ?? $0.args, $0.pid) < ($1.rexWindow ?? $1.args, $1.pid) }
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
