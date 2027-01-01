import Foundation

public struct HomeLeaving: Sendable {
    public let road: HomeRoad
    let keys: EloKeyStore

    public init(road: HomeRoad, keys: EloKeyStore) {
        self.road = road
        self.keys = keys
    }

    public var dropsTheKeys: Bool { road.kept.map { $0.isClosed && $0.by == .us } ?? false }

    public func ends(_ gone: HostMachine, home: HostMachine?, name: String?, by: HomeRoad.By, waits: Bool = false) throws {
        try road.ends(gone, home: home, name: name, by: by, waits: waits)
        try dropKeys()
    }

    public func finish() throws {
        try road.finish()
        try dropKeys()
    }

    public func reopen() throws {
        try dropKeys()
        try road.reopen()
    }

    private func dropKeys() throws {
        guard dropsTheKeys else { return }
        for key in keys.load() { try keys.remove(named: key.name) }
    }
}

public struct HomeFarewell: Equatable, Sendable {
    public struct Facts: Sendable {
        public var isBusy = false
        public var isFreed = false
        public var answers = false
        public var stuck: [String] = []

        public init(isBusy: Bool = false, isFreed: Bool = false, answers: Bool = false, stuck: [String] = []) {
            (self.isBusy, self.isFreed, self.answers, self.stuck) = (isBusy, isFreed, answers, stuck)
        }
    }

    public var first: String?
    public let lines: [String]
    public var details: [String] = []
    public let waits: String?
    public let offersWake: Bool

    static var maybe: String { Words.HomeLink.maybeWindows }

    public static let nothing = HomeFarewell(lines: [], waits: nil, offersWake: false)

    public static func maybe(_ hasHome: Bool) -> HomeFarewell { hasHome ? HomeFarewell(lines: [maybe], waits: nil, offersWake: false) : nothing }

    public static func home(_ facts: Facts) -> HomeFarewell {
        var lines: [String] = []
        if facts.isFreed { lines.append(Words.HomeLink.windowsParked) }
        let names = facts.stuck.map { "“\(HostShown.clean($0))”" }.joined(separator: ", ")
        if !names.isEmpty, !facts.answers {
            lines.append(Words.HomeLink.stuckNamed(names: names))
        }
        let waits: String? =
            facts.isBusy
            ? Words.HomeLink.busyWindows
            : !names.isEmpty && facts.answers
                ? Words.HomeLink.finishNamed(names: names) : nil
        return HomeFarewell(
            first: Words.HomeLink.endsWindows,
            lines: lines,
            details: [
                Words.HomeLink.helloLeaves,
                Words.HomeLink.sshStays,
            ],
            waits: waits, offersWake: facts.isFreed && facts.answers && !facts.isBusy)
    }
}

public enum HomeClosed {
    public static var title: String { Words.HomeLink.title }
    public static var line: String { Words.HomeLink.windowsAsIs }
    public static var reason: String { Words.HomeLink.reason }
    public static var notConfirmed: String { Words.HomeLink.notConfirmed }
    public static var notKept: String { Words.HomeLink.notKept }
    public static var notReopened: String { Words.HomeLink.notReopened }
    public static var notClosed: String { Words.HomeLink.notClosed }
    public static var keyLeft: String { Words.HomeLink.keyLeftMac }

    public static func told(_ kept: HomeRoad.Kept?) -> String? {
        guard let kept, kept.isWaiting || kept.isClosed && kept.tells else { return nil }
        let who = kept.name.map { "“\(HostShown.clean($0))”" } ?? Words.HomeLink.theWindows
        let stops =
            kept.isWaiting
            ? Words.HomeLink.willStop : Words.HomeLink.hasStopped
        return switch kept.by {
        case .us: stops
        case .them: Words.HomeLink.forgotHere(who: who, here: Words.Places.thisMac, stops: stops)
        case .elsewhere: Words.HomeLink.forgottenElsewhere(who: who, stops: stops)
        }
    }

    public static func button(isJoined: Bool) -> String { isJoined ? Words.HomeLink.also : Words.HomeLink.again }
}

public enum HomeClosing: Equatable, Sendable {
    public enum Wait: Equatable, Sendable { case recovery, work, stuckBeingLeft, stuckNotRead, stuck }

    case closes
    case waits(Wait)

    public struct Facts: Sendable {
        public var by: HomeRoad.By
        public var hasRecovered: Bool
        public var busy: MacBusy
        public var isLeavingStuck: Bool
        public var stuck: Int?

        public init(by: HomeRoad.By, hasRecovered: Bool, busy: MacBusy, isLeavingStuck: Bool, stuck: Int?) {
            (self.by, self.hasRecovered, self.busy, self.isLeavingStuck, self.stuck) = (by, hasRecovered, busy, isLeavingStuck, stuck)
        }
    }

    public static func decide(_ facts: Facts) -> HomeClosing {
        if !facts.hasRecovered { return .waits(.recovery) }
        if !facts.busy.canStartElo { return .waits(.work) }
        if facts.isLeavingStuck { return .waits(.stuckBeingLeft) }
        if facts.by == .us { return .closes }
        guard let stuck = facts.stuck else { return .waits(.stuckNotRead) }
        return stuck == 0 ? .closes : .waits(.stuck)
    }
}
