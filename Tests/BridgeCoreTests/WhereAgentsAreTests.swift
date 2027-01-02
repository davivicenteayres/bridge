import Foundation
import Testing

@testable import BridgeCore

@Suite struct WhereAgentsAreTests {
    private struct Shared: Decodable {
        struct Other: Decodable {
            var name: String
            var agents: Int
        }
        struct Case: Decodable {
            var here: String
            var there: String
            var hasHere: Bool
            var hasThere: Bool
            var others: [Other]
            var title: String
        }
        var cases: [Case]
    }

    @Test func onlyComputersWithAgentsCountAndBothAppsSayTheSame() throws {
        let repo = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let shared = try JSONDecoder().decode(Shared.self, from: Data(contentsOf: repo.appending(path: "Tests/shared/where-agents-are.json")))
        #expect(shared.cases.count == 9)
        for one in shared.cases {
            let others = one.others.map { WhereAgentsAre.Place(name: $0.name, agents: $0.agents) }
            #expect(WhereAgentsAre.title(here: one.here, hasHere: one.hasHere, there: one.there, hasThere: one.hasThere, others: others) == one.title)
        }
    }

    @Test("sem um Windows, o título nunca fala dele nem inventa onde estão os agentes")
    func withoutAWindowsTheTitleNamesOnlyWhoIsThere() {
        func title(_ hasHere: Bool, _ agents: Int) -> String {
            WhereAgentsAre.title(besides: "Mac", hasHere: hasHere, others: [.init(name: "Servidor", agents: agents)])
        }
        #expect(title(false, 0) == Words.Parking.nobody)
        #expect(title(false, 1) == Words.WhereAgentsAre.only(computer: "Servidor"))
        #expect(title(true, 0) == Words.WhereAgentsAre.here(computer: "Mac"))
        #expect(title(true, 1) == Words.WhereAgentsAre.many(count: 2))
    }

    @Test func whoIsSilentWaitingOrAtHomeIsNotCountedTwice() throws {
        func machine(_ at: Int) throws -> HostMachine { try #require(HostMachine(String(repeating: "0\(at)", count: 32))) }
        let names = ["Servidor", "Mudo", "Novo", "Windows"]
        let computers = try names.enumerated().map { at, name in
            HostComputer(machine: try machine(at + 1), name: name, system: .linux, controls: false, waiting: name == "Novo")
        }
        let agents = ["a", "b"].map {
            HostAgentList.Agent(
                kind: .claude, id: $0, name: $0, project: "", shown: .ready, inTerminal: false, canStop: true, runningSinceMs: nil, messagesWaiting: 0,
                isMoving: false)
        }
        let list = HostAgentList(agents: agents, leftOut: 0, presets: [], projects: [], lastMessages: [])
        let lists = Dictionary(uniqueKeysWithValues: computers.map { ($0.machine, list) })
        let spokes = ComputerHub.spokes(home: nil, computers: computers, lists: lists, problems: [computers[1].machine])
        let seen = WhereAgentsAre.others(spokes, lists: lists, besides: computers[3].machine)
        #expect(seen.map(\.name) == ["Servidor", "Mudo", "Novo"] && seen.map(\.agents) == [2, 0, 0])
    }
}
