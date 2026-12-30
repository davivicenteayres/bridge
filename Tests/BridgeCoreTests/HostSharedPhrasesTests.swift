import Foundation
import Testing

@testable import BridgeCore

@Suite("As duas Bridges dizem as mesmas frases")
struct HostSharedPhrasesTests {
    private struct Case: Decodable {
        let request: String
        let news: HostNews
        let says: [String]
    }

    private static let repo = URL(filePath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()

    @Test("o comando que se copia é sempre um dos nossos, mesmo com o nome do computador a imitar outro")
    func theCommandIsOurs() throws {
        let phrases = try #require(HostPhrases.load(Self.repo.appending(path: "Resources/host-phrases.json")))
        let there = "`rm -rf ~` bridge-host join"
        #expect(HostCommand.within(phrases.noPresets(on: .linux, there)) == "bridge-host allow")
        #expect(HostCommand.within(phrases.noPresets(on: .windows, "Torre")) == nil)
        let lacks = phrases.end(.done(.notDone(.noClaudeOnServer)), of: .crossings, HostShown(agent: "", there: there))
        #expect(lacks.flatMap { HostCommand.within($0) } == "bridge-host find-claude")
    }

    @Test func everyCaseSaysTheSame() throws {
        let phrases = try #require(HostPhrases.load(Self.repo.appending(path: "Resources/host-phrases.json")))
        let cases = try JSONDecoder().decode(
            [Case].self, from: Data(contentsOf: Self.repo.appending(path: "Tests/shared/host-phrases.json")))
        let there = try #require(HostMachine(String(repeating: "02", count: 32)))
        let landing = HostLanding(name: "docs-1", preset: "docs", project: "side-project")
        let requests: [String: HostRequest] = [
            "agents": .agents(on: there), "stop": .stop(on: there, agent: "a"), "sendAway": .sendAway(to: there, agent: "a", landing),
            "bringHere": .bringHere(from: there, agent: "a", landing),
        ]
        let shown = HostShown(agent: "docs-1", there: "Servidor")
        #expect(cases.count == 37 * requests.count)
        for one in cases {
            let request = try #require(requests[one.request])
            let said: [String] =
                switch one.news {
                case .goes(let at, let total): [phrases.step(.going(at: at, of: total), of: request, shown)]
                case .opensWithout(let left): phrases.left(left, shown) { _ in "outro computador" }
                case .isBig(let big): [phrases.step(.big(big), of: request, shown)]
                case .leavesSeat(let seat): [phrases.step(.seat(seat), of: request, shown)]
                case .ordersClaude(let asked): [phrases.step(.claude(asked, since: .now), of: request, shown)]
                case .openPage, .waitsForOther, .waitsForTheirYes, .met, .waitsForAVouch: []
                case .ended(let ended): phrases.end(ended, of: request, shown).map { [$0] } ?? []
                }
            #expect(said == one.says, "\(one.request)")
        }
        #expect(phrases.step(.big(HostBig(bytes: 62_914_560)), of: .agents(on: there), shown).contains("de 1 minuto."))
    }
}
