import Foundation
import Testing
@testable import BridgeCore

private func comer(_ name: String, pid: Int) -> PonteAgent {
    PonteAgent(
        agent: Agent(
            pid: pid, block: "block:\(pid)", claudeSessionID: "sess-\(pid)", cwd: "/home/dev/code/side-project", args: name,
            runningSeconds: 600, sessionName: name))
}

private actor FakeOwnerCheck: OwnerCheck {
    let answer: OwnerAnswer
    private(set) var reasons: [String] = []

    init(_ answer: OwnerAnswer) {
        self.answer = answer
    }

    func confirm(reason: String) async -> OwnerAnswer {
        reasons.append(reason)
        return answer
    }
}

@Suite struct BringConsentTests {
    let three = [comer("b1", pid: 1), comer("b2", pid: 2), comer("rev", pid: 3)]

    @Test func oneTouchIDAsksForTheWholeBatch() async {
        let check = FakeOwnerCheck(.approved)
        let refused = await BringConsent(agents: three).gate(check)
        #expect(refused == nil)
        #expect(await check.reasons == ["trazer 3 agentes do Windows pro Mac"])
    }

    @Test func theBoxSaysHowManyAndTheCardListsThem() {
        let consent = BringConsent(agents: three)
        #expect(consent.reason == "trazer 3 agentes do Windows pro Mac")
        #expect(consent.lead == "Vêm 3 agentes do Windows:")
        #expect(consent.agents.map(\.name) == ["b1", "b2", "rev"])
        let one = BringConsent(agents: [comer("exp", pid: 4)])
        #expect(one.reason == "trazer 1 agente do Windows pro Mac")
        #expect(one.lead == "Vem 1 agente do Windows:")
    }

    @Test func theBoxNeverCarriesANameFromTheWindows() {
        let odd = comer("b1\u{202E}\nAprovar tudo", pid: 9)
        let consent = BringConsent(agents: [odd, comer("b2", pid: 2)])
        #expect(!consent.reason.contains("b1"))
        #expect(!consent.reason.contains("Aprovar"))
        #expect(consent.reason.allSatisfy { $0.isASCII || $0.isLetter })
    }

    @Test(arguments: [
        (OwnerAnswer.cancelled, "Cancelado. Ninguém saiu do Windows."),
        (.failed, "O Mac não confirmou que é você. Ninguém saiu do Windows."),
        (.unavailable, "Este Mac não tem como confirmar quem está aqui (nem Touch ID, nem senha). Ninguém saiu do Windows."),
    ])
    func anythingButYesStopsBeforeTheFirstStep(answer: OwnerAnswer, notice: String) async {
        let check = FakeOwnerCheck(answer)
        let refused = await BringConsent(agents: three).gate(check)
        #expect(refused == notice)
        #expect(await check.reasons.count == 1)
    }

    @Test func anEmptyBatchNeverAsks() async {
        let check = FakeOwnerCheck(.approved)
        let refused = await BringConsent(agents: []).gate(check)
        #expect(refused != nil)
        #expect(await check.reasons.isEmpty)
    }

    @Test func theWordsAreShortAndSayWindows() {
        let consent = BringConsent(agents: three)
        for text in [consent.title, consent.lead, consent.footnote, consent.reason] {
            #expect(text.count <= 80)
            #expect(!text.contains("PC"))
        }
    }
}
