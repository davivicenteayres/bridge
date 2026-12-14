import Foundation
import Testing
@testable import BridgeCore

let sampleList = AgentList(agents: [
    Agent(
        pid: 295, block: "block:aaa", claudeSessionID: "sess-a", cwd: "/Users/dev/code/side-project", args: "b1",
        rexSessionID: "session:S1", rexSession: "side-project", rexWindowID: "window:W1", rexWindow: "b1"),
    Agent(
        pid: 301, block: "block:ccc", claudeSessionID: "sess-c", cwd: "/Users/dev/code/work/web-server", args: "b2",
        rexSessionID: "session:S2", rexSession: "web-server", rexWindowID: "window:W3", rexWindow: "b2"),
    Agent(
        pid: 297, block: "block:bbb", claudeSessionID: "sess-b", cwd: "/Users/dev/code/side-project", args: "rev --model opus",
        rexSessionID: "session:S1", rexSession: "side-project", rexWindowID: "window:W2", rexWindow: "rev"),
])

@Suite struct AgentsTests {
    @Test func groupsBySessionSortedByName() {
        let groups = sampleList.groups
        #expect(groups.map(\.name) == ["side-project", "web-server"])
        #expect(groups[0].rexSessionID == "session:S1")
        #expect(groups[0].agents.map(\.rexWindow) == ["b1", "rev"])
        #expect(groups[1].agents.map(\.args) == ["b2"])
    }

    @Test func agentWithoutRexLabelsGroupsByProject() {
        let list = AgentList(agents: [Agent(pid: 1, block: "block:x", claudeSessionID: "s", cwd: "/Users/dev/code/side-project", args: "b1")])
        #expect(list.groups.map(\.name) == ["side-project"])
        #expect(list.groups[0].rexSessionID == nil)
    }

    @Test func projectAndDisplayCwd() {
        func agent(_ cwd: String) -> Agent { Agent(pid: 1, block: "b", claudeSessionID: "s", cwd: cwd, args: "") }
        #expect(agent("/home/dev/code/kiwinotes").project == "kiwinotes")
        #expect(agent("/home/dev/code/work/web-server").project == "work/web-server")
        #expect(agent("/home/dev/other/thing").project == "thing")
        #expect(agent("/home/dev/code/work/web-server").displayCwd == "~/code/work/web-server")
        #expect(agent("/tmp/x").displayCwd == "/tmp/x")
    }
}
