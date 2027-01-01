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
        session.isAlive ? "Parar" : "Tirar da lista"
    }

    public static func confirmation(_ session: BackgroundSession, on device: SessionDevice) -> Confirmation {
        var lines: [String] = []
        if session.isAlive {
            lines.append("O agente para no \(device.label) e sai da lista.")
        } else {
            lines.append("O agente não está mais rodando no \(device.label). Ele sai da lista.")
        }
        lines.append("A conversa fica guardada: dá pra voltar a ela com claude --resume.")
        lines.append("Se ele abriu um worktree e não há nada sem push, o worktree sai junto.")
        let verb = action(for: session)
        return Confirmation(title: "\(verb) o agente \(session.label)?", action: verb, message: lines.joined(separator: " "))
    }

    public static func notice(_ outcome: Outcome, session: BackgroundSession, on device: SessionDevice) -> String {
        switch outcome.state {
        case .removed: "O agente \(session.label) saiu da lista do \(device.label)."
        case .stoppedButListed(let why): "O agente \(session.label) parou, mas continua na lista: \(why)"
        case .failed(let error): "Não parei o agente \(session.label): \(error.description)"
        }
    }
}

extension ChannelSeats {
    public func seat(of session: BackgroundSession) -> ChannelSeat? {
        if let pid = session.pid, let seat = seats.first(where: { $0.running && $0.pid == pid }) { return seat }
        guard let sessionID = session.sessionID, !sessionID.isEmpty else { return nil }
        return seats.first { $0.session == sessionID }
    }
}

extension BackgroundSessions {
    public func remove(_ id: String) async -> SessionError? {
        guard Self.isValidShortID(id) else { return .invalid("Agente inválido: \(id)") }
        return Self.error(await claude(["rm", id], in: nil, timeout: config.stopTimeout), doing: "Tirar o agente da lista")
    }

    public func end(_ session: BackgroundSession) async -> SessionEnd.Outcome {
        guard SessionEnd.canEnd(session), let id = session.attachID else {
            return .failed(.invalid("Esse agente não tem um id que a Bridge reconheça."))
        }
        if session.isAlive, let error = await stop(id) { return .failed(error) }
        guard let error = await remove(id) else { return .removed }
        return session.isAlive ? SessionEnd.Outcome(.stoppedButListed(error.description)) : .failed(error)
    }
}
