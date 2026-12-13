import Foundation

public struct CrossingRefusal: Error, Sendable, Equatable {
    public var reason: String

    public init(_ reason: String) { self.reason = reason }
}

public protocol CrossingResolver: Sendable {
    func resolve(_ agent: Agent, seat: ChannelSeat?) async -> Result<CrossingAgent, CrossingRefusal>
}

public struct NoCrossingResolver: CrossingResolver {
    public static let reason = "a Bridge ainda não sabe em que canal e em que pasta do Mac ele continua."

    public init() {}

    public func resolve(_ agent: Agent, seat: ChannelSeat?) async -> Result<CrossingAgent, CrossingRefusal> {
        .failure(CrossingRefusal(Self.reason))
    }
}
