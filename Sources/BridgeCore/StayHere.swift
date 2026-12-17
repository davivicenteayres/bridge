import Foundation

public struct StayHereList: Sendable, Equatable, Codable {
    public struct Entry: Sendable, Equatable, Codable, Identifiable {
        public var path: String
        public var addedAt: Date

        public var id: String { path }

        public init(path: String, addedAt: Date = Date()) {
            self.path = path
            self.addedAt = addedAt
        }
    }

    public var version = 1
    public var entries: [Entry]

    public init(entries: [Entry] = []) { self.entries = entries }

    public func covering(macPath path: String) -> Entry? {
        let candidates = Self.forms(of: path)
        return entries.first { entry in
            let marked = Self.forms(of: entry.path)
            return candidates.contains { c in marked.contains { m in Self.isInside(c, m) } }
        }
    }

    public func refusal(handle: String, macFolder: String, destination: String = "Windows") -> String? {
        guard let entry = covering(macPath: macFolder) else { return nil }
        return "O \(handle) trabalha em \(Self.displayPath(entry.path)), marcado como \"nunca sai daqui\": "
            + "nem os arquivos nem a conversa dele vão pro \(destination). Ele fica neste Mac."
    }

    public func eloRefusal(handle: String, macFolder: String) -> String? {
        guard covering(macPath: macFolder) != nil else { return nil }
        return "O \(handle) trabalha numa pasta marcada como \"nunca sai daqui\" no Mac: "
            + "nem os arquivos nem a conversa dele vão pro Windows."
    }

    @discardableResult
    public mutating func add(_ path: String, at date: Date = Date()) -> Bool {
        let clean = Self.standardized(path)
        guard covering(macPath: clean) == nil else { return false }
        entries.removeAll { entry in Self.forms(of: entry.path).contains { c in Self.forms(of: clean).contains { Self.isInside(c, $0) } } }
        entries.append(Entry(path: clean, addedAt: date))
        entries.sort { $0.path.localizedStandardCompare($1.path) == .orderedAscending }
        return true
    }

    public mutating func remove(_ path: String) {
        entries.removeAll { $0.path == path }
    }

    static func standardized(_ path: String) -> String {
        let expanded = (path as NSString).expandingTildeInPath
        let clean = (expanded as NSString).standardizingPath
        return clean.count > 1 && clean.hasSuffix("/") ? String(clean.dropLast()) : clean
    }

    static func forms(of path: String) -> Set<String> {
        let plain = standardized(path)
        return [plain.lowercased(), resolved(plain).lowercased()]
    }

    static func resolved(_ path: String) -> String {
        guard path.hasPrefix("/") else { return path }
        var head = path
        var tail: [String] = []
        while head != "/", !FileManager.default.fileExists(atPath: head) {
            tail.insert((head as NSString).lastPathComponent, at: 0)
            head = (head as NSString).deletingLastPathComponent
        }
        guard let real = realpath(head, nil) else { return path }
        defer { free(real) }
        let base = String(cString: real)
        return tail.isEmpty ? base : (base == "/" ? "" : base) + "/" + tail.joined(separator: "/")
    }

    static func isInside(_ child: String, _ parent: String) -> Bool {
        guard parent.hasPrefix("/") else { return false }
        if child == parent || parent == "/" { return true }
        return child.hasPrefix(parent + "/")
    }

    public static func displayPath(_ path: String) -> String {
        let home = FileManager.default.homeDirectoryForCurrentUser.path
        if path == home { return "~" }
        return path.hasPrefix(home + "/") ? "~" + path.dropFirst(home.count) : path
    }
}

public struct StayHereStore: Sendable {
    public let url: URL

    public init(url: URL = StayHereStore.defaultURL) { self.url = url }

    public static var defaultURL: URL {
        URL.applicationSupportDirectory.appending(path: "KiwiBridge/stay-here.json")
    }

    public struct LoadError: Error, Equatable, CustomStringConvertible {
        public var why: String
        public var description: String {
            "Não consegui ler a lista de projetos que nunca saem daqui (\(why)). Por segurança, nenhum agente muda de computador até isso ser resolvido."
        }
    }

    public func load() throws(LoadError) -> StayHereList {
        guard FileManager.default.fileExists(atPath: url.path) else { return StayHereList() }
        do {
            let decoder = JSONDecoder()
            decoder.dateDecodingStrategy = .iso8601
            return try decoder.decode(StayHereList.self, from: Data(contentsOf: url))
        } catch {
            throw LoadError(why: error.localizedDescription)
        }
    }

    public func save(_ list: StayHereList) throws {
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        encoder.dateEncodingStrategy = .iso8601
        try encoder.encode(list).write(to: url, options: .atomic)
    }
}
