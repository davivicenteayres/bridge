import BridgeCore
import Testing

@testable import KiwiBridge

@Suite("O que o cartão de desligar diz de cada estado")
struct PausesHereTests {
    @Test("quem nunca teve um Windows desliga tudo, e nada lhe fala de Windows", arguments: [false, true])
    func aloneNeverSpeaksOfWindows(hasOthers: Bool) throws {
        let alone = PausesHere.alone(hasOthers: hasOthers)
        #expect(alone.button == Words.Parking.all && alone.ask == Words.Parking.askAll)
        let line = try #require(alone.line)
        for words in [alone.button, alone.ask, line, alone.whoGoesOn ?? ""] { #expect(!words.contains("Windows"), "\(words)") }
        #expect(line.contains(Words.Parking.othersGoOn) == hasOthers)
        #expect(alone.whoGoesOn == (hasOthers ? Words.Parking.othersGoOn : nil))
    }

    @Test("sem o caminho de casa, o cartão diz sempre que os do Windows continuam, com ou sem o painel de outro aberto", arguments: [false, true])
    func aClosedHomeComesFirst(isAway: Bool) {
        func of(isAlone: Bool = false, isHomeClosed: Bool = false) -> PausesHere {
            .of(isAlone: isAlone, hasOthers: true, isHomeClosed: isHomeClosed, isAway: isAway)
        }
        #expect(of(isHomeClosed: true) == .homeClosed && of(isAlone: true, isHomeClosed: true) == .homeClosed)
        #expect(of(isAlone: true) == .alone(hasOthers: true))
        #expect(of() == (isAway ? .windowsAway : .both))
    }

    @Test("com o Windows pela internet, ou sem o caminho de casa, só o Mac desliga")
    func onlyTheMacWhenWindowsGoesOn() {
        for (pauses, goesOn) in [(PausesHere.windowsAway, Words.Parking.windowsAway), (.homeClosed, Words.Parking.windowsGoesOn)] {
            #expect(pauses.button == Words.Parking.onlyMac && pauses.ask == Words.Parking.askOnlyMac && pauses.whoGoesOn == goesOn)
        }
        #expect(PausesHere.both.button == Words.Parking.all && PausesHere.both.line == nil)
    }
}
