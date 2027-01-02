import Foundation

public enum WhereAgentsAre {
    public struct Place: Sendable, Equatable {
        public let name: String
        public let agents: Int

        public init(name: String, agents: Int) {
            self.name = name
            self.agents = agents
        }
    }

    public static func title(here: String, hasHere: Bool, there: String, hasThere: Bool, others: [Place] = []) -> String {
        let busy = others.filter { $0.agents > 0 }
        let count = (hasHere ? 1 : 0) + (hasThere ? 1 : 0) + busy.count
        if count > 1 { return others.isEmpty ? Words.WhereAgentsAre.both : Words.WhereAgentsAre.many(count: count) }
        if let only = busy.first { return Words.WhereAgentsAre.only(computer: only.name) }
        return hasHere ? Words.WhereAgentsAre.here(computer: here) : Words.WhereAgentsAre.there(computer: there)
    }

    public static func title(besides here: String, hasHere: Bool, others: [Place]) -> String {
        guard hasHere || others.contains(where: { $0.agents > 0 }) else { return Words.Parking.nobody }
        return title(here: here, hasHere: hasHere, there: "", hasThere: false, others: others)
    }

    public static func others(_ spokes: [ComputerHub.Spoke], lists: [HostMachine: HostAgentList], besides twin: HostMachine?) -> [Place] {
        let counts = Dictionary(uniqueKeysWithValues: lists.map { ($0.key.text, $0.value.agents.count) })
        return spokes.filter { $0.opens == .panel && $0.id != twin?.text }.map { Place(name: $0.name, agents: $0.isWell ? counts[$0.id] ?? 0 : 0) }
    }
}
