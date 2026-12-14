import Foundation
import Testing
@testable import BridgeCore

@Suite struct AgentsTests {
    @Test func projectAndDisplayCwd() {
        func agent(_ cwd: String) -> Agent { Agent(pid: 1, block: "b", claudeSessionID: "s", cwd: cwd, args: "") }
        #expect(agent("/home/dev/code/kiwinotes").project == "kiwinotes")
        #expect(agent("/home/dev/code/work/web-server").project == "work/web-server")
        #expect(agent("/home/dev/other/thing").project == "thing")
        #expect(agent("/home/dev/code/work/web-server").displayCwd == "~/code/work/web-server")
        #expect(agent("/tmp/x").displayCwd == "/tmp/x")
    }
}
