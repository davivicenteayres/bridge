import BuildGateCore
import Foundation

/// Agents the owner allowed to ask for builds, per channel and per key. Adding one takes his finger.
public struct AgentAllowlist: Sendable {
    public struct Entry: Sendable, Equatable, Codable {
        public var channel: String
        public var handle: String
        public var pk: String
        public var approvedAt: Date

        public init(channel: String, handle: String, pk: String, approvedAt: Date = Date()) {
            self.channel = channel
            self.handle = handle
            self.pk = pk
            self.approvedAt = approvedAt
        }
    }

    public let url: URL

    public init(url: URL = AgentAllowlist.defaultURL) { self.url = url }

    public static var defaultURL: URL {
        URL.applicationSupportDirectory.appending(path: "KiwiBridge/build-agents.json")
    }

    public func load() -> [Entry] {
        guard let data = try? Data(contentsOf: url) else { return [] }
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        return (try? decoder.decode([Entry].self, from: data)) ?? []
    }

    /// The key decides; the handle is only for showing. A key allowed in another channel doesn't count here.
    public func isAllowed(channel: String, pk: String) -> Bool {
        load().contains { $0.channel == channel && $0.pk == pk }
    }

    public func add(_ entry: Entry) throws {
        var entries = load().filter { !($0.channel == entry.channel && $0.pk == entry.pk) }
        entries.append(entry)
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        let encoder = JSONEncoder()
        encoder.dateEncodingStrategy = .iso8601
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        try encoder.encode(entries).write(to: url, options: .atomic)
        // Only the owner reads or changes it.
        try FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: url.path)
    }
}
