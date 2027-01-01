import Foundation

public struct MovedTogether: Sendable, Equatable {
    public enum Outcome: Sendable, Equatable {
        case done
        case failed(String)
        case notTried
    }

    public struct One: Sendable, Equatable {
        public var name: String
        public var outcome: Outcome

        public init(name: String, outcome: Outcome) {
            self.name = name
            self.outcome = outcome
        }
    }

    public let agents: [One]
    public let to: String
    public let from: String

    public init(agents: [One], to: String, from: String) {
        self.agents = agents
        self.to = to
        self.from = from
    }

    private func names(_ outcome: Outcome) -> [String] { agents.filter { $0.outcome == outcome }.map(\.name) }

    public var title: String {
        let (computer, done) = (Words.place(to), names(.done).count)
        if agents.count == 1 { return Words.MovedTogether.onlyOne(agent: agents[0].name, computer: computer) }
        return done == 0
            ? Words.MovedTogether.nobody(computer: computer) : Words.MovedTogether.some(count: done, total: String(agents.count), computer: computer)
    }

    public var lines: [String] {
        var lines: [String] = []
        let here = names(.done)
        if !here.isEmpty { lines.append(Words.MovedTogether.already(computer: Words.place(to), who: Words.list(here))) }
        for one in agents {
            guard case .failed(let why) = one.outcome else { continue }
            let said = why.hasSuffix(".") ? why : "\(why)."
            lines.append(agents.count == 1 ? said.prefix(1).uppercased() + said.dropFirst() : Words.MovedTogether.failed(agent: one.name, why: said))
        }
        let stayed = names(.notTried)
        if !stayed.isEmpty {
            let (who, computer) = (Words.subject(stayed), Words.place(from))
            lines.append(
                stayed.count == 1
                    ? Words.MovedTogether.stayedOne(who: who, computer: computer) : Words.MovedTogether.stayedMany(who: who, computer: computer))
        }
        return lines
    }
}

extension CrossingRun {
    public var together: MovedTogether? {
        guard finished, arrived.count < agents.count else { return nil }
        let all = agents.map { agent in
            let outcome: MovedTogether.Outcome =
                switch states[agent.id] {
                case .arrived: .done
                case .returned(let why): .failed(why)
                default: .notTried
                }
            return MovedTogether.One(name: agent.name, outcome: outcome)
        }
        return MovedTogether(agents: all, to: destination, from: origin)
    }
}
