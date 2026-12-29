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

public enum WindowsSeatsRead: Sendable, Equatable {
    case off
    case read(ChannelSeats)
    case unreadable(String)

    public var seats: ChannelSeats? {
        if case .read(let seats) = self { return seats }
        return nil
    }

    public var refusal: CrossingRefusal? {
        guard case .unreadable(let why) = self else { return nil }
        return CrossingRefusal("não consegui ler os assentos do Windows (\(why)): ninguém muda de computador por enquanto")
    }

    public func seat(of agent: Agent) -> ChannelSeat? { seats?.seat(of: agent) }

    public func resolve(
        _ agent: Agent, with resolver: (Agent, ChannelSeat?) async -> Result<CrossingAgent, CrossingRefusal>
    ) async -> Result<CrossingAgent, CrossingRefusal> {
        if let refusal { return .failure(refusal) }
        if let seats, NativeCrossingOps.inManyChannels(seats.seats, agent.claudeSessionID) {
            return .failure(CrossingRefusal("está em mais de um canal do Channels no Windows, e a Bridge só sabe levar um"))
        }
        return await resolver(agent, seat(of: agent))
    }

    public func live(among sessions: [BackgroundSession]) -> WindowsSeatsRead {
        guard case .read(let seats) = self else { return self }
        return .read(seats.live(among: sessions))
    }

    public static func from(_ result: Result<[ChannelSeat], SessionError>) -> WindowsSeatsRead {
        switch result {
        case .success(let seats): .read(ChannelSeats(seats: seats))
        case .failure(.claudeMissing): .off
        case .failure(let error): .unreadable(error.description)
        }
    }
}
