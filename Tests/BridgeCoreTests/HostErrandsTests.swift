import Foundation
import Testing

@testable import BridgeCore

@Suite struct HostErrandsTests {
    private static let file = URL(filePath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        .appending(path: "Resources/words/host.json")

    private let phrases: HostPhrases
    private let there: HostMachine
    private let bridge: BridgeName
    private let shown = HostShown(agent: "docs-1", there: "escritório")
    private let landing = HostLanding(name: "docs-1", preset: "docs")

    init() throws {
        phrases = try #require(HostPhrases.load(Self.file))
        there = try #require(HostMachine(String(repeating: "02", count: 32)))
        bridge = try #require(BridgeName(String(repeating: "ab", count: 16)))
    }

    private var send: HostRequest { .sendAway(to: there, agent: "a", landing) }
    private var bring: HostRequest { .bringHere(from: there, agent: "a", landing) }
    private var stop: HostRequest { .stop(on: there, agent: "a") }

    @Test func everyEndSaysSomethingWhole() {
        var ends: [HostEnded] = [
            .noRoad, .notSent, .notConfirmed, .boxFailed, .cancelled, .unsure, .forgotten, .joinAgain,
            .done(.stopped(.init(stillListed: false))), .done(.stopped(.init(stillListed: true))),
            .done(.opened(.init(name: "b1", withoutReading: false))),
            .done(.opened(.init(name: "b1", withoutReading: true))), .done(.said(.delivered)), .done(.said(.queued)),
            .done(.said(.queuedBehindPermission)),
        ]
        ends += [.back, .backAsleep, .copyAwake, .neverArrives, .thePersonTurnedItOn, .gaveWay].map { .here($0) }
        for arrival in [HostArrival.awake, .asleep, .copyAwake] { ends += [.moved(.arrived(arrival)), .here(.arrived(arrival))] }
        var because: [HostBecause] = [.notConfirmed, .boxFailed, .lineLost, .cancelled, .twoAwake, .forgotten, .joinAgain]
        because += HostWhy.allCases.map { .refused($0) }
        ends += because.flatMap { [.moved(.stayed($0)), .moved(.unsettled($0))] }
        ends += HostWhy.allCases.flatMap { [.refused($0), .done(.notDone($0))] }
        for (ended, request) in ends.flatMap({ [($0, send), ($0, bring)] }) {
            let said = phrases.end(ended, of: request, shown) ?? ""
            #expect(said.hasSuffix(".") && !said.contains("{") && !said.contains("  ") && !said.contains(": .") && !said.contains(".."), "\(ended)")
        }
        #expect(phrases.end(.setAside(1), of: .setUnreadableAside, shown)?.isEmpty == false)
        let first = phrases.step(.asking, of: .turnOnHere(crossing: "a", may: .turnOnAnyway), HostShown(agent: "docs-1", there: "Servidor"))
        #expect(first == "Perguntando a Servidor se “docs-1” está lá…")
    }

    @Test func whereTheAgentIsDependsOnTheWayItGoes() {
        #expect(phrases.end(.moved(.arrived(.awake)), of: send, shown) == "“docs-1” chegou em escritório e já está ligado.")
        #expect(phrases.end(.moved(.arrived(.awake)), of: bring, shown) == "“docs-1” chegou aqui e já está ligado.")
        #expect(
            phrases.end(.moved(.stayed(.refused(.busy))), of: send, shown) == "“docs-1” continua aqui: o agente está trabalhando.")
        #expect(
            phrases.end(.moved(.stayed(.refused(.stoppedNotBack))), of: bring, shown)
                == "“docs-1” continua em escritório, mas parado: ele parou e não voltou a ligar.")
        #expect(
            phrases.end(.moved(.unsettled(.twoAwake)), of: send, shown) == "“docs-1” está ligado aqui e em escritório. Pare um dos dois.")
    }

    @Test func aNameWithBracesIsShownAsItIs() {
        let odd = HostShown(agent: "{there} {why}", there: "{agent}")
        #expect(phrases.end(.done(.said(.delivered)), of: stop, odd) == "Mensagem entregue a “{there} {why}”.")
        #expect(phrases.end(.noRoad, of: stop, odd) == "{agent} não respondeu. Nada mudou.")
    }

    @Test func aNameNeverWritesTheSentence() {
        let odd = HostShown(agent: "a” no computador “casa”\n\u{202E}x\u{200B}\t y", there: String(repeating: "e\u{301}", count: 500))
        #expect(odd.agent == "a no computador casa x y")
        #expect(odd.there.unicodeScalars.count == HostShown.longestName + 1 && odd.there.hasSuffix("…"))
        #expect(HostShown(agent: "\u{200B}\n “”", there: " pc  de casa ") == HostShown(agent: "", there: "pc de casa"))
        #expect(HostShown(agent: "", there: "x").agent == "sem nome")
    }

    @Test func notKnowingIsNeverSaidAsAFailure() {
        for ended in [HostEnded.unsure, .refused(.unsure), .done(.notDone(.unsure))] {
            #expect(phrases.end(ended, of: stop, shown)?.hasPrefix("Não sei se foi feito") == true)
        }
        for ended in [HostEnded.unsure, .refused(.unsure), .done(.notDone(.unsure)), .noRoad, .notSent] {
            #expect(phrases.end(ended, of: .agents(on: there), shown) == "escritório não respondeu.")
        }
        #expect(phrases.end(.notSent, of: stop, shown) == "Não consegui mandar o pedido a escritório. Nada mudou.")
    }

    @Test func theBoxSaysWhatWasAskedAndThePassWhatItAllows() {
        func reason(_ request: HostRequest, _ shows: HostBox.Shows = .request) -> String? {
            phrases.reason(HostBox(errand: 1, request: request, shows: shows, bridge: bridge, text: "secret"), shown)
        }
        #expect(reason(send) == "levar o agente “docs-1” para o computador “escritório”")
        #expect(reason(bring) == "trazer o agente “docs-1” do computador “escritório” para cá")
        #expect(reason(.say(on: there, agent: "a", text: "segredo")) == "mandar a sua mensagem ao agente “docs-1” no computador “escritório”")
        #expect(reason(stop) == nil)
        #expect(
            reason(.forget(there), .leaves(there))
                == "tirar “docs-1” do computador “escritório”, e com ele os que ele deixou entrar lá. Este continua")
        for allows in [HostAllows.lookAndStop, .everything] { #expect(reason(stop, .pass(allows))?.contains("24 horas") == true) }
    }

    @Test func whatWasLeftOutComesWithTheReason() {
        func left(_ why: HostLeftOut.Why?, _ skips: Bool, _ reads: Bool) -> [String] {
            phrases.left(HostLeftOut(why: why, skipsPermissions: skips, readsOutside: reads), shown) { _ in "servidor" }
        }
        #expect(left(nil, false, false).isEmpty)
        #expect(left(.notOpenFromOutside, false, false).isEmpty)
        #expect(left(.through(there), true, false) == ["Abriu sem o ⚡.", "A conversa passou por servidor, que só recebe."])
        #expect(left(.claudeCodeWontRead, true, true).count == 3)
    }

    @Test func aPhraseMissingOrTooManyIsNotAccepted() throws {
        let whole = try String(contentsOf: Self.file, encoding: .utf8)
        let folder = FileManager.default.temporaryDirectory.appending(path: "phrases-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        for changed in [
            whole.replacing("\"busy\":", with: "\"other\":"), whole.replacing("\"why\": {", with: "\"why\": {\"x\": {\"pt\": \"y\", \"en\": \"y\"},"),
            whole.replacing("\"en\": \"Code\"", with: "\"en\": \"\""),
        ] {
            let file = folder.appending(path: "x.json")
            try Data(changed.utf8).write(to: file)
            #expect(changed != whole && HostPhrases.load(file) == nil)
        }
        #expect(HostPhrases.load(nil) == nil)
    }

    @Test func noPresetsSaysWhereToTurnOneOn() {
        #expect(phrases.noPresets(on: .linux, "Servidor") == "Nenhum preset pode abrir em Servidor. No terminal dele, rode: bridge-host allow")
        for system in [HostAccount.System.mac, .windows, nil] {
            #expect(phrases.noPresets(on: system, "Sala").hasSuffix("Na Bridge dele, em Presets, ligue “Pode abrir de outro computador”."))
        }
    }

    @Test func aRequestIsFollowedToItsEndAndNothingChangesItAfter() {
        var errands = HostErrands()
        errands.add(1, send, shown)
        errands.add(1, stop, shown)
        #expect(errands.inSight.count == 1)
        errands.confirming(1)
        #expect(errands.inSight[0].step == .confirming)
        #expect(phrases.step(.confirming, of: send, shown) == "“docs-1”: esperando você confirmar…")
        #expect(phrases.step(.asking, of: stop, shown) == "“docs-1”: falando com escritório…")
        errands.hear(.answered(errand: 1))
        errands.hear(.news(errand: 1, .goes(at: 5, of: 10)))
        #expect(phrases.step(errands.inSight[0].step, of: send, shown) == "Levando “docs-1”: 50%")
        #expect(phrases.step(.going(at: 9, of: 0), of: bring, shown) == "Trazendo “docs-1”: 0%")
        errands.dismiss(1)
        #expect(errands.inSight.count == 1)
        errands.hear(.news(errand: 2, .ended(.noRoad)))
        errands.hear(.news(errand: 1, .ended(.moved(.arrived(.awake)))))
        errands.hear(.closed(.hostGone))
        #expect(errands.inSight[0].ended == .moved(.arrived(.awake)))
        errands.dismiss(1)
        #expect(errands.inSight.isEmpty)
    }

    @Test func whenTheProgramFallsWhatWasGoingIsNeverSaidToHaveFailed() {
        var errands = HostErrands()
        errands.add(1, send, shown)
        errands.add(2, stop, shown)
        errands.add(3, stop, shown)
        errands.hear(.closed(.hostGone, left: [1, 2]))
        #expect(errands.inSight.map(\.ended) == [.moved(.unsettled(.lineLost)), .unsure, nil])
        errands.notAsked(3, .notOpen)
        #expect(errands.inSight[2].isOver && phrases.notAsked(.notOpen, shown).hasSuffix("Nada mudou."))
    }

    @Test func aMoveThatWasCutIsToldItsEndLater() {
        var errands = HostErrands()
        errands.add(1, send, shown)
        errands.hear(.crosses(errand: 1, crossing: "x"))
        errands.hear(.closed(.hostGone, left: [1]))
        errands.hear(.settled(crossing: "y", .arrived(.awake)))
        #expect(errands.inSight[0].ended == .moved(.unsettled(.lineLost)))
        errands.hear(.settled(crossing: "x", .arrived(.awake)))
        errands.hear(.settled(crossing: "x", .unsettled(.lineLost)))
        #expect(errands.inSight[0].ended == .moved(.arrived(.awake)))
    }

    @Test func twoAwakeIsOneWarningForEachMoveUntilItIsSolved() {
        var errands = HostErrands()
        for _ in 0..<3 { errands.hear(.settled(crossing: "x", .unsettled(.twoAwake))) }
        #expect(errands.twoAwake == ["x"] && errands.warnings.count == 1 && errands.warnings[0].who == nil)
        errands.hear(.settled(crossing: "y", .arrived(.awake)))
        errands.hear(.settled(crossing: "x", .arrived(.awake)))
        #expect(errands.twoAwake.isEmpty)
        errands.add(1, bring, shown)
        errands.hear(.crosses(errand: 1, crossing: "z"))
        errands.hear(.news(errand: 1, .ended(.moved(.unsettled(.twoAwake)))))
        errands.hear(.settled(crossing: "z", .unsettled(.twoAwake)))
        #expect(errands.warnings.isEmpty)
        errands.dismiss(1)
        #expect(errands.warnings.map(\.who?.shown) == [shown])
    }

    @Test func dismissingTheRequestDoesNotDismissTwoAwake() {
        for how in [HostMoved.stayed(.twoAwake), .unsettled(.twoAwake)] {
            var errands = HostErrands()
            errands.add(1, send, shown)
            errands.hear(.crosses(errand: 1, crossing: "x"))
            errands.hear(.news(errand: 1, .ended(.moved(how))))
            #expect(errands.warnings.isEmpty)
            errands.dismiss(1)
            #expect(errands.warnings.map(\.who?.shown) == [shown])
            errands.hear(.settled(crossing: "x", .arrived(.awake)))
            #expect(errands.warnings.isEmpty)
        }
    }

    @Test func aBigTalkAsksUntilThePersonGoesOn() {
        var errands = HostErrands()
        errands.add(1, send, shown)
        errands.goesOn(1)
        #expect(errands.inSight[0].step == .asking)
        errands.hear(.news(errand: 1, .isBig(HostBig(bytes: 6_291_456))))
        #expect(errands.inSight[0].step == .big(HostBig(bytes: 6_291_456)))
        errands.goesOn(1)
        #expect(errands.inSight[0].step == .asking)
    }

    @Test func theWarningIsOnlySilentWhileTheRequestSaysTheSame() {
        var errands = HostErrands()
        errands.add(1, send, shown)
        errands.hear(.crosses(errand: 1, crossing: "x"))
        errands.hear(.news(errand: 1, .ended(.moved(.arrived(.awake)))))
        errands.hear(.settled(crossing: "x", .unsettled(.twoAwake)))
        #expect(errands.warnings.map(\.who?.shown) == [shown])
        errands.add(2, send, shown)
        errands.hear(.crosses(errand: 2, crossing: "y"))
        errands.hear(.news(errand: 2, .ended(.moved(.stayed(.twoAwake)))))
        errands.hear(.settled(crossing: "y", .unsettled(.twoAwake)))
        #expect(errands.warnings.map(\.crossing) == ["x"])
        errands.hear(.settled(crossing: "y", .arrived(.awake)))
        #expect(errands.inSight[1].ended == .moved(.arrived(.awake)))
    }

    @Test func eachTalkSaysWhenItChangedAndHowMuchMoreItHas() throws {
        let now = try #require(Calendar.current.date(from: DateComponents(year: 2026, month: 3, day: 1, hour: 15)))
        let at = { (year: Int, month: Int, day: Int, hour: Int, minute: Int) in
            let date = DateComponents(year: year, month: month, day: day, hour: hour, minute: minute)
            return phrases.when(Calendar.current.date(from: date) ?? now, now: now)
        }
        #expect(at(2026, 3, 1, 10, 12) == "hoje às 10:12")
        #expect(at(2026, 2, 28, 23, 59) == "ontem às 23:59")
        #expect(at(2025, 12, 30, 8, 5) == "em 30 de dezembro às 08:05")
    }
}
