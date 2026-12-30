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
        case .delivered: "Entregue."
        case .queued: "Na fila: ele lê quando terminar."
        case .queuedBehindPermission: "Na fila: ele está esperando resposta a um pedido de permissão. Abra o agente para responder."
        case .needsAnswer: "Não entregue. Ele está esperando uma resposta tua."
        case .notDelivered(let why): "Não entregue: \(why)"
        case .unsure(let why): "Não sei se chegou: \(why) Confere no agente antes de mandar de novo."
        }
    }
}

extension BackgroundSession {
    public var asksPermission: Bool { waitingFor?.contains("permission") == true }

    public var messageProblem: String? {
        guard kind == .background else { return "Este agente está aberto num terminal: escreve pra ele lá." }
        guard let sessionID, BackgroundSessions.isValidSessionID(sessionID) else { return "Este agente não tem um id que a Bridge reconheça." }
        return nil
    }
}
