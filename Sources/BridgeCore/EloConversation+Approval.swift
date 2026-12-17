import Foundation

extension Elo.Failure {
    static let noKey = Elo.Failure(.notAllowed, "Nenhuma chave do Windows Hello está registrada neste Mac.")
    static let badApproval = Elo.Failure(
        .notAllowed, "A aprovação não confere: assinatura, chave ou nonce (vencido, já usado ou de outro pedido).")
}

extension EloOut {
    struct Challenge: Encodable {
        var nonce: String
        var summary: [String]
        var signed: [String]
    }
}

extension EloConversation {
    typealias Check = @Sendable (Elo.Command) async -> Result<Elo.Checked, Elo.Failure>

    func checked(_ command: Elo.Command) async -> Result<Elo.Checked, Elo.Failure> {
        switch command {
        case .macPark, .macResume, .crossingToWindows, .crossingToMac: await movesCheck(command).map { Elo.Checked(summary: $0) }
        case .sessionStart, .sessionStop: await sessionsCheck(command)
        default: .failure(.notServed)
        }
    }

    func challenge(_ id: String, _ asked: Elo.Command) async -> String {
        await challenge(id, asked) { await self.checked($0) }
    }

    func challenge(_ id: String, _ asked: Elo.Command, checking check: Check) async -> String {
        guard !keys.load().isEmpty else { return EloOut.failure(id, .noKey) }
        switch await check(asked) {
        case .failure(let failure):
            return EloOut.failure(id, failure)
        case .success(let checked):
            guard let body = EloApproval.body(asked, checked: checked) else { return EloOut.failure(id, .badArgs) }
            let nonce = nonces.issue(for: body, at: now())
            return EloOut.ok(id, EloOut.Challenge(nonce: nonce, summary: checked.summary, signed: checked.signed.map(\.text)))
        }
    }

    func refusal(_ request: Elo.Request) async -> Elo.Failure? {
        await refusal(request) { await self.checked($0) }
    }

    func refusal(_ request: Elo.Request, checking check: Check) async -> Elo.Failure? {
        guard let approval = request.approval else { return .noApproval }
        let checked: Elo.Checked
        switch await check(request.command) {
        case .failure(let failure): return failure
        case .success(let value): checked = value
        }
        guard let body = EloApproval.body(request.command, checked: checked) else { return .badArgs }
        guard nonces.spend(approval.nonce, for: body, at: now()) else { return .badApproval }
        guard let key = keys.key(named: approval.key), let spki = Data(base64Encoded: key.publicKey),
            let signature = Data(base64Encoded: approval.signature),
            EloRSA.verify(EloApproval.text(body: body, nonce: approval.nonce), signature: signature, spki: spki)
        else { return .badApproval }
        return nil
    }
}
