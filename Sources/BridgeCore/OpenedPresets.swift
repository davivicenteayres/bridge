import Foundation

public struct OpenedPresets: Sendable {
    public struct Entry: Codable, Sendable, Equatable {
        public var preset: String
        public var openedAt: Double
        public var skipPermissions: Bool?
        public var readOutside: Bool?
    }

    static let kept = 500
    static let idLength = 8

    public let url: URL

    public init(url: URL = OpenedPresets.defaultURL) { self.url = url }

    public static var defaultURL: URL {
        URL.applicationSupportDirectory.appending(path: "KiwiBridge/opened-presets.json")
    }

    public func entries() -> [String: Entry] {
        guard let data = try? Data(contentsOf: url), let map = try? JSONDecoder().decode([String: Entry].self, from: data) else { return [:] }
        return map
    }

    public func load() -> [String: String] { entries().mapValues(\.preset) }

    @discardableResult
    public func remember(_ started: StartedSession, preset: Preset) -> Bool {
        remember(
            started.shortID, preset: preset.id, skipPermissions: preset.skipPermissions,
            readOutside: preset.readOutside && started.withoutReading == nil)
    }

    @discardableResult
    public func remember(_ shortID: String, preset: String, skipPermissions: Bool? = nil, readOutside: Bool? = nil, at now: Date = Date()) -> Bool {
        guard SessionAttach.isShortID(shortID) else { return false }
        var map = entries()
        map[shortID] = Entry(preset: preset, openedAt: now.timeIntervalSince1970, skipPermissions: skipPermissions, readOutside: readOutside)
        if map.count > Self.kept {
            let newest = map.sorted { ($0.value.openedAt, $0.key) > ($1.value.openedAt, $1.key) }.prefix(Self.kept)
            map = Dictionary(uniqueKeysWithValues: newest.map { ($0.key, $0.value) })
        }
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        do {
            try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
            try encoder.encode(map).write(to: url, options: .atomic)
            return true
        } catch {
            // The agent is already open: without the record, its preset comes from the name or the seat, as before.
            return false
        }
    }

    static func preset(of sessionID: String, in opened: [String: String]) -> String? {
        opened[String(sessionID.prefix(idLength))]
    }
}
