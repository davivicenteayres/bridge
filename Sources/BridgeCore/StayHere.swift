import Foundation

// Projects marked "nunca sai daqui" (T962, spec #689): neither the files nor the conversation of an
// agent working in one of them go to another computer. The person marks folders on the Mac (Ajustes);
// the Ponte asks `StayHereList.refusal(...)` before moving an agent and, when there's a reason,
// doesn't move it and says why.
//
// It errs on the side of refusing: paths are compared without case (APFS usually ignores it) and
// with symlinks resolved both ways, and a list that can't be read refuses every move.

/// The folders on this Mac whose agents never leave it.
public struct StayHereList: Sendable, Equatable, Codable {
    public struct Entry: Sendable, Equatable, Codable, Identifiable {
        /// Absolute, as the person picked it.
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

    /// The marked folder that holds `path` (the folder itself or anything inside it), if any.
    public func covering(macPath path: String) -> Entry? {
        let candidates = Self.forms(of: path)
        return entries.first { entry in
            let marked = Self.forms(of: entry.path)
            return candidates.contains { c in marked.contains { m in Self.isInside(c, m) } }
        }
    }

    /// Why an agent working in `macFolder` can't go to `destination`, in Portuguese; nil when it can.
    /// `handle` is how the screen names the agent (`b1`, `@hearty-hare`).
    public func refusal(handle: String, macFolder: String, destination: String = "Windows") -> String? {
        guard let entry = covering(macPath: macFolder) else { return nil }
        return "O \(handle) trabalha em \(Self.displayPath(entry.path)), marcado como \"nunca sai daqui\": "
            + "nem os arquivos nem a conversa dele vão pro \(destination). Ele fica neste Mac."
    }

    /// Adds a folder. Adding one inside a marked folder, or one already marked, changes nothing.
    /// Returns false when it was already covered.
    @discardableResult
    public mutating func add(_ path: String, at date: Date = Date()) -> Bool {
        let clean = Self.standardized(path)
        guard covering(macPath: clean) == nil else { return false }
        // A new parent makes its marked children redundant.
        entries.removeAll { entry in Self.forms(of: entry.path).contains { c in Self.forms(of: clean).contains { Self.isInside(c, $0) } } }
        entries.append(Entry(path: clean, addedAt: date))
        entries.sort { $0.path.localizedStandardCompare($1.path) == .orderedAscending }
        return true
    }

    public mutating func remove(_ path: String) {
        entries.removeAll { $0.path == path }
    }

    // MARK: - Paths

    /// `~` expanded, `.`/`..` and trailing slashes gone.
    static func standardized(_ path: String) -> String {
        let expanded = (path as NSString).expandingTildeInPath
        let clean = (expanded as NSString).standardizingPath
        return clean.count > 1 && clean.hasSuffix("/") ? String(clean.dropLast()) : clean
    }

    /// The path as given and with symlinks resolved (`/tmp` → `/private/tmp`), lowercased.
    static func forms(of path: String) -> Set<String> {
        let plain = standardized(path)
        return [plain.lowercased(), resolved(plain).lowercased()]
    }

    /// Symlinks resolved even when the end of the path doesn't exist (yet): the longest part that
    /// exists goes through `realpath`, and the rest is put back.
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

    /// `child` is `parent` or inside it, on a folder boundary (`/a/bc` is not inside `/a/b`).
    static func isInside(_ child: String, _ parent: String) -> Bool {
        guard parent.hasPrefix("/") else { return false }
        if child == parent || parent == "/" { return true }
        return child.hasPrefix(parent + "/")
    }

    /// `~/work/x` instead of `/Users/…/work/x`, for the screen.
    public static func displayPath(_ path: String) -> String {
        let home = FileManager.default.homeDirectoryForCurrentUser.path
        if path == home { return "~" }
        return path.hasPrefix(home + "/") ? "~" + path.dropFirst(home.count) : path
    }
}

/// `~/Library/Application Support/KiwiBridge/stay-here.json`.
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

    /// No file means nothing marked. A file that can't be read is an error: the Ponte then refuses
    /// every move, since it can't know which projects are protected.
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
