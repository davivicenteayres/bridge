import Foundation

public enum SessionEnd {
    public enum Outcome: Sendable, Equatable {
        case removed
        case stoppedButListed(String)
        case failed(SessionError)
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

    public static func confirmation(_ session: BackgroundSession, on device: SessionDevice, seat: ChannelSeat? = nil) -> Confirmation {
        var lines: [String] = []
        if session.isAlive {
            lines.append("A sessão para no \(device.label) e sai da lista.")
        } else {
            lines.append("A sessão já não está rodando no \(device.label). Ela sai da lista.")
        }
        lines.append("A conversa fica guardada: o claude --resume ainda acha a sessão.")
        if let seat {
            lines.append("O assento de @\(seat.handle) no canal \(seat.channel) fica livre.")
        }
        let verb = action(for: session)
        return Confirmation(title: "\(verb) a sessão \(session.label)?", action: verb, message: lines.joined(separator: " "))
    }

    public static func notice(_ outcome: Outcome, session: BackgroundSession, on device: SessionDevice) -> String {
        switch outcome {
        case .removed:
            "A sessão \(session.label) saiu da lista do \(device.label)."
        case .stoppedButListed(let why):
            "A sessão \(session.label) parou, mas continua na lista: \(why)"
        case .failed(let error):
            "Não parei a sessão \(session.label): \(error.description)"
        }
    }
}

extension BackgroundSessions {
    public func remove(_ id: String) async -> SessionError? {
        guard Self.isValidShortID(id) else { return .invalid("Sessão inválida: \(id)") }
        return Self.error(await claude(["rm", id], in: nil, timeout: config.stopTimeout), doing: "Tirar a sessão da lista")
    }

    public func end(_ session: BackgroundSession) async -> SessionEnd.Outcome {
        guard SessionEnd.canEnd(session), let id = session.attachID else {
            return .failed(.invalid("Essa sessão não tem um id que a Bridge reconheça."))
        }
        if session.isAlive, let error = await stop(id) { return .failed(error) }
        if let error = await remove(id) {
            return session.isAlive ? .stoppedButListed(error.description) : .failed(error)
        }
        return .removed
    }
}
