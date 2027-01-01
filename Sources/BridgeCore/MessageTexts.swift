extension MessageOutcome {
    public enum Tone: Sendable, Equatable { case good, waiting, bad }

    public var tone: Tone {
        switch self {
        case .delivered: .good
        case .queued, .queuedBehindPermission, .needsAnswer, .unsure: .waiting
        case .notDelivered: .bad
        }
    }

    public var keepsText: Bool {
        switch self {
        case .delivered, .queued, .queuedBehindPermission: false
        case .needsAnswer, .notDelivered, .unsure: true
        }
    }

    public var needsAnswer: Bool { self == .needsAnswer || self == .queuedBehindPermission }

    public var says: String {
        switch self {
        case .delivered: Words.MessageAnswers.delivered
        case .queued: Words.MessageAnswers.queued
        case .queuedBehindPermission: Words.MessageAnswers.queuedBehindPermission
        case .needsAnswer: Words.MessageAnswers.needsAnswer
        case .notDelivered(let why): Words.MessageAnswers.notDelivered(why: why)
        case .unsure(let why): Words.MessageAnswers.unsure(why: why)
        }
    }
}

extension BackgroundSession {
    public var asksPermission: Bool { waitingFor?.contains("permission") == true }

    public var messageProblem: String? {
        guard kind == .background else { return Words.Sending.writeThere }
        guard let sessionID, BackgroundSessions.isValidSessionID(sessionID) else { return Words.AgentList.noKnownId }
        return nil
    }
}
