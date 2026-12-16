import Foundation

extension Elo.Failure {
    static let badKey = Elo.Failure(.badArgs, "A chave tem que ser RSA de 2048 a 4096 bits, em SPKI DER.")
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
        return EloOut.ok(id, EloOut.Paired(pairNonce: await pairings.ask(key: pair.key, spki: spki)))
    }
}
