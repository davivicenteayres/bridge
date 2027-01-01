import Foundation

public enum SessionEnd {
    public struct Outcome: Sendable, Equatable {
        public enum State: Sendable, Equatable {
            case removed
            case stoppedButListed(String)
            case failed(SessionError)
        }

        public var state: State

        public init(_ state: State) { self.state = state }

        public static let removed = Outcome(.removed)
        public static func failed(_ error: SessionError) -> Outcome { Outcome(.failed(error)) }
    }

    public struct Confirmation: Sendable, Equatable {
        public var title: String
        public var action: String
        public var message: String
    }

    public static func canEnd(_ session: BackgroundSession) -> Bool {
        session.kind == .background && session.attachID != nil
    }

    public static func action(for session: BackgroundSession) -> String {
        session.isAlive ? Words.EndAgent.stop : Words.EndAgent.remove
    }

    public static func label(for session: BackgroundSession) -> String {
        session.isAlive ? Words.EndAgent.stopOne(name: session.label) : Words.EndAgent.removeOne(name: session.label)
    }

    public static func confirmation(_ session: BackgroundSession, on device: SessionDevice) -> Confirmation {
        var lines: [String] = []
        if session.isAlive {
            lines.append(Words.EndAgent.stops(there: device.label))
        } else {
            lines.append(Words.EndAgent.notRunning(there: device.label))
        }
        lines.append(Words.EndAgent.conversationKept)
        lines.append(Words.EndAgent.worktreeStays)
        let title = session.isAlive ? Words.EndAgent.asksStop(name: session.label) : Words.EndAgent.asksRemove(name: session.label)
        return Confirmation(title: title, action: action(for: session), message: lines.joined(separator: " "))
    }

    public static func notice(_ outcome: Outcome, session: BackgroundSession, on device: SessionDevice) -> String {
        switch outcome.state {
        case .removed: Words.EndAgent.left(name: session.label, there: device.label)
        case .stoppedButListed(let why): Words.EndAgent.stoppedButListed(name: session.label, why: why)
        case .failed(let error): Words.EndAgent.notStopped(name: session.label, why: error.description)
        }
    }
}

extension BackgroundSessions {
    static var inWorktree: String { Words.SessionErrors.inWorktree }

    public func remove(_ session: BackgroundSession) async -> SessionError? {
        guard let id = session.shortID, Self.isValidShortID(id) else {
            return .invalid(Words.SessionErrors.invalidAgent(id: session.shortID ?? Words.EndAgentOnMac.noId))
        }
        if await worksInWorktree(session) { return .failed(Self.inWorktree) }
        return Self.error(await claude(["rm", id], in: nil, timeout: config.stopTimeout), doing: Words.EndAgentOnMac.removing)
    }

    public func end(_ session: BackgroundSession) async -> SessionEnd.Outcome {
        guard SessionEnd.canEnd(session), let id = session.attachID else {
            return .failed(.invalid(Words.EndAgent.noKnownId))
        }
        if session.isAlive, let error = await stop(id) { return .failed(error) }
        guard let error = await remove(session) else { return .removed }
        return session.isAlive ? SessionEnd.Outcome(.stoppedButListed(error.description)) : .failed(error)
    }
}
