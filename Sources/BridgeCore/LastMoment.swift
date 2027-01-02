import Foundation

public enum LeftAt: String, Sendable, Equatable, Decodable {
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
    var updatedAt: String?

    var left: LeftAt {
        let needs = (needs ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        if needs == BackgroundSessions.firstNeed { return .new }
        if tempo == "blocked" || !needs.isEmpty { return .asking }
        return state == "working" && (tempo == "active" || tempo == "idle") ? .going : .unsure
    }

    func fell(since before: LastMoment?) -> Bool {
        guard state != "starting", state != "running", let updatedAt, let old = before?.updatedAt else { return false }
        return updatedAt != old
    }
}

struct Fallen: Sendable, Equatable {
    var before: LastMoment?
}

extension BackgroundSessions {
    func lastMoment(of session: BackgroundSession) async -> LastMoment? {
        guard let id = session.shortID, SessionAttach.isShortID(id), case .saved(let data)? = await states(of: [id])[id] else { return nil }
        return try? JSONDecoder().decode(LastMoment.self, from: data)
    }

    static func left(_ session: BackgroundSession, _ last: LastMoment?) -> LeftAt {
        switch session.state {
        case .blocked: .asking
        case .fresh: .new
        case .failed: last?.left ?? .unsure
        case .working, .done, .stopped: .going
        case .other, nil: .unsure
        }
    }
}
