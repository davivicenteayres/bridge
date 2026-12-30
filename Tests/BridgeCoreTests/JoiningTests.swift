import Foundation
import Testing

@testable import BridgeCore

@Suite("Juntar computador")
struct JoiningTests {
    private struct End: Decodable {
        let here: String
        let why: HostAccountWhy
        let title: String
        let lines: [String]
        let first: Joining.After
        let second: Joining.After?
    }

    private static let start = Date(timeIntervalSince1970: 1_000_000)
    private let met = HostMet(number: "048291", secondsLeft: 300, with: .init(number: 3, since: 0, saysItIs: .windows, enteredByCode: false))

    private var numbers: Joining { Joining.waiting.hearing(.met(met), now: Self.start) }
    private var confirming: Joining { numbers.sending("730264") }

    @Test("um passo de cada vez, da espera até juntado")
    func oneStepAtATime() throws {
        let theirs = confirming.hearing(.waitsForTheirYes)
        let machine = try #require(HostMachine(String(repeating: "03", count: 32)))
        let joined = theirs.hearing(.ended(.joined(machine)))
        #expect([.waiting, numbers, confirming, theirs, joined].map(\.step) == [0, 2, 3, 3, 4])
        #expect(joined == .joined(machine) && joined.hearing(.waitsForOther) == joined)
    }

    @Test("só espera pelo outro depois de o servidor responder")
    func theServerAnswersFirst() {
        #expect(Joining.calling.hearing(.waitsForOther) == .waiting)
        #expect(Joining.calling.hearing(.met(met), now: Self.start) == numbers)
        guard case .failed(let why, step: 0) = Joining.calling.hearing(.ended(.notDone(.noAnswer))) else {
            Issue.record("a server that does not answer is not a wait")
            return
        }
        #expect(why.title == "Sem ligação com o servidor")
    }

    @Test("o número vai inteiro, uma vez, e nunca o daqui, digitado ou colado")
    func theNumberIsTheOtherOne() {
        #expect(numbers.sending("73026") == numbers && numbers.sending("73026a") == numbers)
        for pasted in ["048291", "048 291", " 048-291\n"] { #expect(numbers.sending(Joining.digits(pasted)) == numbers) }
        #expect(confirming.sending("111111") == confirming)
        #expect(Joining.waiting.sending("730264") == .waiting)
        #expect(Joining.digits("730 264-9") == "730264" && Joining.digits("٧٣٠٢٦٤").isEmpty)
    }

    @Test("sem saber como acabou, nunca se diz que nada foi ligado")
    func unsureStaysUnsure() {
        for ended in [HostEnded.unknown, .unsure, .notDone(.incomplete)] { #expect(confirming.hearing(.ended(ended)) == .unsure) }
        #expect(confirming.hearing(.ended(.notDone(.wrongNumber))).step == 2)
        #expect(confirming.hearing(.ended(.notDone(.expired))).step == 3)
    }

    @Test("os dois apps dizem o mesmo em cada fim")
    func sameWordsInBothApps() throws {
        let file = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().appending(path: "shared/join-ends.json")
        let ends = try JSONDecoder().decode([End].self, from: Data(contentsOf: file)).filter { $0.here == "mac" }
        #expect(ends.count == 16)
        for end in ends { #expect(Joining.failure(end.why) == .init(end.title, end.lines, first: end.first, second: end.second)) }
    }

    @Test("o tempo conta até à hora em que acaba, e para no zero")
    func theTimeLeftIsReal() throws {
        let end = try #require(numbers.meeting?.endsAt)
        let left = { Joining.left(until: end, now: Self.start.addingTimeInterval($0)) }
        #expect([0, 48, 120, 295.5, 900].map(left) == ["Acaba em 5:00", "Acaba em 4:12", "Acaba em 3:00", "Acaba em 0:05", "Acaba em 0:00"])
    }

    @Test("a demonstração corre até ao fim")
    func theDemoReachesTheEnd() throws {
        #expect(DemoJoin.joinDone.opening().step == 4)
        #expect(Set(DemoJoin.allCases.map { $0.opening().step }) == [0, 2, 3, 4])
        var joining = DemoJoin.join.opening()
        joining = joining.hearing(try #require(DemoJoin.next(after: joining))).sending("730264")
        while let news = DemoJoin.next(after: joining) { joining = joining.hearing(news) }
        #expect(joining.step == 4)
    }
}
