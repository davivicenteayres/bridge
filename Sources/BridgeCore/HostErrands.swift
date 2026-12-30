import Foundation

public struct HostErrand: Sendable, Equatable {
    public enum Step: Sendable, Equatable {
        case asking
        case confirming
        case going(at: UInt64, of: UInt64)
    }

    public let number: UInt64
    public let request: HostRequest
    public let shown: HostShown
    public internal(set) var step: Step = .asking
    public internal(set) var leftOut: HostLeftOut?
    public internal(set) var ended: HostEnded?
}

public struct HostErrands: Sendable, Equatable {
    public private(set) var inSight: [HostErrand] = []
    public private(set) var twoAwake: Set<String> = []

    public init() {}

    public mutating func add(_ number: UInt64, _ request: HostRequest, _ shown: HostShown) {
        guard !inSight.contains(where: { $0.number == number }) else { return }
        inSight.append(HostErrand(number: number, request: request, shown: shown))
    }

    public mutating func dismiss(_ number: UInt64) {
        inSight.removeAll { $0.number == number && $0.ended != nil }
    }

    public mutating func confirming(_ number: UInt64, _ isOpen: Bool) {
        change(number) { $0.step = isOpen ? .confirming : .asking }
    }

    public mutating func hear(_ event: HostEvent) {
        switch event {
        case .ready: break
        case .news(let number, .goes(let at, let total)): change(number) { $0.step = .going(at: at, of: total) }
        case .news(let number, .opensWithout(let left)): change(number) { $0.leftOut = left }
        case .news(let number, .ended(let ended)): change(number) { $0.ended = ended }
        case .settled(let crossing, .unsettled(.twoAwake)): twoAwake.insert(crossing)
        case .settled(let crossing, _): twoAwake.remove(crossing)
        case .closed:
            for number in inSight.map(\.number) { change(number) { $0.ended = $0.request.isMove ? .moved(.unsettled(.lineLost)) : .unsure } }
        }
    }

    private mutating func change(_ number: UInt64, _ how: (inout HostErrand) -> Void) {
        guard let at = inSight.firstIndex(where: { $0.number == number && $0.ended == nil }) else { return }
        how(&inSight[at])
    }
}

extension HostRequest {
    var isMove: Bool {
        switch self {
        case .sendAway, .bringHere: true
        default: false
        }
    }
}
