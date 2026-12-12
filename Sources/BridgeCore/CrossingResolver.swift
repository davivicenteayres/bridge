import Foundation

/// Why an agent the app lists can't be handed to the engine, in Portuguese, for the screen.
public struct CrossingRefusal: Error, Sendable, Equatable {
    public var reason: String

    public init(_ reason: String) { self.reason = reason }
}

/// Turns an agent the app lists on the Windows into what the engine moves (`CrossingAgent`): its
/// name and channel there, the channel's code and room, the channel's name on the Mac, the folder of
/// the same repo here and the preset it was started from. The Ponte asks it for every agent before
/// showing the plan, so it only reads: nothing is changed on either computer.
public protocol CrossingResolver: Sendable {
    /// `seat` is what Channels says of the agent on the Windows (`WindowsBridge.channelSeats()`), when
    /// Channels is there.
    func resolve(_ agent: Agent, seat: ChannelSeat?) async -> Result<CrossingAgent, CrossingRefusal>
}

/// Until the live resolver exists (T1068): every agent is refused, with the reason on screen.
public struct NoCrossingResolver: CrossingResolver {
    public static let reason = "a Bridge ainda não sabe em que canal e em que pasta do Mac ele continua."

    public init() {}

    public func resolve(_ agent: Agent, seat: ChannelSeat?) async -> Result<CrossingAgent, CrossingRefusal> {
        .failure(CrossingRefusal(Self.reason))
    }
}
