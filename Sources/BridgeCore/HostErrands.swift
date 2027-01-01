import Foundation

public struct HostErrand: Sendable, Equatable {
    public enum Step: Sendable, Equatable {
        case asking
        case confirming
        case going(at: UInt64, of: UInt64)
        case big(HostBig)
        case claude(HostOrdersAsked, since: Date)
        case seat(HostSeat)
    }

    public let number: UInt64
    public let request: HostRequest
    public let shown: HostShown
    public internal(set) var step: Step = .asking
    public internal(set) var leftOut: HostLeftOut?
    public internal(set) var crossing: String?
    public internal(set) var seat: HostSeat?
    public internal(set) var ended: HostEnded?
    public internal(set) var notAsked: HostUnasked?

    public var isOver: Bool { ended != nil || notAsked != nil }

    public var mayTryAgain: Bool {
        if case .say = request { return false }
        return ended == .boxFailed || ended == .moved(.stayed(.boxFailed))
    }

    public var waitsForThePerson: Bool {
        switch step {
        case .confirming, .big, .claude, .seat: true
        case .asking, .going: false
        }
    }
}

extension HostErrand.Step {
    public var asksToGoOn: Bool {
        switch self {
        case .big, .claude, .seat: true
        case .asking, .confirming, .going: false
        }
    }
}

public struct HostWho: Sendable, Equatable {
    public let shown: HostShown
    public let machine: HostMachine?

    public init(_ shown: HostShown, on machine: HostMachine?) {
        self.shown = shown
        self.machine = machine
    }
}

public struct HostErrands: Sendable, Equatable {
    public private(set) var inSight: [HostErrand] = []
    public private(set) var twoAwake: Set<String> = []
    private var names: [String: HostWho] = [:]

    public init() {}

    public var warnings: [(crossing: String, who: HostWho?)] {
        let seen = Set(inSight.filter { $0.ended?.saysTwoAwake == true }.compactMap(\.crossing))
        return twoAwake.subtracting(seen).sorted().map { ($0, names[$0]) }
    }

    public mutating func add(_ number: UInt64, _ request: HostRequest, _ shown: HostShown) {
        guard !inSight.contains(where: { $0.number == number }) else { return }
        inSight.append(HostErrand(number: number, request: request, shown: shown))
    }

    public mutating func name(_ crossing: String, _ who: HostWho) {
        if names[crossing] == nil { names[crossing] = who }
    }

    public mutating func notAsked(_ number: UInt64, _ why: HostUnasked) {
        change(number) { $0.notAsked = why }
    }

    public mutating func dismiss(_ number: UInt64) {
        inSight.removeAll { $0.number == number && $0.isOver }
    }

    public mutating func confirming(_ number: UInt64) {
        change(number) { $0.step = .confirming }
    }

    public mutating func goesOn(_ number: UInt64) {
        change(number) { if $0.step.asksToGoOn { $0.step = .asking } }
    }

    public mutating func hear(_ event: HostEvent) {
        switch event {
        case .ready, .opens, .pageRefused, .computers, .toldNames, .forgotten, .forgotYou, .gone, .path, .reach, .standing, .vouchAsked, .you, .accountPhoto:
            break
        case .news(_, .openPage), .news(_, .waitsForOther), .news(_, .waitsForTheirYes), .news(_, .met), .news(_, .waitsForAVouch): break
        case .crosses(let number, let crossing):
            change(number) { $0.crossing = crossing }
            if let known = inSight.first(where: { $0.crossing == crossing }) {
                names[crossing] = HostWho(known.shown, on: known.request.machine)
            }
        case .answered(let number): change(number) { if $0.step == .confirming { $0.step = .asking } }
        case .news(let number, .goes(let at, let total)): change(number) { $0.step = .going(at: at, of: total) }
        case .news(let number, .isBig(let big)): change(number) { $0.step = .big(big) }
        case .news(let number, .leavesSeat(let seat)): change(number) { ($0.step, $0.seat) = (.seat(seat), seat) }
        case .news(let number, .ordersClaude(let asked)): change(number) { $0.step = .claude(asked, since: .now) }
        case .news(let number, .opensWithout(let left)): change(number) { $0.leftOut = left }
        case .news(let number, .ended(let ended)):
            change(number) { $0.ended = ended }
            if ended.saysTwoAwake, let crossing = inSight.first(where: { $0.number == number })?.crossing { twoAwake.insert(crossing) }
        case .settled(let crossing, let how): settle(crossing, how)
        case .closed(_, let left):
            for number in left { change(number) { $0.ended = $0.request.isMove ? .moved(.unsettled(.lineLost)) : .unsure } }
        }
    }

    private mutating func settle(_ crossing: String, _ how: HostMoved) {
        if how == .unsettled(.twoAwake) { twoAwake.insert(crossing) } else { twoAwake.remove(crossing) }
        for at in inSight.indices where inSight[at].crossing == crossing {
            if inSight[at].ended?.mayStillChange == true { inSight[at].ended = .moved(how) }
        }
    }

    private mutating func change(_ number: UInt64, _ how: (inout HostErrand) -> Void) {
        guard let at = inSight.firstIndex(where: { $0.number == number && !$0.isOver }) else { return }
        how(&inSight[at])
    }
}

extension HostRequest {
    public var isMove: Bool {
        switch self {
        case .sendAway, .bringHere: true
        default: false
        }
    }

    public var changesCrossings: Bool {
        switch self {
        case .turnOnHere, .cancelComing, .setUnreadableAside: true
        default: isMove
        }
    }

    public var isLook: Bool {
        switch self {
        case .agents, .crossings, .sawKeptAside, .code: true
        default: false
        }
    }
}

extension HostEnded {
    var saysTwoAwake: Bool { self == .moved(.stayed(.twoAwake)) || self == .moved(.unsettled(.twoAwake)) }

    var mayStillChange: Bool {
        if case .moved(.unsettled) = self { return true }
        return saysTwoAwake
    }
}
