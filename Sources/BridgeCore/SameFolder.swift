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

    public static var title: String { Words.SameFolder.title }
    public static var goAnyway: String { Words.SameFolder.sendAnyway }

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
            let (who, owners, computer) = (Words.subject(stay.map(\.name)), Words.owners(group.map(\.name)), Words.place(from))
            let (isBoth, agent) = (group.count + stay.count == 2, group[0].name)
            let stays =
                stay.count == 1
                ? Words.SameFolder.staysOne(who: who, owners: owners, computer: computer)
                : Words.SameFolder.staysMany(who: who, owners: owners, computer: computer)
            let changes =
                switch (comes, isBoth) {
                case (true, true): Words.SameFolder.bothCome(agent: agent)
                case (true, false): Words.SameFolder.allCome(agent: agent)
                case (false, true): Words.SameFolder.bothGo(agent: agent)
                case (false, false): Words.SameFolder.allGo(agent: agent)
                }
            return stays + " " + changes
        }
    }

    public static func others(_ sessions: [BackgroundSession], besides moving: Set<String>) -> [One] {
        sessions.filter { $0.isAlive && $0.sessionID.map(moving.contains) != true }.map { One(name: $0.label, folder: $0.cwd) }
    }
}
