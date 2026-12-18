import Foundation

public struct Agent: Sendable, Codable, Equatable, Identifiable {
    public var pid: Int
    public var block: String
    public var claudeSessionID: String
    public var cwd: String
    public var args: String
    public var source: String?
    public var runningSeconds: Int?
    public var sessionName: String?
    public var shown: BackgroundSession.Shown?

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
        shown = session.shown
    }

    public init?(terminalSession session: BackgroundSession) {
        guard session.kind == .interactive, let pid = session.pid, session.state != .failed, session.state != .stopped else { return nil }
        self.init(
            pid: pid, block: Self.terminalSessionPrefix + (session.shortID ?? String(pid)), claudeSessionID: session.sessionID ?? "",
            cwd: session.cwd, args: "", source: "terminal", runningSeconds: max(0, Int(Date().timeIntervalSince(session.startedAt))),
            sessionName: session.name)
        shown = session.shown
    }

    public var isInTerminal: Bool { block.hasPrefix(Self.terminalSessionPrefix) }

    enum CodingKeys: String, CodingKey {
        case pid, block, claudeSessionID, cwd, args, source, runningSeconds, sessionName
    }

    enum BeforeT2337Keys: String, CodingKey {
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
        sessionName = try keys.decodeIfPresent(String.self, forKey: .sessionName) ?? old.decodeIfPresent(String.self, forKey: .sessionName)
    }

    public var displayCwd: String {
        let parts = cwd.split(separator: "/", omittingEmptySubsequences: true)
        guard parts.count >= 2, parts[0] == "home" || parts[0] == "Users" else { return cwd }
        return parts.count == 2 ? "~" : "~/" + parts[2...].joined(separator: "/")
    }

    public init(
        pid: Int, block: String, claudeSessionID: String, cwd: String, args: String,
        source: String? = nil, runningSeconds: Int? = nil, sessionName: String? = nil
    ) {
        self.pid = pid
        self.block = block
        self.claudeSessionID = claudeSessionID
        self.cwd = cwd
        self.args = args
        self.source = source
        self.runningSeconds = runningSeconds
        self.sessionName = sessionName
    }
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
