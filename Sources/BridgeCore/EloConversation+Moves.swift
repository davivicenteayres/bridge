import Foundation

extension EloOut {
    struct Event: Encodable {
        let elo = Elo.version
        let type = "event"
        var id: String
        var event: EloProgress
    }
}

extension EloConversation {
    public static let movesServed: [Elo.Action] = [.macPark, .macResume, .crossingToWindows, .crossingToMac]

    public func movesCheck(_ command: Elo.Command) async -> Result<[String], Elo.Failure> {
        guard let moves, let move = EloMove(command) else { return .failure(.notServed) }
        return await moves.check(move)
    }

    func move(_ request: Elo.Request, emit: (@Sendable (String) -> Void)?) async -> String {
        guard let moves, let move = EloMove(request.command) else { return EloOut.failure(request.id, .notServed) }
        let id = request.id
        let result = await moves.run(move) { progress in
            emit?(EloOut.line(EloOut.Event(id: id, event: progress)))
        }
        switch result {
        case .success(let moved): return EloOut.ok(id, moved)
        case .failure(let failure): return EloOut.failure(id, failure)
        }
    }
}
