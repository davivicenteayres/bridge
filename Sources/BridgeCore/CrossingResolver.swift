import Foundation

public struct CrossingRefusal: Error, Sendable, Equatable {
    public var reason: String

    public init(_ reason: String) { self.reason = reason }
}

public protocol CrossingResolver: Sendable {
    func resolve(_ agent: Agent) async -> Result<CrossingAgent, CrossingRefusal>
}

public struct NoCrossingResolver: CrossingResolver {
    public static var reason: String { Words.Crossing.whereUnknown }

    public init() {}

    public func resolve(_ agent: Agent) async -> Result<CrossingAgent, CrossingRefusal> {
        .failure(CrossingRefusal(Self.reason))
    }
}
