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
}
