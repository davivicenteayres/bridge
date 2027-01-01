public struct StillWorking: Sendable, Equatable {
    public enum Why: String, Sendable, Codable {
        case slow, unread, changed
    }

    public static var wait: String { Words.StillWorking.wait }
    public static var stop: String { Words.StillWorking.stop }
    public static var keep: String { Words.StillWorking.keep }
    public static var cost: String { Words.StillWorking.cost(button: stop) }

    public var why: Why
    public var names: [String]
    public var sessionIDs: Set<String>
    public var waited: String

    public init(why: Why, names: [String], sessionIDs: Set<String>, waited: String) {
        self.why = why
        self.names = names
        self.sessionIDs = sessionIDs
        self.waited = waited
    }

    init(why: Why, naming: [BackgroundSession], busy: [BackgroundSession], waited: Duration) {
        self.init(
            why: why, names: naming.map { $0.name ?? $0.shortID ?? Words.People.someAgent }, sessionIDs: Set(busy.compactMap(\.sessionID)),
            waited: MacParker.waitWords(seconds: Int(waited.components.seconds)))
    }

    public func words(on device: SessionDevice) -> String {
        let (who, isOne) = (Self.list(names), names.count == 1)
        let reason =
            switch why {
            case .slow: isOne ? Words.StillWorking.slowOne(agents: who, time: waited) : Words.StillWorking.slowMany(agents: who, time: waited)
            case .unread: Words.StillWorking.unread(time: waited)
            case .changed: isOne ? Words.StillWorking.changedOne(agents: who) : Words.StillWorking.changedMany(agents: who)
            }
        return switch device {
        case .mac: Words.StillWorking.macNot(reason: reason)
        case .windows: Words.StillWorking.windowsNot(reason: reason)
        }
    }

    static func list(_ names: [String]) -> String { Words.list(names) }
}

public enum TurnsRule: Sendable, Equatable {
    case wait
    case now
    case stopAnyway(knowing: Set<String>)
}

enum Turns: Sendable {
    case over([BackgroundSession])
    case still(StillWorking)
}

struct TurnsWatch: Sendable {
    let sessions: BackgroundSessions
    let limit: Duration
    let pollEvery: Duration
    let clock: WaitClock

    func follow(
        _ first: [BackgroundSession], rule: TurnsRule, among chosen: @Sendable (BackgroundSession) -> Bool, onBusy: ([BackgroundSession]) -> Void
    ) async -> Turns {
        var open = first
        switch rule {
        case .now: return .over(open)
        case .stopAnyway(let known):
            let busy = Self.busy(open)
            let new = busy.filter { $0.sessionID.map(known.contains) != true }
            return new.isEmpty ? .over(open) : .still(StillWorking(why: .changed, naming: new, busy: busy, waited: limit))
        case .wait: break
        }
        let deadline = clock.now() + limit
        var isRead = true
        while true {
            let busy = Self.busy(open)
            if isRead, busy.isEmpty {
                onBusy(busy)
                return .over(open)
            }
            if Task.isCancelled || clock.now() >= deadline {
                return .still(StillWorking(why: isRead ? .slow : .unread, naming: busy, busy: busy, waited: limit))
            }
            if isRead { onBusy(busy) }
            await clock.sleep(pollEvery)
            let fresh = await sessions.list()
            isRead = fresh.problem == nil
            if isRead { open = fresh.sessions.filter(chosen) }
        }
    }

    static func busy(_ sessions: [BackgroundSession]) -> [BackgroundSession] { sessions.filter { $0.status == .busy } }
}
