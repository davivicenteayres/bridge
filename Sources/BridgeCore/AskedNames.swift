import Foundation

public struct AskedNames: Sendable {
    private static let key = "askedOverElo"
    private let suite: String?

    public init(suite: String? = nil) { self.suite = suite }

    private var defaults: UserDefaults? { suite.map { UserDefaults(suiteName: $0) } ?? .standard }

    public func remember(_ sessionIDs: Set<String>) { defaults?.set(sessionIDs.sorted(), forKey: Self.key) }

    public func rule(now: Bool) -> TurnsRule {
        let seen = defaults?.stringArray(forKey: Self.key)
        defaults?.removeObject(forKey: Self.key)
        guard now else { return .wait }
        return seen.map { .stopAnyway(knowing: Set($0)) } ?? .now
    }
}
