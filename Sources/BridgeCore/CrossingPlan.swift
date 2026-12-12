import Foundation

// The Ponte's plan (T1037, spec #689): of the agents on the other computer, who comes when the
// person clicks "Trazer pra cá", who stays and why. Pure: the screen shows it before anything runs,
// and the click runs exactly what it showed.

/// One agent on the other computer, with what Channels says of it (when it says anything).
public struct PonteAgent: Sendable, Equatable, Identifiable {
    public var agent: Agent
    public var seat: ChannelSeat?
    /// Why this agent can't move at all, in Portuguese (its project is "nunca sai daqui", the Bridge
    /// doesn't know its channel or its folder here…). Nil when it can.
    public var cannotMove: String?

    public init(agent: Agent, seat: ChannelSeat? = nil, cannotMove: String? = nil) {
        self.agent = agent
        self.seat = seat
        self.cannotMove = cannotMove
    }

    public var id: String { agent.id }
    public var name: String { agent.name }
    public var role: AgentRole? { agent.role ?? seat?.agentRole }
    /// Channels says it has nothing to do. Without Channels nobody is taken for idle.
    public var isIdle: Bool { seat?.state == .idle }

    /// Who goes first when not everybody fits: who is working, then who waits on the person, then
    /// who waits on something else; inside each, who has been at it the longest.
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
        /// Nothing to do there: it rests where it is.
        case idle
        /// The Mac has no room for it now: it is parked.
        case noRoom
        /// The person picked someone else in its place ("Trocar quem vem"): parked too.
        case swapped
        /// It can't move, and why.
        case cannot(String)
    }

    public struct Staying: Sendable, Equatable, Identifiable {
        public var agent: PonteAgent
        public var reason: Reason
        public var id: String { agent.id }
    }

    /// In the order they cross.
    public var coming: [PonteAgent]
    public var staying: [Staying]
    /// How many more the Mac takes now.
    public var fits: Int
    /// Why nobody comes now (the Mac is on battery, the lid is closed), or nil.
    public var blocked: String?

    /// - Parameters:
    ///   - agents: the agents on the other computer.
    ///   - fits: how many more the Mac takes (`MacCapacity.fits`).
    ///   - notReady: `MacHostState.notReady`.
    ///   - picked: the ids the person chose with "Trocar quem vem"; nil lets the plan choose.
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
        // The person's picks first, then by priority; the sort is stable, so equals keep the list's order.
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
        // Who stays, in the order of the list on screen.
        let order = Dictionary(uniqueKeysWithValues: agents.enumerated().map { ($0.element.id, $0.offset) })
        staying.sort { (order[$0.id] ?? 0) < (order[$1.id] ?? 0) }
        return CrossingPlan(coming: coming, staying: staying, fits: room, blocked: notReady)
    }

    /// Not everybody who could come fits.
    public var isShort: Bool { staying.contains { $0.reason == .noRoom || $0.reason == .swapped } }

    /// The agents the person can swap among: who comes and who stays for lack of room.
    public var swappable: [PonteAgent] {
        coming + staying.filter { $0.reason == .noRoom || $0.reason == .swapped }.map(\.agent)
    }

    // MARK: - The words on screen, said from the Mac

    /// `Trazer 3 pra cá`, `Trazer o b1 pra cá`; nil when nobody comes.
    public var buttonTitle: String? {
        switch coming.count {
        case 0: nil
        case 1: "Trazer o \(coming[0].name) pra cá"
        default: "Trazer \(coming.count) pra cá"
        }
    }

    /// One line per reason: who stays on the other computer and why.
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

    /// `O b2`, `O b2 e o rev`, `O b1, o b2 e o rev`.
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
