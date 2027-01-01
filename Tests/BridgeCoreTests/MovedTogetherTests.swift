import Foundation
import Testing

@testable import BridgeCore

@Suite struct MovedTogetherTests {
    private struct Shared: Decodable {
        struct Agent: Decodable {
            var name: String
            var outcome: String
            var why: String?
        }
        struct Case: Decodable {
            var to: String
            var from: String
            var agents: [Agent]
            var title: String
            var lines: [String]
        }
        var cases: [Case]
    }

    @Test func bothAppsSayWhoCameWithTheSameWords() throws {
        let repo = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let shared = try JSONDecoder().decode(Shared.self, from: Data(contentsOf: repo.appending(path: "Tests/shared/moved-together.json")))
        #expect(shared.cases.count == 5)
        for one in shared.cases {
            let agents = one.agents.map { agent in
                MovedTogether.One(name: agent.name, outcome: agent.outcome == "done" ? .done : agent.why.map { .failed($0) } ?? .notTried)
            }
            let together = MovedTogether(agents: agents, to: one.to, from: one.from)
            #expect(together.title == one.title)
            #expect(together.lines == one.lines)
        }
    }
}
