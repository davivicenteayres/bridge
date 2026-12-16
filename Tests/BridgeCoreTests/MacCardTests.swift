import Foundation
import Testing
@testable import BridgeCore

@Suite struct MacCardTests {
    static func session(_ id: String, _ name: String, _ kind: BackgroundSession.Kind, pid: Int = 900) -> BackgroundSession {
        BackgroundSession(
            shortID: id, sessionID: "\(id)-0000-4000-8000-000000000000", name: name, cwd: "/Users/dev/code/side-project",
            kind: kind, state: .working, pid: pid, status: .busy, startedAt: Date(timeIntervalSinceNow: -600))
    }

    let groups = SessionGroups(
        [
            session("aa11aa11", "b1", .interactive, pid: 901),
            session("bb22bb22", "rev", .background, pid: 902),
            session("cc33cc33", "exp", .interactive, pid: 903),
            session("dd44dd44", "b2", .background, pid: 904),
        ], on: .mac)

    @Test func terminalSessionsComeAfterTheBackgroundOnes() {
        let card = MacCard.agents(background: groups.agents, inTerminal: groups.inTerminal)
        #expect(card.map(\.name) == ["rev", "b2", "b1", "exp"])
        #expect(card.map(\.isInTerminal) == [false, false, true, true])
    }

    @Test func onlyTerminalSessionsStillFillTheCard() {
        let card = MacCard.agents(background: [], inTerminal: groups.inTerminal)
        #expect(card.map(\.name) == ["b1", "exp"])
        #expect(MacCard.agents(background: [], inTerminal: []).isEmpty)
    }

    @Test func aSessionIsNeverShownTwice() {
        let card = MacCard.agents(background: groups.agents + groups.inTerminal, inTerminal: groups.inTerminal + groups.inTerminal)
        #expect(card.map(\.name) == ["rev", "b2", "b1", "exp"])
    }

    @Test func theCountSaysBothKinds() {
        #expect(MacCard.count(background: 0, inTerminal: 0) == nil)
        #expect(MacCard.count(background: 0, inTerminal: 7) == "7 no terminal")
        #expect(MacCard.count(background: 1, inTerminal: 0) == "1 agente")
        #expect(MacCard.count(background: 2, inTerminal: 1) == "2 agentes · 1 no terminal")
    }

    @Test func theStayLineSaysWhy() {
        #expect(MacCard.stayLine([]) == nil)
        #expect(MacCard.stayLine(["b1"]) == "O b1 fica no Mac: está aberto num terminal.")
        #expect(MacCard.stayLine(["b1", "rev"]) == "O b1 e o rev ficam no Mac: estão abertos num terminal.")
        #expect(MacCard.stayLine(["b1", "b2", "rev"]) == "O b1, o b2 e o rev ficam no Mac: estão abertos num terminal.")
        #expect(MacCard.stayLine(["b1", "b2", "b3", "rev", "exp", "lead", "r2"]) == "7 agentes ficam no Mac: estão abertos num terminal.")
    }
}
