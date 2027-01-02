import Foundation
import Synchronization

public enum LeftAt: String, Sendable, Equatable, Codable {
    case going, asking, new, unsure

    func needsAMessage(_ agent: String) -> String? {
        switch self {
        case .asking: Words.SessionErrors.backUnasked(agent: agent)
        case .unsure: Words.SessionErrors.backUnsure(agent: agent)
        case .going, .new: nil
        }
    }
}

struct LastMoment: Decodable, Sendable, Equatable {
    var state: String?
    var tempo: String?
    var needs: String?
    var detail: String?
    var updatedAt: String?

    var left: LeftAt {
        let needs = (needs ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        if needs == BackgroundSessions.firstNeed { return .new }
        if tempo == "blocked" || !needs.isEmpty { return .asking }
        return state == "working" && (tempo == "active" || tempo == "idle") ? .going : .unsure
    }

    func wasMarked(after before: LastMoment) -> Bool {
        state == "failed" && detail != nil && detail == before.detail
    }

    func fell(since before: LastMoment) -> Bool {
        guard state != "starting", state != "running", let updatedAt, let old = before.updatedAt else { return false }
        return updatedAt != old && !wasMarked(after: before)
    }
}

struct Fallen: Sendable, Equatable {
    var before: LastMoment?
}

public final class Falls: Sendable {
    public static let shared = Falls()
    private let seen = Mutex<[String: LastMoment?]>([:])
    private let gone = Mutex<[String: ContinuousClock.Instant]>([:])

    public init() {}

    func new(among sessions: [BackgroundSession], on device: SessionDevice) -> [String] {
        seen.withLock { seen in
            var new: [String] = []
            for session in sessions {
                guard let id = session.shortID else { continue }
                let hasFallen = session.state == .failed && !session.isAlive
                if !hasFallen, !Self.mayBeFalling(session) {
                    seen["\(device) \(id)"] = nil
                } else if SessionAttach.isShortID(id), seen["\(device) \(id)"] == nil {
                    new.append(id)
                }
            }
            return new
        }
    }

    private static func mayBeFalling(_ session: BackgroundSession) -> Bool {
        session.kind == .background && !session.isAlive && (session.state == .blocked || session.state == .working)
    }

    func watch(_ sessions: [BackgroundSession], on device: SessionDevice) {
        let now = ContinuousClock.now
        gone.withLock { gone in
            for session in sessions {
                guard let id = session.sessionID else { continue }
                gone["\(device) \(id)"] = Self.mayBeFalling(session) ? gone["\(device) \(id)"] ?? now : nil
            }
        }
    }

    func isSettling(_ session: BackgroundSession, within: Duration, on device: SessionDevice) -> Bool {
        guard let id = session.sessionID, let since = gone.withLock({ $0["\(device) \(id)"] }) else { return false }
        return ContinuousClock.now - since < within
    }

    func remember(_ found: [String: LastMoment?], on device: SessionDevice) {
        seen.withLock { seen in
            for (id, last) in found { seen["\(device) \(id)"] = .some(last) }
        }
    }

    func left(_ id: String, now: LastMoment?, on device: SessionDevice) -> LeftAt {
        guard let now else { return .unsure }
        guard let before = seen.withLock({ $0["\(device) \(id)"] ?? nil }), now.wasMarked(after: before) else { return now.left }
        return before.left
    }
}

extension BackgroundSessions {
    func listOnceSettled(_ sessionID: String) async -> BackgroundSessionList {
        while true {
            let listed = await list()
            let isSettling = listed.sessions.contains {
                $0.sessionID == sessionID && config.falls.isSettling($0, within: config.settlesWithin, on: device)
            }
            if !isSettling || Task.isCancelled { return listed }
            try? await Task.sleep(for: config.lookWait)
        }
    }

    func rememberFalls(among sessions: [BackgroundSession]) async {
        let new = config.falls.new(among: sessions, on: device)
        guard !new.isEmpty else { return }
        let states = await states(of: new)
        config.falls.remember(Dictionary(new.map { ($0, Self.lastMoment(states[$0])) }, uniquingKeysWith: { first, _ in first }), on: device)
    }

    static func lastMoment(_ state: KeptOptions.State?) -> LastMoment? {
        guard case .saved(let data)? = state else { return nil }
        return try? JSONDecoder().decode(LastMoment.self, from: data)
    }

    func fell(_ session: BackgroundSession, since before: LastMoment?) async -> Bool {
        guard let before else { return false }
        return await lastMoment(of: session)?.fell(since: before) == true
    }

    func lastMoment(of session: BackgroundSession) async -> LastMoment? {
        guard let id = session.shortID, SessionAttach.isShortID(id) else { return nil }
        return Self.lastMoment(await states(of: [id])[id])
    }

    func leftWhenParked(_ session: BackgroundSession, _ last: LastMoment?) -> LeftAt {
        let listed = left(session, last)
        if listed == .new || last?.left == .new { return .new }
        let isWaiting = session.status == .waiting || session.waitingFor != nil
        return isWaiting || listed == .asking || last?.left == .asking ? .asking : listed
    }

    func left(_ session: BackgroundSession, _ last: LastMoment?) -> LeftAt {
        switch session.state {
        case .blocked: .asking
        case .fresh: .new
        case .failed: session.shortID.map { config.falls.left($0, now: last, on: device) } ?? .unsure
        case .working, .done, .stopped: .going
        case .other, nil: .unsure
        }
    }
}
