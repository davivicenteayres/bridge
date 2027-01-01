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
        if agents.count == 1 { return "O \(agents[0].name) não chegou no \(to)." }
        return switch names(.done).count {
        case 0: "Ninguém chegou no \(to)."
        case 1: "Chegou 1 de \(agents.count) no \(to)."
        case let done: "Chegaram \(done) de \(agents.count) no \(to)."
        }
    }

    public var lines: [String] {
        var lines: [String] = []
        let here = names(.done)
        if !here.isEmpty { lines.append("Já no \(to): \(Self.listed(here)).") }
        for one in agents {
            guard case .failed(let why) = one.outcome else { continue }
            let said = why.hasSuffix(".") ? why : "\(why)."
            lines.append(agents.count == 1 ? said.prefix(1).uppercased() + said.dropFirst() : "O \(one.name) não chegou: \(said)")
        }
        let stayed = names(.notTried)
        if !stayed.isEmpty { lines.append("\(CrossingPlan.subject(stayed)) não \(stayed.count == 1 ? "saiu" : "saíram") do \(from).") }
        return lines
    }

    private static func listed(_ names: [String]) -> String {
        names.count == 1 ? names[0] : "\(names.dropLast().joined(separator: ", ")) e \(names[names.count - 1])"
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
