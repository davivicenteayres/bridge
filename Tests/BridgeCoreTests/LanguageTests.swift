import Foundation
import Testing

@testable import BridgeCore

@Suite struct LanguageTests {
    private struct Shared: Decodable {
        struct Case: Decodable {
            var why: String
            var saved: String?
            var hadBridge: Bool
            var preferred: [String]
            var speaks: Language
        }
        var cases: [Case]
    }

    private static let repo = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()

    @Test func theLanguageIsTheOneChosenOrTheOneTheSystemSpeaks() throws {
        let shared = try JSONDecoder().decode(Shared.self, from: Data(contentsOf: Self.repo.appending(path: "Tests/shared/language.json")))
        #expect(shared.cases.count > 10)
        for one in shared.cases {
            #expect(Language.speaks(saved: one.saved, hadBridge: one.hadBridge, preferred: one.preferred) == one.speaks, "\(one.why)")
        }
    }

    @Test func anAnswerToAnotherComputerCanBeInItsLanguage() async {
        func said() -> String { Words.WhereAgentsAre.many(count: 3) }
        #expect(said() == "Seus agentes estão em 3 computadores")
        let told = await Language.answering(in: .en) {
            await Task.yield()
            return said()
        }
        #expect(told == "Your agents are on 3 computers" && Language.now == .pt)
        #expect(Language.saying(in: .en) { Words.WhereAgentsAre.both } == "Your agents are on both computers")
    }

    @Test func theSharedPhrasesAreWholeInBothLanguages() throws {
        let phrases = try #require(HostPhrases.load(Self.repo.appending(path: "Resources/words/host.json")))
        let now = Date(timeIntervalSince1970: 1_797_261_269)
        Language.saying(in: .en) {
            let shown = HostShown(agent: "docs-1", there: "")
            #expect(shown.there == "unnamed")
            let moved = phrases.end(
                .moved(.stayed(.refused(.busy))), of: .stop(on: HostMachine(String(repeating: "02", count: 32))!, agent: "a"),
                HostShown(agent: "docs-1", there: "Office"))
            #expect(moved == "“docs-1” is still here: the agent is working.")
            #expect(phrases.when(now, now: now).hasPrefix("today at "))
        }
        #expect(phrases.when(now, now: now).hasPrefix("hoje às "))
    }

    @Test func theClockHas24HoursInBothLanguages() throws {
        let evening = try #require(Calendar.current.date(from: DateComponents(year: 2026, month: 3, day: 1, hour: 20, minute: 55)))
        #expect(Language.clock(evening) == "20:55" && Language.day(evening) == "1 de março")
        Language.saying(in: .en) { #expect(Language.clock(evening) == "20:55" && Language.day(evening) == "March 1") }
    }

    @Test func theHostIsToldTheLanguageOfTheBridge() async throws {
        #expect(HostTalk.spoken == ["BRIDGE_LANGUAGE": "pt"])
        let told = Language.saying(in: .en) { HostTalk.spoken }
        let pipe = try #require(ProcessEloPipe.start("/bin/sh", ["-c", "echo $BRIDGE_LANGUAGE"], telling: told))
        var heard: [EloLineEvent] = []
        for await line in pipe.incoming { heard.append(line) }
        #expect(heard == [.line("en")])
    }
}
