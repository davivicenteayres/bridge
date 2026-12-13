import Foundation

public struct PonteAgent: Sendable, Equatable, Identifiable {
    public var agent: Agent
    public var seat: ChannelSeat?
    public var cannotMove: String?

    public init(agent: Agent, seat: ChannelSeat? = nil, cannotMove: String? = nil) {
        self.agent = agent
        self.seat = seat
        self.cannotMove = cannotMove
    }

    public var id: String { agent.id }
    public var name: String { agent.name }
    public var role: AgentRole? { agent.role ?? seat?.agentRole }
    public var isIdle: Bool { seat?.state == .idle }

    var priority: (Int, Int) {
        let rank: Int
        switch seat?.state {
        case .working: rank = 0
        case .waiting: rank = seat?.needsPerson == true ? 1 : 2
        case .idle: rank = 4
        case nil: rank = 3
        }
        return (rank, -(agent.runningSeconds ?? 0))
    }
}

public struct CrossingPlan: Sendable, Equatable {
    public enum Reason: Sendable, Equatable {
        case idle
        case noRoom
        case swapped
        case cannot(String)
    }

    public struct Staying: Sendable, Equatable, Identifiable {
        public var agent: PonteAgent
        public var reason: Reason
        public var id: String { agent.id }
    }

    public var coming: [PonteAgent]
    public var staying: [Staying]
    public var fits: Int
    public var blocked: String?

    public static func make(agents: [PonteAgent], fits: Int, notReady: String? = nil, picked: Set<String>? = nil) -> CrossingPlan {
        var coming: [PonteAgent] = []
        var staying: [Staying] = []
        let room = max(0, fits)

        var able: [PonteAgent] = []
        for agent in agents {
            if let why = agent.cannotMove {
                staying.append(Staying(agent: agent, reason: .cannot(why)))
            } else if agent.isIdle, picked?.contains(agent.id) != true {
                staying.append(Staying(agent: agent, reason: .idle))
            } else {
                able.append(agent)
            }
        }
        let ordered = able.enumerated().sorted { a, b in
            let pa = picked?.contains(a.element.id) == true, pb = picked?.contains(b.element.id) == true
            if pa != pb { return pa }
            if a.element.priority != b.element.priority { return a.element.priority < b.element.priority }
            return a.offset < b.offset
        }.map(\.element)

        for agent in ordered {
            if notReady == nil, coming.count < room {
                coming.append(agent)
            } else {
                let swapped = picked != nil && picked?.contains(agent.id) == false && room > 0
                staying.append(Staying(agent: agent, reason: swapped ? .swapped : .noRoom))
            }
        }
        let order = Dictionary(uniqueKeysWithValues: agents.enumerated().map { ($0.element.id, $0.offset) })
        staying.sort { (order[$0.id] ?? 0) < (order[$1.id] ?? 0) }
        return CrossingPlan(coming: coming, staying: staying, fits: room, blocked: notReady)
    }

    public var isShort: Bool { staying.contains { $0.reason == .noRoom || $0.reason == .swapped } }

    public var swappable: [PonteAgent] {
        coming + staying.filter { $0.reason == .noRoom || $0.reason == .swapped }.map(\.agent)
    }

    public var buttonTitle: String? {
        switch coming.count {
        case 0: nil
        case 1: "Trazer o \(coming[0].name) pra cá"
        default: "Trazer \(coming.count) pra cá"
        }
    }

    public func stayLines(other: String = "Windows") -> [String] {
        var lines: [String] = []
        let parked = staying.filter { $0.reason == .noRoom || $0.reason == .swapped }.map(\.agent.name)
        if !parked.isEmpty {
            lines.append("\(Self.subject(parked)) \(parked.count == 1 ? "fica estacionado" : "ficam estacionados") no \(other), sem gastar memória.")
        }
        let idle = staying.filter { $0.reason == .idle }.map(\.agent.name)
        if !idle.isEmpty {
            lines.append("\(Self.subject(idle)) \(idle.count == 1 ? "fica" : "ficam") no \(other): \(idle.count == 1 ? "está" : "estão") sem tarefa.")
        }
        for stay in staying {
            if case .cannot(let why) = stay.reason { lines.append("O \(stay.agent.name) fica no \(other): \(why)") }
        }
        return lines
    }

    static func subject(_ names: [String]) -> String {
        switch names.count {
        case 0: return ""
        case 1: return "O \(names[0])"
        default:
            let head = names.dropLast().enumerated().map { $0.offset == 0 ? "O \($0.element)" : "o \($0.element)" }.joined(separator: ", ")
            return "\(head) e o \(names[names.count - 1])"
        }
    }
}
