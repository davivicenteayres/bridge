import Foundation

public enum Joining: Equatable, Sendable {
    public struct Meeting: Equatable, Sendable {
        public let met: HostMet
        public let endsAt: Date
    }

    public enum After: String, Equatable, Sendable, Decodable { case again, account, close }

    public struct Failure: Equatable, Sendable, Decodable {
        public let title: String
        public let lines: [String]
        public let first: After
        public let second: After?

        init(_ title: String, _ lines: [String], first: After = .again, second: After? = nil) {
            self.title = title
            self.lines = lines
            self.first = first
            self.second = second
        }
    }

    case calling
    case waiting
    case numbers(Meeting)
    case confirming(Meeting, typed: String)
    case theirs(Meeting)
    case vouch(Meeting, by: [HostMachine])
    case joined(HostMachine)
    case unsure
    case failed(HostAccountWhy, step: Int)

    public static var steps: [String] { [Words.JoinStep.found, Words.JoinStep.keys, Words.JoinStep.numbers, Words.JoinStep.linked] }

    private static let numbersStep = 2

    public var step: Int {
        switch self {
        case .calling, .waiting: 0
        case .numbers: Self.numbersStep
        case .confirming, .theirs, .vouch, .unsure: 3
        case .joined: Self.steps.count
        case .failed(_, let step): step
        }
    }

    public var wasForgotten: Bool {
        if case .failed(.forgottenHere, _) = self { true } else { false }
    }

    public var isBad: Bool {
        switch self {
        case .unsure, .failed: true
        default: false
        }
    }

    var meeting: Meeting? {
        switch self {
        case .numbers(let meeting), .confirming(let meeting, _), .theirs(let meeting), .vouch(let meeting, _): meeting
        case .calling, .waiting, .joined, .unsure, .failed: nil
        }
    }

    private var isOver: Bool { step == Self.steps.count || isBad }

    public func hearing(_ news: HostNews, now: Date = .now) -> Joining {
        guard !isOver else { return self }
        switch news {
        case .waitsForOther: return .waiting
        case .waitsForTheirYes: return meeting.map { .theirs($0) } ?? self
        case .waitsForAVouch(let wait):
            guard let meeting else { return self }
            return .vouch(Meeting(met: meeting.met, endsAt: now.addingTimeInterval(Double(wait.secondsLeft))), by: wait.by)
        case .met(let met):
            guard self == .calling || self == .waiting else { return self }
            return .numbers(Meeting(met: met, endsAt: now.addingTimeInterval(Double(met.secondsLeft))))
        case .ended(.joined(let machine)): return .joined(machine)
        case .ended(.unknown), .ended(.unsure), .ended(.notDone(.incomplete)): return .unsure
        case .ended(.notDone(let why)) where why == .wrongNumber || why == .wrongNumberThere:
            return .failed(why, step: min(Self.numbersStep, step))
        case .ended(.notDone(let why)): return .failed(why, step: step)
        case .ended: return .failed(.failed, step: step)
        case .goes, .opensWithout, .isBig, .ordersClaude, .openPage: return self
        }
    }

    public func sending(_ typed: String) -> Joining {
        guard case .numbers(let meeting) = self, Self.isWhole(typed), !Self.isOwn(typed, meeting.met) else { return self }
        return .confirming(meeting, typed: typed)
    }

    public static func digits(_ typed: String) -> String { String(typed.filter { $0.isASCII && $0.isNumber }.prefix(6)) }

    public static func isWhole(_ typed: String) -> Bool { typed.count == 6 && digits(typed) == typed }

    public static func isOwn(_ typed: String, _ met: HostMet) -> Bool { typed == met.number }

    public static func spaced(_ number: String) -> String { "\(number.prefix(3)) \(number.dropFirst(3))" }

    public static func left(until end: Date, now: Date) -> String {
        let seconds = max(0, Int(end.timeIntervalSince(now).rounded(.up)))
        return Words.Join.endsIn(left: "\(seconds / 60):\(seconds % 60 < 10 ? "0" : "")\(seconds % 60)")
    }

