import BridgeCore
import Foundation
import LocalAuthentication
import Synchronization
import Testing

@testable import KiwiBridge

@MainActor @Suite("Aceitar a chave do Windows: o dedo primeiro, e a senha só onde não há dedo", .serialized)
struct PairingCheckTests {
    private func asked(_ why: LAError.Code?, _ answer: OwnerAnswer) async -> (LAPolicy?, OwnerAnswer, Int) {
        let seen = Asks()
        let check = FingerFirstCheck(whyNoFinger: { why }) { policy, _ in
            seen.add(policy)
            return answer
        }
        let said = await check.confirm(reason: "registrar")
        return (seen.all.first, said, seen.all.count)
    }

    @Test(
        "com o dedo pronto, ou bloqueado, só se pede o dedo, e falhar não passa para a senha", arguments: [nil, LAError.Code.biometryLockout, .passcodeNotSet])
    func aFingerStaysAFinger(why: LAError.Code?) async {
        for answer in [OwnerAnswer.failed, .cancelled, .approved] {
            let (policy, said, times) = await asked(why, answer)
            #expect(policy == .deviceOwnerAuthenticationWithBiometrics && said == answer && times == 1)
        }
    }

    @Test(
        "sem dedo que se possa ler, pede-se a senha",
        arguments: [
            LAError.Code.biometryNotAvailable, .biometryNotEnrolled, .biometryNotPaired, .biometryDisconnected,
        ])
    func withNoFingerThePasswordServes(why: LAError.Code) async {
        let (policy, said, times) = await asked(why, .approved)
        #expect(policy == .deviceOwnerAuthentication && said == .approved && times == 1)
        #expect(await asked(why, .unavailable).1 == .unavailable)
    }

    @Test("sem um sim, nada se registra, o cartão continua, e a pessoa pode tentar de novo")
    func withoutAYesNothingIsRegistered() async throws {
        let model = AppModel(demo: true)
        try? model.eloKeys.remove(named: "prova")
        _ = await model.pairings.ask(key: "prova", spki: Data(repeating: 7, count: 294))
        let request = try #require(await model.pairings.current)
        let refusals: [(OwnerAnswer, String)] = [
            (.cancelled, "A confirmação foi cancelada. A chave não foi registrada."),
            (.failed, "O Mac não confirmou que é você. A chave não foi registrada."),
            (.unavailable, "Este Mac não tem senha nem Touch ID para confirmar que é você. A chave não foi registrada."),
        ]
        for (answer, notice) in refusals {
            model.pairingCheck = FingerFirstCheck(whyNoFinger: { nil }) { _, _ in answer }
            await model.acceptPairing(request)
            #expect(model.eloNotice == notice)
            #expect(!model.eloKeys.load().contains { $0.name == "prova" })
            #expect(await model.pairings.current == request)
        }
        model.pairingCheck = YesOwnerCheck()
        await model.acceptPairing(request)
        #expect(model.eloKeys.load().contains { $0.name == "prova" })
        try model.eloKeys.remove(named: "prova")
    }
}

private final class Asks: Sendable {
    private let held = Mutex<[LAPolicy]>([])
    var all: [LAPolicy] { held.withLock { $0 } }
    func add(_ policy: LAPolicy) { held.withLock { $0.append(policy) } }
}
