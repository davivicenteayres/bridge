import BridgeCore
import Foundation
import LocalAuthentication

extension AppModel {
    static let demoKeys = EloKeyStore(
        url: FileManager.default.temporaryDirectory
            .appending(path: "kiwibridge-demo-\(ProcessInfo.processInfo.processIdentifier)/elo-keys.json"))

    func watchPairings() {
        let changes = pairChangesStream
        Task { [weak self] in
            for await card in changes {
                self?.showPairing(card)
            }
        }
        if isDemo, CommandLine.arguments.contains("--demo-keys") {
            try? eloKeys.add(EloKey(name: "windows-hello", publicKey: "AAAA", addedAt: Date().addingTimeInterval(-3 * 3600)))
            registeredKeys = eloKeys.load()
        }
        if isDemo, CommandLine.arguments.contains("--demo-pair") || CommandLine.arguments.contains("--demo-pair-clash") {
            let clash = CommandLine.arguments.contains("--demo-pair-clash")
            Task {
                _ = await pairings.ask(key: "windows-hello", spki: Data(repeating: 7, count: 294))
                if clash { _ = await pairings.ask(key: "windows-hello", spki: Data(repeating: 8, count: 294)) }
            }
        }
    }

    private func showPairing(_ card: EloPairCard?) {
        if card == nil, case .clash = pairCard { return }
        pairCard = card
        guard case .asking(let request) = card else { return }
        eloNotice = nil
        let pairings = pairings
        Task {
            try? await Task.sleep(for: .seconds(EloPairings.lifetime + 1))
            await pairings.expire(request.id)
        }
    }

    func acceptPairing(_ request: EloPairRequest) async {
        eloNotice = nil
        if !isDemo {
            let context = LAContext()
            do {
                guard
                    try await context.evaluatePolicy(
                        .deviceOwnerAuthenticationWithBiometrics,
                        localizedReason: "registrar a chave do Windows Hello com o código \(EloPairCode.shown(request.code))")
                else { return }
            } catch {
                // A cancel or a failed finger keeps the card open: the person can try again or decline.
                eloNotice = "O Touch ID não confirmou. A chave não foi registrada."
                return
            }
        }
        switch await pairings.accept(request.id) {
        case .added: eloNotice = "Chave \"\(request.key)\" registrada."
        case .gone: eloNotice = "O pedido venceu. Peça o registro de novo na Bridge do Windows."
        case .failed(let why): eloNotice = why
        }
        registeredKeys = eloKeys.load()
    }

    func closeClash() {
        if case .clash = pairCard { pairCard = nil }
    }

    func declinePairing(_ request: EloPairRequest) async {
        await pairings.decline(request.id)
    }

    func removeKey(_ key: EloKey) {
        do {
            try eloKeys.remove(named: key.name)
            eloNotice = nil
        } catch {
            // The list is read again below, so the screen shows what is really on disk.
            eloNotice = "Não consegui tirar a chave (\(error.localizedDescription))."
        }
        registeredKeys = eloKeys.load()
    }
}
