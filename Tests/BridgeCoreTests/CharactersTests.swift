import Foundation
import Testing
@testable import BridgeCore

@Suite struct AgentRoleTests {
    @Test(arguments: [
        ("lead", AgentRole.lead), ("builder", .builder), ("construtor", .builder), ("b1", .builder), ("builder3", .builder),
        ("rev", .reviewer), ("revs2", .reviewer), ("reavy", .reviewer), ("r3", .reviewer),
        ("bug", .bugHunter), ("hunter", .bugHunter), ("h1", .bugHunter), ("bug-hunter", .bugHunter),
        ("exp", .explorer), ("explorador", .explorer), ("e4", .explorer), ("exp20", .explorer),
        ("rel", .releaser), ("release", .releaser), ("rel1", .releaser), ("B1", .builder),
    ])
    func wordsThatNameARole(word: String, role: AgentRole) {
        #expect(AgentRole(word: word) == role)
    }

    @Test(arguments: ["b", "r", "e", "h", "b0", "b21", "lead1", "opus", "high", "dudu", "", "12"])
    func wordsThatDoNot(word: String) {
        #expect(AgentRole(word: word) == nil)
    }

    @Test(arguments: [
        ("side-project-b1", AgentRole.builder), ("b-1", .builder), ("web-server-rev", .reviewer), ("web_server_exp", .explorer),
        ("painel novo r2", .reviewer), ("bug-hunter", .bugHunter), ("bug-hunter-2", .bugHunter),
    ])
    func aSessionNameSaysTheRoleInItsLastWord(name: String, role: AgentRole) {
        #expect(AgentRole(name: name) == role)
    }

    @Test(arguments: ["side-project", "rev-side-project", "notas-e", "v-2", "2", "", "-"])
    func aNameWithoutARoleHasNone(name: String) {
        #expect(AgentRole(name: name) == nil)
    }

    @Test func theWordsAfterCcdWinOverTheTab() {
        #expect(AgentRole.of(args: "rev --model opus", tab: "rev") == .reviewer)
        #expect(AgentRole.of(args: "builder -n dudu", tab: "dudu") == .builder)
        #expect(AgentRole.of(args: "haiku -n b1", tab: "b1") == .builder)
        #expect(AgentRole.of(args: "-n rev", tab: "rev") == .reviewer)
        #expect(AgentRole.of(args: "sonnet high", tab: nil) == nil)
        #expect(AgentRole.of(args: "", tab: "lead") == .lead)
    }

    @Test func anAgentIsCalledByItsTab() {
        let named = Agent(pid: 1, block: "b", claudeSessionID: "s", cwd: "/x", args: "builder -n dudu", sessionName: "dudu")
        #expect(named.name == "dudu")
        #expect(named.role == .builder)
        let bare = Agent(pid: 1, block: "b", claudeSessionID: "s", cwd: "/x", args: "exp2")
        #expect(bare.name == "exp2")
        #expect(bare.role == .explorer)
    }
}

@Suite struct CharactersTests {
    @Test func everyRoleHasItsCharacter() {
        #expect(AgentRole.allCases.map { AgentCharacter.of($0).id } == ["cat", "ghost", "shield", "spider", "magnifier", "rocket"])
        #expect(AgentCharacter.of(nil).id == "chat")
        #expect(AgentCharacter.all.count == 7)
    }

    @Test(arguments: AgentCharacter.all)
    func bodiesAreReadable(character: AgentCharacter) throws {
        let segments = try SVGPath.parse(character.body)
        #expect(segments.first.map { if case .move = $0 { true } else { false } } == true)
        #expect(segments.last == .close)
        for segment in segments {
            let points: [SVGPoint] =
                switch segment {
                case .move(let p), .line(let p): [p]
                case .cubic(_, _, let to): [to]
                case .close: []
                }
            for p in points {
                #expect((0...100).contains(p.x) && (0...100).contains(p.y), "\(character.id): \(p)")
            }
        }
        let eyes = character.eyeCenters
        #expect(eyes.right.x - eyes.left.x == character.eyes.spacing)
    }
}

@Suite struct SVGPathTests {
    @Test func absoluteAndRelativeCommands() throws {
        #expect(
            try SVGPath.parse("M10 20L30 40H50V60Z") == [
                .move(SVGPoint(10, 20)), .line(SVGPoint(30, 40)), .line(SVGPoint(50, 40)), .line(SVGPoint(50, 60)), .close,
            ])
        #expect(
            try SVGPath.parse("m10,20 l5-5 h-3 v2.5z") == [
                .move(SVGPoint(10, 20)), .line(SVGPoint(15, 15)), .line(SVGPoint(12, 15)), .line(SVGPoint(12, 17.5)), .close,
            ])
    }

    @Test func pairsAfterAMoveAreLines() throws {
        #expect(try SVGPath.parse("M0 0 10 0 10 10") == [.move(SVGPoint(0, 0)), .line(SVGPoint(10, 0)), .line(SVGPoint(10, 10))])
    }

    @Test func afterCloseThePenIsBackAtTheStart() throws {
        let segments = try SVGPath.parse("M10 10L20 10Zl5 5")
        #expect(segments.last == .line(SVGPoint(15, 15)))
    }

    @Test func aQuadraticBecomesACubicWithTheSameEnds() throws {
        let segments = try SVGPath.parse("M0 0Q30 60 60 0")
        #expect(segments == [.move(SVGPoint(0, 0)), .cubic(control1: SVGPoint(20, 40), control2: SVGPoint(40, 40), to: SVGPoint(60, 0))])
    }

    @Test func anArcBecomesQuarterTurns() throws {
        let segments = try SVGPath.parse("M0 0A10 10 0 0 1 20 0")
        guard segments.count == 3, case .cubic(_, _, let middle) = segments[1], case .cubic(_, _, let end) = segments[2] else {
            Issue.record("esperava um move e dois cúbicos, veio \(segments)")
            return
        }
        #expect(abs(middle.x - 10) < 1e-9 && abs(middle.y + 10) < 1e-9)
        #expect(end == SVGPoint(20, 0))
    }

    @Test func theSweepFlagPicksTheSide() throws {
        let segments = try SVGPath.parse("M0 0A10 10 0 0 0 20 0")
        guard case .cubic(_, _, let middle) = segments[1] else { Issue.record("sem cúbico"); return }
        #expect(abs(middle.x - 10) < 1e-9 && abs(middle.y - 10) < 1e-9)
    }

    @Test func aBrokenPathSaysWhere() {
        #expect(throws: SVGPathError.self) { try SVGPath.parse("M10") }
        #expect(throws: SVGPathError.self) { try SVGPath.parse("10 10") }
        #expect(throws: SVGPathError.self) { try SVGPath.parse("M0 0S1 1 2 2") }
    }
}
