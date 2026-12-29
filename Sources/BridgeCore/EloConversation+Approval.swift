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
        var message: String?
    }
}

extension EloConversation {
    typealias Check = @Sendable (Elo.Command) async -> Result<Elo.Checked, Elo.Failure>

    func checked(_ command: Elo.Command) async -> Result<Elo.Checked, Elo.Failure> {
        switch command {
        case .macPark, .macResume, .crossingToWindows, .crossingToMac, .crossingToWindowsBatch: await movesCheck(command).map { Elo.Checked(summary: $0) }
        case .sessionStart, .sessionStop, .sessionMessage: await sessionsCheck(command)
        case .buildApprove, .buildDeny: buildsCheck(command)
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
            let nonce = nonces.issue(for: body, folder: checked.folder, holds: checked.holds, at: now())
            return EloOut.ok(id, EloOut.Challenge(nonce: nonce, summary: checked.summary, signed: checked.signed.map(\.text), message: checked.message))
        }
    }

    func refusal(_ request: Elo.Request) async -> Elo.Failure? {
        await refusal(request) { await self.checked($0) }
    }

    func refusal(_ request: Elo.Request, checking check: Check) async -> Elo.Failure? {
        guard case .failure(let failure) = await approval(request, checking: check) else { return nil }
        return failure
    }

    func approval(_ request: Elo.Request) async -> Result<Elo.Checked, Elo.Failure> {
        await approval(request) { await self.checked($0) }
    }

    func approval(_ request: Elo.Request, checking check: Check) async -> Result<Elo.Checked, Elo.Failure> {
        guard let approval = request.approval else { return .failure(.noApproval) }
        let checked: Elo.Checked
        switch await check(request.command) {
        case .failure(let failure): return .failure(failure)
        case .success(let value): checked = value
        }
        guard let body = EloApproval.body(request.command, checked: checked) else { return .failure(.badArgs) }
        if let moved = nonces.dropIfMoved(approval.nonce, checked: checked) { return .failure(moved) }
        guard nonces.spend(approval.nonce, for: body, at: now()) else { return .failure(.badApproval) }
        guard let key = keys.key(named: approval.key), let spki = Data(base64Encoded: key.publicKey),
            let signature = Data(base64Encoded: approval.signature),
            EloRSA.verify(EloApproval.text(body: body, nonce: approval.nonce), signature: signature, spki: spki)
        else { return .failure(.badApproval) }
        return .success(checked)
    }
}