    public static func system(of met: HostMet) -> String {
        switch met.with.saysItIs {
        case .mac: Words.Join.saysMac
        case .windows: Words.Join.saysWindows
        case .linux: Words.Join.saysLinux
        case .unknown: Words.Join.saysOther
        }
    }

    public static func entered(_ met: HostMet, now: Date, calendar: Calendar = .current) -> String {
        ComputerHub.entered(met.with.since, now: now, calendar: calendar, isYours: true)
    }

    public static func failure(_ why: HostAccountWhy) -> Failure {
        typealias Said = Words.JoinEnd
        let lock = "Touch ID"
        return switch why {
        case .wrongNumber: Failure(Said.notEqual, [Said.stopNow, Said.byMistake], first: .close, second: .again)
        case .otherStopped: Failure(Said.otherStopped, [Said.inBoth])
        case .expired: Failure(Said.expired, [Said.numbersExpired])
        case .notAccepted: Failure(Said.notConfirmed, [Said.wasCanceled(lock: lock)])
        case .twoOthers: Failure(Said.twoOthers, [Said.oneAtATime], first: .account)
        case .tooManyTries, .tooManyToday: Failure(Said.enough, [Said.tomorrow], first: .close)
        case .noServer, .noAnswer: Failure(Said.noServer, [Said.stillLinked])
        case .moving: Failure(Said.moving, [Said.waitMove])
        case .noKey: Failure(Said.noAnswer(lock: lock), [Said.checkLock])
        case .forgottenHere: Failure(Said.forgotten, [Said.forgottenBy], first: .close)
        case .wrongNumberThere: Failure(Said.wrongThere, [Said.typedRight, Said.byMistake], first: .close, second: .again)
        case .notVouched: Failure(Said.saidNo, [Said.nothing], first: .close, second: .again)
        case .needsAVouch: Failure(Words.Join.needsYes, [Said.differentLinks], first: .close)
        case .anotherAccount: Failure(Said.otherAccount, [Said.enterOther], first: .account)
        case .needsUpdate: Failure(Said.oldHere, [Said.updateHere], first: .close)
        case .notInAnAccount: Failure(Said.enterFirst, [Said.bothNeed], first: .account)
        default: Failure(Said.failed, [Said.failedLine])
        }
    }
}

public enum DemoJoin: String, Sendable, CaseIterable {
    case join, joinNumbers, joinConfirm, joinTheirs, joinDone, joinWrong, joinUnsure, joinVouch

    private static func met(_ now: Date) -> HostNews {
        .met(
            HostMet(
                number: "482915", secondsLeft: 300,
                with: .init(number: 3, since: UInt64(now.timeIntervalSince1970) - 600, saysItIs: .windows, enteredByCode: false)))
    }

    private static let done: HostNews? = HostMachine(String(repeating: "03", count: 32)).map { .ended(.joined($0)) }

    public func opening(now: Date = .now) -> Joining {
        let numbers = Joining.waiting.hearing(Self.met(now), now: now)
        let confirming = numbers.sending("730264")
        return switch self {
        case .join: .waiting
        case .joinNumbers: numbers
        case .joinConfirm: confirming
        case .joinTheirs: confirming.hearing(.waitsForTheirYes)
        case .joinDone: Self.done.map { confirming.hearing($0) } ?? confirming
        case .joinWrong: confirming.hearing(.ended(.notDone(.wrongNumber)))
        case .joinVouch: confirming.hearing(.waitsForAVouch(HostVouchWait(secondsLeft: 240, by: DemoVouch.server.map { [$0] } ?? [])), now: now)
        case .joinUnsure: confirming.hearing(.ended(.notDone(.incomplete)))
        }
    }

    public static func next(after joining: Joining, now: Date = .now) -> HostNews? {
        switch joining {
        case .calling: .waitsForOther
        case .waiting: met(now)
        case .confirming: .waitsForTheirYes
        case .theirs: done
        case .numbers, .vouch, .joined, .unsure, .failed: nil
        }
    }
}
