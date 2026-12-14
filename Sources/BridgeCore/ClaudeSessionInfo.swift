import Foundation

public struct ClaudeSessionInfo: Sendable, Equatable, Decodable {
    public var pid: Int?
    public var sessionId: String?
    public var cwd: String?
    public var status: String?
    public var name: String?

    public init(pid: Int? = nil, sessionId: String? = nil, cwd: String? = nil, status: String? = nil, name: String? = nil) {
        self.pid = pid
        self.sessionId = sessionId
        self.cwd = cwd
        self.status = status
        self.name = name
    }

    public var isIdle: Bool { status == "idle" }

    public static var defaultFolder: URL {
        FileManager.default.homeDirectoryForCurrentUser.appending(path: ".claude/sessions")
    }

    public static func read(pid: Int, in folder: URL = defaultFolder) -> ClaudeSessionInfo? {
        guard let data = try? Data(contentsOf: folder.appending(path: "\(pid).json")),
            let info = try? JSONDecoder().decode(ClaudeSessionInfo.self, from: data),
            info.pid == nil || info.pid == pid
        else { return nil }
        return info
    }

    public static func all(in folder: URL = defaultFolder) -> [Int: ClaudeSessionInfo] {
        let names = (try? FileManager.default.contentsOfDirectory(atPath: folder.path)) ?? []
        var out: [Int: ClaudeSessionInfo] = [:]
        for name in names where name.hasSuffix(".json") {
            guard let pid = Int(name.dropLast(5)), let info = read(pid: pid, in: folder) else { continue }
            out[pid] = info
        }
        return out
    }
}
