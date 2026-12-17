import Foundation
import Testing
@testable import BridgeCore

@Suite struct CrossingRunTests {
    static func agent(_ pid: Int, _ name: String) -> PonteAgent {
        PonteAgent(agent: Agent(pid: pid, block: name, claudeSessionID: "s-\(pid)", cwd: "/Users/dev/code/side-project", args: "claude", sessionName: name))
    }

    static let first = agent(4101, "side-project-b1")
    static let second = agent(4102, "side-project-b2")

    static func done(_ run: CrossingRun?, _ agent: PonteAgent, _ state: AgentCrossing, problems: [String]) -> CrossingRun? {
        guard var run else { return nil }
        run.states[agent.id] = state
        run.undoProblems += problems
        run.finished = true
        return run
    }

    @Test func twoCrossingsInARowKeepBothLinesAndBothWarnings() throws {
        var run = CrossingRun.showing(Self.first, .toMac, over: nil)
        run = Self.done(run, Self.first, .arrived, problems: ["aviso do b1"])
        run = CrossingRun.showing(Self.second, .toMac, over: run)
        #expect(run?.isRunning == true)
        #expect(run?.states[Self.second.id] == .waiting)
        run = Self.done(run, Self.second, .returned("não deu"), problems: ["aviso do b2"])
        let shown = try #require(run)
        #expect(shown.agents.map(\.id) == [Self.first.id, Self.second.id])
        #expect(shown.states == [Self.first.id: .arrived, Self.second.id: .returned("não deu")])
        #expect(shown.undoProblems == ["aviso do b1", "aviso do b2"])
        #expect(!shown.isRunning)
    }

    @Test func aRunningCrossingIsNeverReplaced() {
        let running = CrossingRun(agents: [Self.first])
        #expect(CrossingRun.showing(Self.second, .toMac, over: running) == nil)
        #expect(CrossingRun.showing(Self.second, .toWindows, over: running) == nil)
    }

    @Test func anotherDirectionOrAClosedCardOpensANewOne() {
        let finished = Self.done(CrossingRun(agents: [Self.first]), Self.first, .arrived, problems: ["aviso do b1"])
        let back = CrossingRun.showing(Self.second, .toWindows, over: finished)
        #expect(back == CrossingRun(agents: [Self.second], direction: .toWindows))
        #expect(CrossingRun.showing(Self.second, .toMac, over: nil) == CrossingRun(agents: [Self.second]))
    }

    @Test func theSameAgentAgainIsOneLine() {
        let finished = Self.done(CrossingRun(agents: [Self.first]), Self.first, .returned("não deu"), problems: ["aviso"])
        let again = CrossingRun.showing(Self.first, .toMac, over: finished)
        #expect(again?.agents.map(\.id) == [Self.first.id])
        #expect(again?.states[Self.first.id] == .waiting)
        #expect(again?.undoProblems == ["aviso"])
    }
}
