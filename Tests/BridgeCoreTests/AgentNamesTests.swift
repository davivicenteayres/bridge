import Foundation
import Testing
@testable import BridgeCore

@Suite struct AgentNamesTests {
    @Test(arguments: ["side-project", "work/web-server", "a.b_c"])
    func goodProjects(p: String) { #expect(AgentNames.isValidProject(p)) }

    @Test(arguments: ["", "../x", "a/../b", "/abs", "a//b", "a/", "x y", "a;b", "$(x)", "proj\u{00e9}", "-x", "work/-rf"])
    func badProjects(p: String) { #expect(!AgentNames.isValidProject(p)) }

    @Test(arguments: ["b1", "rev", "bug_hunter-2"])
    func goodTabs(t: String) { #expect(AgentNames.isValidTab(t)) }

    @Test(arguments: ["", "a b", "a'b", "-n", String(repeating: "x", count: 31)])
    func badTabs(t: String) { #expect(!AgentNames.isValidTab(t)) }

    @Test func sessionIDs() {
        #expect(WindowsBridge.isValidSessionID("3f2a9c1e-0b4d-4f6a-9b8c-9d0e1f2a3b4c"))
        #expect(!WindowsBridge.isValidSessionID("a b"))
        #expect(!WindowsBridge.isValidSessionID("x;rm"))
        #expect(!WindowsBridge.isValidSessionID(""))
        #expect(!WindowsBridge.isValidSessionID("-h"))
        #expect(!WindowsBridge.isValidSessionID(String(repeating: "a", count: 65)))
    }
}
