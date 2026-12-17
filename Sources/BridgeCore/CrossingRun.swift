import Foundation

public enum AgentCrossing: Sendable, Equatable {
    case waiting
    case crossing(String)
    case returning
    case arrived
    case returned(String)
    case stayed
}

public struct CrossingRun: Sendable, Equatable {
    public enum Direction: Sendable, Equatable { case toMac, toWindows }

    public let direction: Direction
    public private(set) var agents: [PonteAgent]
    public var states: [String: AgentCrossing]
    public var cancelling = false
    public var freedWindows = false
    public var finished = false
    public var undoProblems: [String] = []

    public init(agents: [PonteAgent], direction: Direction = .toMac) {
        self.direction = direction
        self.agents = agents
        states = Dictionary(uniqueKeysWithValues: agents.map { ($0.id, AgentCrossing.waiting) })
    }

    public static func showing(_ agent: PonteAgent, _ direction: Direction, over open: CrossingRun?) -> CrossingRun? {
        guard open?.isRunning != true else { return nil }
        guard var joined = open, joined.direction == direction else { return CrossingRun(agents: [agent], direction: direction) }
        if !joined.agents.contains(where: { $0.id == agent.id }) { joined.agents.append(agent) }
        joined.states[agent.id] = .waiting
        joined.cancelling = false
        joined.finished = false
        return joined
    }

    public var isRunning: Bool { !finished }
    public var destination: String { direction == .toMac ? "Mac" : "Windows" }
    public var origin: String { direction == .toMac ? "Windows" : "Mac" }
    public var arrived: [PonteAgent] { agents.filter { states[$0.id] == .arrived } }
    public var traveller: PonteAgent? {
        agents.first {
            switch states[$0.id] {
            case .crossing, .returning: true
            default: false
            }
        }
    }

    public var failure: (agent: PonteAgent, why: String)? {
        for agent in agents {
            if case .returned(let why) = states[agent.id] { return (agent, why) }
        }
        return nil
    }
}
