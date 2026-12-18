import Foundation

extension EloOut {
    struct Event: Encodable {
        let elo = Elo.version
        let type = "event"
        var id: String
        var event: EloProgress
    }

    struct BatchAgent: Encodable {
        var session: String
        var outcome: String
        var done: [String]?
        var problems: [String]?
        var code: Elo.Code?
        var message: String?

        init(_ session: String, _ result: EloBatchResult) {
            self.session = session
            switch result {
            case .crossed(let moved):
                outcome = "crossed"
                done = moved.done
                problems = moved.problems
            case .failed(let failure):
                outcome = "failed"
                code = failure.code
                message = failure.message
            case .notTried:
                outcome = "notTried"
            }
        }
    }

    struct Batch: Encodable {
        var agents: [BatchAgent]
    }
}

extension EloConversation {
    public static let movesServed: [Elo.Action] = [.macPark, .macResume, .crossingToWindows, .crossingToMac, .crossingToWindowsBatch]

    public func movesCheck(_ command: Elo.Command) async -> Result<[String], Elo.Failure> {
        guard let moves else { return .failure(.notServed) }
        if case .crossingToWindowsBatch(let sessions) = command { return await moves.check(batch: sessions) }
        guard let move = EloMove(command) else { return .failure(.notServed) }
        return await moves.check(move)
    }

    func move(_ request: Elo.Request, emit: (@Sendable (String) -> Void)?) async -> String {
        let id = request.id
        if let moves, case .crossingToWindowsBatch(let sessions) = request.command {
            let results = await moves.run(batch: sessions) { progress in
                emit?(EloOut.line(EloOut.Event(id: id, event: progress)))
            }
            return EloOut.ok(id, EloOut.Batch(agents: zip(sessions, results).map { EloOut.BatchAgent($0, $1) }))
        }
        guard let moves, let move = EloMove(request.command) else { return EloOut.failure(request.id, .notServed) }
        let result = await moves.run(move) { progress in
            emit?(EloOut.line(EloOut.Event(id: id, event: progress)))
        }
        switch result {
        case .success(let moved): return EloOut.ok(id, moved)
        case .failure(let failure): return EloOut.failure(id, failure)
        }
    }
}
