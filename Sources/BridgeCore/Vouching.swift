import Foundation

public struct Vouching: Equatable, Sendable {
    public struct Asked: Equatable, Sendable {
        public let request: UInt64
        public let on: HostMachine
        public let joins: HostMachine?
        public let answered: Bool
        public let endsAt: Date

        public init(_ asked: HostVouchAsked, before: [Asked], now: Date) {
            request = asked.request
            on = asked.on
            joins = asked.joins
            answered = asked.answered
            endsAt = before.first { $0.request == asked.request }?.endsAt ?? now.addingTimeInterval(Double(asked.secondsLeft))
        }
    }

    public struct Said: Equatable, Sendable {
        public let title: String
        public let lines: [String]
        public let isGood: Bool

        init(_ title: String, _ lines: String..., isGood: Bool = false) {
            self.title = title
            self.lines = lines
            self.isGood = isGood
        }
    }

    public enum Step: Equatable, Sendable {
        case asking
        case confirming(typed: String)
        case over(Said)
        case failed(Said)
    }

    public let asked: Asked
    public let step: Step

    public init(_ asked: Asked, _ step: Step = .asking) {
        self.asked = asked
        self.step = step
    }

    public var hasFailed: Bool { if case .failed = step { true } else { false } }

    public var isOver: Bool { if case .over = step { true } else { false } }

    private static var elsewhere: Said { Said(Words.Vouch.elsewhere) }
    private static var tooLate: Said { Said(Words.Vouch.tooLate, Words.Vouch.startThere) }
    private static var gone: Said { Said(Words.Vouch.gone, Words.Vouch.nothingHere) }
    private static var notOpened: Said { Said(Words.Vouch.notOpened, Words.JoinEnd.nothing) }
    private static var unsure: Said { Said(Words.Vouch.unsure, Words.Vouch.lookThere) }
    private static let soon = 3.0

    public static func next(after now: Vouching?, among all: [Asked], replied: Set<UInt64>, isTyping: Bool = false, at: Date = .now) -> Vouching? {
        let first = all.first { !$0.answered && !replied.contains($0.request) }.map { Vouching($0) }
        guard let now else { return first }
        if case .failed(let said) = now.step, !isOpen(now.asked, in: all) { return Vouching(now.asked, .over(said)) }
        guard now.step == .asking else { return now }
        guard let same = all.first(where: { $0.request == now.asked.request }) else {
            guard isTyping else { return first }
            return Vouching(now.asked, .over(at >= now.asked.endsAt.addingTimeInterval(-soon) ? tooLate : gone))
        }
        return same.answered ? Vouching(same, .over(elsewhere)) : now
    }

    private static func isOpen(_ asked: Asked, in all: [Asked]) -> Bool { all.contains { $0.request == asked.request && !$0.answered } }

    public func answered(_ ended: HostEnded, among all: [Asked], on server: String) -> Vouching? {
        if ended == .notDone(.failed), Self.isOpen(asked, in: all) { return Vouching(asked, .failed(Self.notOpened)) }
        return Self.said(ended, on: server).map { Vouching(asked, .over($0)) }
    }

    public static func said(_ ended: HostEnded, on server: String) -> Said? {
        switch ended {
        case .vouched: return Said(Words.Vouch.approved, Words.Vouch.mayOpen(server: server), isGood: true)
        case .givenUp, .cancelled: return nil
        case .notDone(let why):
            switch why {
            case .wrongNumber:
                return Said(Words.JoinEnd.notEqual, Words.JoinEnd.stopNow, Words.Vouch.byMistake)
            case .expired: return tooLate
            case .tooManyTries, .tooManyToday: return Said(Words.JoinEnd.enough, Words.JoinEnd.tomorrow)
            case .answeredElsewhere: return elsewhere
            case .notThere: return gone
            case .noAnswer: return unsure
            case .notAccepted: return Said(Words.JoinEnd.notConfirmed, Words.Vouch.wasCanceled(lock: "Touch ID"))
            case .failed: return Said(Words.Vouch.failed, Words.Vouch.startThere)
            default: return Said(Words.Vouch.failed, Words.Vouch.lookThere)
            }
        default: return unsure
        }
    }

    public static func place(_ by: [HostMachine], names: [HostMachine: String], among machines: [HostAccount.Computer]) -> String {
        var places: [String] = []
        for machine in by {
            let system = machines.first { $0.machine == machine }?.saysItIs
            let place =
                if let name = names[machine], !ComputerHub.isUnnamed(name) {
                    Words.Vouch.onNamed(name: name)
                } else {
                    switch system {
                    case .mac: Words.Vouch.onMac
                    case .windows: Words.Vouch.onWindows
                    case .linux: Words.Vouch.onLinux
                    case .unknown, nil: Words.Vouch.onOther
                    }
                }
            if !places.contains(place) { places.append(place) }
        }
        return Words.Vouch.openThere(place: places.isEmpty ? Words.Vouch.onOther : Words.either(places))
    }

    public static func confirms(_ machine: HostMachine, controls: Bool, among all: [HostComputer]) -> [String] {
        guard controls else { return [] }
        return all.filter { !$0.controls && !$0.waiting && $0.machine != machine }.map {
            Words.Vouch.takesOut(name: ComputerHub.name(of: $0))
        }
    }

    public static func leavesToo(_ vouched: [HostMachine], names: [HostMachine: String], on server: String) -> [String] {
        var lines: [String] = []
        for machine in vouched {
            let line =
                names[machine].map { Words.Vouch.leavesToo(name: $0, server: server) } ?? Words.Vouch.otherLeavesToo(server: server)
            if !lines.contains(line) { lines.append(line) }
        }
        return lines
    }
}

public enum DemoVouch: String, Sendable, CaseIterable {
    case vouch, vouchWrong

    public static let server = HostMachine(String(repeating: "02", count: 32))

    public func opening(now: Date = .now) -> Vouching? {
        guard let server = Self.server else { return nil }
        let asked = Vouching.Asked(
            HostVouchAsked(request: 1, on: server, secondsLeft: 240, joins: nil, answered: false), before: [], now: now)
        let said = self == .vouchWrong ? Vouching.said(.notDone(.wrongNumber), on: "“\(Words.DemoNames.server)”") : nil
        return Vouching(asked, said.map(Vouching.Step.over) ?? .asking)
    }
}
