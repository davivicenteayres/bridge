import Foundation

extension Elo.Failure {
    static var badKey: Elo.Failure { Elo.Failure(.badArgs, Words.LinkLines.badKey) }
    static var pairClash: Elo.Failure {
        Elo.Failure(
            .notAllowed, Words.LinkLines.pairClash)
    }
}

extension EloOut {
    struct Paired: Encodable {
        var pairNonce: String
    }
}

extension EloConversation {
    func paired(_ id: String, _ pair: Elo.Pair) async -> String {
        guard let pairings else { return EloOut.failure(id, .notServed) }
        guard let spki = Data(base64Encoded: pair.publicKey), EloRSA.isUsable(spki: spki) else { return EloOut.failure(id, .badKey) }
        guard let nonce = await pairings.ask(key: pair.key, spki: spki) else { return EloOut.failure(id, .pairClash) }
        return EloOut.ok(id, EloOut.Paired(pairNonce: nonce))
    }
}
