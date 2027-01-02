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

    @Test func aNewBridgeFollowsTheSystemAndAnOldOneStaysInPortuguese() throws {
        let name = "language-\(UUID().uuidString)"
        let defaults = try #require(UserDefaults(suiteName: name))
        let folder = URL.temporaryDirectory.appending(path: name)
        defer {
            defaults.removePersistentDomain(forName: name)
            try? FileManager.default.removeItem(at: folder)
        }
        #expect(LanguageChoice.atOpening(defaults, folder: folder) == .system)
        defaults.set(true, forKey: AutoAccept.key)
        #expect(LanguageChoice.atOpening(defaults, folder: folder) == .system)

        defaults.set("fr", forKey: LanguageChoice.key)
        #expect(LanguageChoice.atOpening(defaults, folder: folder) == .pt)
        #expect(defaults.string(forKey: LanguageChoice.key) == "pt")

        defaults.removePersistentDomain(forName: name)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try Data("[]".utf8).write(to: folder.appending(path: "presets.json"))
        #expect(LanguageChoice.atOpening(defaults, folder: folder) == .pt)
        defaults.set(LanguageChoice.en.rawValue, forKey: LanguageChoice.key)
        #expect(LanguageChoice.atOpening(defaults, folder: folder) == .en)
    }

    @Test func theSystemChoiceAsksTheSystemAndTheDemoAsksItsArguments() {
        #expect(LanguageChoice.system.speaks(preferred: ["fr-FR", "pt-PT"]) == .pt)
        #expect(LanguageChoice.system.speaks(preferred: ["en-GB", "pt-BR"]) == .en)
        #expect(LanguageChoice.pt.speaks(preferred: ["en-GB"]) == .pt)
        #expect(LanguageChoice.demo(["Bridge", "--demo", "--demo-language", "en"]) == .en)
        for odd in [["--demo"], ["--demo-language"], ["--demo-language", "fr"]] { #expect(LanguageChoice.demo(odd) == .pt) }
    }

    @Test func theTextsOfTheMacItselfComeInTheLanguageOfTheBridge() {
        #expect(Language.first(.pt, of: ["en-GB", "pt-PT", "fr"]) == ["pt-PT", "en-GB", "fr"])
        #expect(Language.first(.en, of: ["en-GB", "pt-BR"]) == ["en-GB", "pt-BR"])
        #expect(Language.first(.pt, of: ["en"]) == ["pt-BR", "en"])
        #expect(Language.first(.en, of: []) == ["en"])
    }

    @Test func whatGoesWrongIsToldInEnglishToo() throws {
        try Language.saying(in: .en) {
            let (here, there) = (
                ProjectFolder(place: "Mac") { _ in CommandResult(exitCode: 1) }, ProjectFolder(place: "Windows") { _ in CommandResult(exitCode: 1) }
            )
            #expect(here.stayed("docs-b1").hasPrefix("The project folder on your Mac changed during the move"))
            #expect(there.committed(over: "0123456789abcdef").hasSuffix("on top of Bridge's own commit (0123456789)."))
            #expect(HostLanding.nameProblem("-x") == "The name can't start with “-”.")
            #expect(HostLanding.nameProblem(String(repeating: "x", count: 81)) == "The name can have up to 80 characters.")
            #expect(HostLanding.nameProblem("a\u{7}") == "The name has a character that can't be used.")
            let silent = WindowsBridge.parseWindows(CommandResult(exitCode: 255, timedOut: true))
            #expect(silent.problems == ["Bridge couldn't reach Windows. Is it on and on the same network? (no answer in time)"])
            let untold = try #require(ReadOutsideGate.problem(nil, on: .mac))
            #expect(untold.hasPrefix("Bridge couldn't tell the version of Claude Code on your Mac"))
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
