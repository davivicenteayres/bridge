import Foundation

public struct PonteAgent: Sendable, Equatable, Identifiable {
    public var agent: Agent
    public var seat: ChannelSeat?
    public var cannotMove: String?
    public var filesStay: Bool

    public init(agent: Agent, seat: ChannelSeat? = nil, cannotMove: String? = nil, filesStay: Bool = false) {
        self.agent = agent
        self.seat = seat
        self.cannotMove = cannotMove
        self.filesStay = filesStay
    }

    public var id: String { agent.id }
    public var name: String { agent.name }
    public var role: AgentRole? { agent.role ?? seat?.agentRole }
    public static let nothingToBring = "ainda não recebeu nenhuma mensagem, então não tem o que levar"
    var stays: String? { cannotMove ?? (agent.shown == .ready ? Self.nothingToBring : nil) }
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
        case notReady
        case cannot(String)
    }

    public struct Staying: Sendable, Equatable, Identifiable {
        public var agent: PonteAgent
        public var reason: Reason
        public var id: String { agent.id }
    }

    public var coming: [PonteAgent]
    public var staying: [Staying]
    public var blocked: String?

    public static func make(agents: [PonteAgent], notReady: String? = nil) -> CrossingPlan {
        var coming: [PonteAgent] = []
        var staying: [Staying] = []

        var able: [PonteAgent] = []
        for agent in agents {
            if let why = agent.stays {
                staying.append(Staying(agent: agent, reason: .cannot(why)))
            } else {
                able.append(agent)
            }
        }
        let ordered = able.enumerated().sorted { a, b in
            if a.element.priority != b.element.priority { return a.element.priority < b.element.priority }
            return a.offset < b.offset
        }.map(\.element)

        if notReady == nil {
            coming = ordered
        } else {
            staying += ordered.map { Staying(agent: $0, reason: .notReady) }
        }
        let order = Dictionary(uniqueKeysWithValues: agents.enumerated().map { ($0.element.id, $0.offset) })
        staying.sort { (order[$0.id] ?? 0) < (order[$1.id] ?? 0) }
        return CrossingPlan(coming: coming, staying: staying, blocked: notReady)
    }

    public var buttonTitle: String? {
        switch coming.count {
        case 0: nil
        case 1: "Trazer o \(coming[0].name) pra cá"
        default: "Trazer \(coming.count) pra cá"
        }
    }

    public static func timeLine(_ agents: Int) -> String {
        agents == 1 ? "Costuma levar menos de 1 minuto." : "Um de cada vez, cerca de 1 minuto cada um."
    }

    public var filesLine: String? { Self.filesLine(coming.filter(\.filesStay).map(\.name), on: "Windows", verb: "vem") }

    public static func filesLine(_ names: [String], on origin: String, verb: String) -> String? {
        guard !names.isEmpty else { return nil }
        let owners = names.count == 1 ? "do \(names[0])" : names.dropLast().map { "do \($0)" }.joined(separator: ", ") + " e do \(names[names.count - 1])"
        return "Os arquivos \(owners) ficam no \(origin). Só a conversa \(verb)."
    }

    public func stayLines(other: String = "Windows") -> [String] {
        var lines: [String] = []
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
