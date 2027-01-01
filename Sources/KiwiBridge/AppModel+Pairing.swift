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
                eloNotice = Words.KeyRegistered.notConfirmed
                return
            }
        }
        switch await pairings.accept(request.id) {
        case .added: eloNotice = Words.KeyRegistered.added(key: request.key)
        case .gone: eloNotice = Words.KeyRegistered.expired
        case .failed(let why): eloNotice = why
        }
        registeredKeys = eloKeys.load()
    }

    func closeClash() async {
        await pairings.closeClash()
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
            eloNotice = Words.KeyRegistered.notRemoved(why: error.localizedDescription)
        }
        registeredKeys = eloKeys.load()
    }
}
