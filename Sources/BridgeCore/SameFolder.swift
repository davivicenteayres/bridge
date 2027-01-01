import Foundation

public enum SameFolder {
    public struct One: Sendable, Equatable {
        public var name: String
        public var folder: String

        public init(name: String, folder: String) {
            self.name = name
            self.folder = folder
        }
    }

    public static let title = "Há outro agente na mesma pasta"
    public static let goAnyway = "Mandar mesmo assim"

    public static func lines(_ moving: [One], others: [One], from: String, comes: Bool) -> [String] {
        var groups: [[One]] = []
        for one in moving {
            if let at = groups.firstIndex(where: { NativeCrossingOps.sameFolder($0[0].folder, one.folder) }) {
                groups[at].append(one)
            } else {
                groups.append([one])
            }
        }
        return groups.compactMap { group in
            let stay = others.filter { NativeCrossingOps.sameFolder($0.folder, group[0].folder) }
            guard !stay.isEmpty else { return nil }
            let works = stay.count == 1 ? "também trabalha" : "também trabalham", stays = stay.count == 1 ? "fica" : "ficam"
            let owners = group.count + stay.count == 2 ? "dos dois" : "de todos"
            return "\(CrossingPlan.subject(stay.map(\.name))) \(works) na pasta \(CrossingPlan.owners(group.map(\.name))) e \(stays) no \(from). "
                + "As mudanças sem commit \(owners) \(comes ? "vêm" : "vão") com o \(group[0].name)."
        }
    }

    public static func others(_ sessions: [BackgroundSession], besides moving: Set<String>) -> [One] {
        sessions.filter { $0.isAlive && $0.sessionID.map(moving.contains) != true }.map { One(name: $0.label, folder: $0.cwd) }
    }
}
