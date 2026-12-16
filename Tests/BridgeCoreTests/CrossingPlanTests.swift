import Foundation
import Testing
@testable import BridgeCore

private func agent(
    _ name: String, pid: Int, state: ChannelSeat.State? = .working, needsPerson: Bool = false, minutes: Int = 10,
    cannot: String? = nil
) -> PonteAgent {
    let listed = Agent(
        pid: pid, block: "block:\(pid)", claudeSessionID: "sess-\(pid)", cwd: "/home/dev/code/side-project", args: name,
        runningSeconds: minutes * 60, sessionName: name)
    let seat = state.map {
        ChannelSeat(
            channel: "app", handle: "h\(pid)", folder: listed.cwd, pid: pid, state: $0,
            gate: needsPerson ? .init(kind: "decision", ask: 7, by: "owner") : nil)
    }
    return PonteAgent(agent: listed, seat: seat, cannotMove: cannot)
}

@Suite struct CrossingPlanTests {
    let b1 = agent("b1", pid: 1)
    let b2 = agent("b2", pid: 2, state: .waiting, needsPerson: true)
    let rev = agent("rev", pid: 3)
    let exp = agent("exp", pid: 4, state: .idle)

    @Test func everybodyComesAndWhoHasWorkGoesFirst() {
        let plan = CrossingPlan.make(agents: [b1, b2, rev, exp])
        #expect(plan.coming.map(\.name) == ["b1", "rev", "b2", "exp"])
        #expect(plan.staying.isEmpty)
        #expect(plan.buttonTitle == "Trazer 4 pra cá")
        #expect(plan.stayLines().isEmpty)
    }

    @Test func anAgentWithoutATaskComesToo() {
        let plan = CrossingPlan.make(agents: [exp])
        #expect(plan.coming.map(\.name) == ["exp"])
        #expect(plan.buttonTitle == "Trazer o exp pra cá")
    }

    @Test func thereIsNoLimitOnHowManyCome() {
        let many = (1...12).map { agent("b\($0)", pid: $0) }
        let plan = CrossingPlan.make(agents: many)
        #expect(plan.coming.count == 12)
        #expect(plan.staying.isEmpty)
        #expect(plan.buttonTitle == "Trazer 12 pra cá")
        #expect(plan.stayLines().isEmpty)
    }

    @Test func amongEqualsWhoRanLongerGoesFirst() {
        let old = agent("b1", pid: 1, minutes: 90), new = agent("b3", pid: 5, minutes: 5)
        let plan = CrossingPlan.make(agents: [new, old])
        #expect(plan.coming.map(\.name) == ["b1", "b3"])
    }

    @Test func anAgentThatCannotMoveStaysAndSaysWhy() {
        let pinned = agent("b9", pid: 9, cannot: "o projeto dele está marcado \"nunca sai daqui\".")
        let plan = CrossingPlan.make(agents: [pinned, b1])
        #expect(plan.coming.map(\.name) == ["b1"])
        #expect(plan.staying.map(\.reason) == [.cannot("o projeto dele está marcado \"nunca sai daqui\".")])
        #expect(plan.stayLines() == ["O b9 fica no Windows: o projeto dele está marcado \"nunca sai daqui\"."])
    }

    @Test func aMacThatIsNotReadyTakesNobody() {
        let plan = CrossingPlan.make(agents: [b1, rev, exp], notReady: "O Mac está na bateria. Ligue na tomada pra trazer agentes.")
        #expect(plan.coming.isEmpty)
        #expect(plan.buttonTitle == nil)
        #expect(plan.blocked == "O Mac está na bateria. Ligue na tomada pra trazer agentes.")
        #expect(plan.staying.map(\.reason) == [.notReady, .notReady, .notReady])
        #expect(plan.stayLines().isEmpty)
    }

    @Test func withoutChannelsEverybodyComes() {
        let a = agent("b1", pid: 1, state: nil), b = agent("exp", pid: 2, state: nil)
        let plan = CrossingPlan.make(agents: [a, b])
        #expect(plan.coming.map(\.name) == ["b1", "exp"])
        #expect(plan.staying.isEmpty)
    }

    @Test func nobodyThere() {
        let plan = CrossingPlan.make(agents: [])
        #expect(plan.coming.isEmpty && plan.staying.isEmpty)
        #expect(plan.buttonTitle == nil)
        #expect(plan.stayLines().isEmpty)
    }

    @Test func namesInASentence() {
        #expect(CrossingPlan.subject(["b1"]) == "O b1")
        #expect(CrossingPlan.subject(["b1", "rev"]) == "O b1 e o rev")
        #expect(CrossingPlan.subject(["b1", "b2", "rev"]) == "O b1, o b2 e o rev")
    }

    @Test func untilThereIsALiveResolverEveryAgentIsRefused() async {
        let result = await NoCrossingResolver().resolve(b1.agent, seat: b1.seat)
        #expect(result == .failure(CrossingRefusal(NoCrossingResolver.reason)))
    }
}
