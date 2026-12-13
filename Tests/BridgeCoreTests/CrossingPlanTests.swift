import Foundation
import Testing
@testable import BridgeCore

private func agent(
    _ name: String, pid: Int, state: ChannelSeat.State? = .working, needsPerson: Bool = false, minutes: Int = 10,
    cannot: String? = nil
) -> PonteAgent {
    let listed = Agent(
        pid: pid, block: "block:\(pid)", claudeSessionID: "sess-\(pid)", cwd: "/home/dev/code/side-project", args: name,
        runningSeconds: minutes * 60, rexWindow: name)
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

    /// The design's first screen: three come, the idle one stays.
    @Test func whoHasWorkComesAndTheIdleOneStays() {
        let plan = CrossingPlan.make(agents: [b1, b2, rev, exp], fits: 3)
        #expect(plan.coming.map(\.name) == ["b1", "rev", "b2"])  // working first, then who waits on the person
        #expect(plan.staying.map(\.agent.name) == ["exp"])
        #expect(plan.staying[0].reason == .idle)
        #expect(plan.buttonTitle == "Trazer 3 pra cá")
        #expect(plan.stayLines() == ["O exp fica no Windows: está sem tarefa."])
        #expect(!plan.isShort)
    }

    /// "Não cabe": the Mac takes one more.
    @Test func whenNotEverybodyFitsTheRestIsParked() {
        let plan = CrossingPlan.make(agents: [b1, b2, rev, exp], fits: 1)
        #expect(plan.coming.map(\.name) == ["b1"])
        #expect(plan.buttonTitle == "Trazer o b1 pra cá")
        #expect(plan.isShort)
        #expect(plan.staying.map(\.agent.name) == ["b2", "rev", "exp"])
        #expect(
            plan.stayLines() == [
                "O b2 e o rev ficam estacionados no Windows, sem gastar memória.",
                "O exp fica no Windows: está sem tarefa.",
            ])
        #expect(plan.swappable.map(\.name) == ["b1", "b2", "rev"])
    }

    @Test func amongEqualsWhoRanLongerGoesFirst() {
        let old = agent("b1", pid: 1, minutes: 90), new = agent("b3", pid: 5, minutes: 5)
        let plan = CrossingPlan.make(agents: [new, old], fits: 1)
        #expect(plan.coming.map(\.name) == ["b1"])
    }

    /// "Trocar quem vem": the person's pick takes the place.
    @Test func thePersonCanSwapWhoComes() {
        let plan = CrossingPlan.make(agents: [b1, b2, rev, exp], fits: 1, picked: [rev.id])
        #expect(plan.coming.map(\.name) == ["rev"])
        #expect(plan.staying.first { $0.agent.name == "b1" }?.reason == .swapped)
        #expect(plan.stayLines().first == "O b1 e o b2 ficam estacionados no Windows, sem gastar memória.")
    }

    @Test func pickingAnIdleAgentBringsIt() {
        let plan = CrossingPlan.make(agents: [b1, exp], fits: 2, picked: [exp.id, b1.id])
        #expect(Set(plan.coming.map(\.name)) == ["b1", "exp"])
        #expect(plan.staying.isEmpty)
    }

    /// Picks beyond the room: the first by priority come, the rest stay for lack of room.
    @Test func morePicksThanRoom() {
        let plan = CrossingPlan.make(agents: [b1, b2, rev], fits: 1, picked: [b2.id, rev.id])
        #expect(plan.coming.map(\.name) == ["rev"])
        #expect(plan.staying.first { $0.agent.name == "b2" }?.reason == .noRoom)
        #expect(plan.staying.first { $0.agent.name == "b1" }?.reason == .swapped)
    }

    @Test func anAgentThatCannotMoveStaysAndSaysWhy() {
        let pinned = agent("b9", pid: 9, cannot: "o projeto dele está marcado \"nunca sai daqui\".")
        let plan = CrossingPlan.make(agents: [pinned, b1], fits: 3, picked: [pinned.id])
        #expect(plan.coming.map(\.name) == ["b1"])
        #expect(plan.staying.map(\.reason) == [.cannot("o projeto dele está marcado \"nunca sai daqui\".")])
        #expect(plan.stayLines() == ["O b9 fica no Windows: o projeto dele está marcado \"nunca sai daqui\"."])
        #expect(!plan.swappable.contains { $0.name == "b9" })
    }

    /// On battery or with the lid closed nobody comes, and the button has nothing to say.
    @Test func aMacThatIsNotReadyTakesNobody() {
        let plan = CrossingPlan.make(agents: [b1, rev], fits: 3, notReady: "O Mac está na bateria. Ligue na tomada pra trazer agentes.")
        #expect(plan.coming.isEmpty)
        #expect(plan.buttonTitle == nil)
        #expect(plan.blocked == "O Mac está na bateria. Ligue na tomada pra trazer agentes.")
        #expect(plan.staying.map(\.reason) == [.noRoom, .noRoom])
    }

    @Test func aFullMacTakesNobody() {
        let plan = CrossingPlan.make(agents: [b1, rev], fits: 0)
        #expect(plan.coming.isEmpty)
        #expect(plan.buttonTitle == nil)
        #expect(plan.stayLines() == ["O b1 e o rev ficam estacionados no Windows, sem gastar memória."])
    }

    /// Without Channels nobody is taken for idle: everybody comes, in the list's order.
    @Test func withoutChannelsEverybodyComes() {
        let a = agent("b1", pid: 1, state: nil), b = agent("exp", pid: 2, state: nil)
        let plan = CrossingPlan.make(agents: [a, b], fits: 3)
        #expect(plan.coming.map(\.name) == ["b1", "exp"])
        #expect(plan.staying.isEmpty)
    }

    @Test func nobodyThere() {
        let plan = CrossingPlan.make(agents: [], fits: 3)
        #expect(plan.coming.isEmpty && plan.staying.isEmpty)
        #expect(plan.buttonTitle == nil)
        #expect(plan.stayLines().isEmpty)
    }

    @Test func namesInASentence() {
        #expect(CrossingPlan.subject(["b1"]) == "O b1")
        #expect(CrossingPlan.subject(["b1", "rev"]) == "O b1 e o rev")
        #expect(CrossingPlan.subject(["b1", "b2", "rev"]) == "O b1, o b2 e o rev")
    }

    @Test func untilTheLiveResolverExistsEveryAgentIsRefused() async {
        let result = await NoCrossingResolver().resolve(b1.agent, seat: b1.seat)
        #expect(result == .failure(CrossingRefusal(NoCrossingResolver.reason)))
    }
}
