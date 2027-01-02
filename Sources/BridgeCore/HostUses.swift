import Foundation

public struct HostUsed: Sendable, Equatable, Decodable, Identifiable {
    public enum What: String, Sendable, Decodable, CaseIterable {
        case opened, stopped, wrote, took, brought, sawCode

        public var line: String {
            switch self {
            case .opened: Words.UseWhat.opened
            case .stopped: Words.UseWhat.stopped
            case .wrote: Words.UseWhat.wrote
            case .took: Words.UseWhat.took
            case .brought: Words.UseWhat.brought
            case .sawCode: Words.UseWhat.sawCode
            }
        }
    }

    public enum Road: String, Sendable, Decodable, CaseIterable {
        case direct, internet

        public var line: String { self == .direct ? Words.UseLines.direct : Words.UseLines.internet }
    }

    public enum Went: String, Sendable, Decodable, CaseIterable {
        case unknown, done, notDone, refused

        public var line: String {
            switch self {
            case .unknown: Words.UseWent.unknown
            case .done: Words.UseWent.done
            case .notDone: Words.UseWent.notDone
            case .refused: Words.UseWent.refused
            }
        }
    }

    public struct Times: Sendable, Equatable, Decodable {
        public let what: What
        public let road: Road
        public let went: Went
        public let first: UInt64
        public let last: UInt64
        public let count: Int

        public init(_ what: What, _ road: Road, _ went: Went, first: UInt64, last: UInt64, count: Int = 1) {
            (self.what, self.road, self.went) = (what, road, went)
            (self.first, self.last, self.count) = (first, last, count)
        }

        public var lastAt: Date { Date(timeIntervalSince1970: TimeInterval(last)) }

        public var title: String { count > 1 ? "\(what.line) · \(Words.UseLines.times(count: count))" : what.line }

        public var wasUsed: Bool { went == .done || went == .unknown }
    }

    public let machine: HostMachine
    public let name: String?
    public let times: [Times]
    public let cut: UInt64?
    public let lost: UInt64?
    public let unread: UInt64?
    public let owesNotice: Bool

    public init(
        machine: HostMachine, name: String?, times: [Times], cut: UInt64? = nil, lost: UInt64? = nil, unread: UInt64? = nil,
        owesNotice: Bool = false
    ) {
        (self.machine, self.name, self.times) = (machine, name, times)
        (self.cut, self.lost, self.unread, self.owesNotice) = (cut, lost, unread, owesNotice)
    }

    public var id: String { machine.text }

    public var isEmpty: Bool { times.isEmpty && cut == nil && lost == nil && unread == nil }

    public func line(ago: (Date) -> String) -> String? {
        if let used = times.first(where: \.wasUsed) { return Words.UseLines.usedAgo(when: ago(used.lastAt)) }
        if let tried = times.first { return Words.UseLines.triedAgo(when: ago(tried.lastAt)) }
        return holes(ago: ago).first
    }

    public func holes(ago: (Date) -> String) -> [String] {
        func at(_ seconds: UInt64) -> String { ago(Date(timeIntervalSince1970: TimeInterval(seconds))) }
        return [
            cut.map { _ in Words.UseHoles.cut }, lost.map { Words.UseHoles.lost(when: at($0)) }, unread.map { Words.UseHoles.unread(when: at($0)) },
        ]
        .compactMap(\.self)
    }

    public func tells(isInFront: Bool, openedAt: Date) -> Bool {
        guard owesNotice else { return false }
        guard isInFront else { return true }
        return times.first { $0.went == .done && $0.what != .sawCode }.map { $0.lastAt < openedAt } ?? false
    }
}
