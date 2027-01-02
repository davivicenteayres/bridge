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
        #expect(Joining.failure(why).title == "Sem ligação com o servidor")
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
        #expect(ends.count == 19)
        for end in ends { #expect(Joining.failure(end.why) == .init(end.title, end.lines, first: end.first, second: end.second)) }
    }

    private struct Steps: Decodable {
        let stages: [String: Int]
        let numbersFailed: [HostAccountWhy]
    }

    private static func shared<Saved: Decodable>(_ name: String, as type: Saved.Type) throws -> Saved {
        let folder = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().appending(path: "shared")
        return try JSONDecoder().decode(type, from: Data(contentsOf: folder.appending(path: name)))
    }

    @Test("falhe o que falhar, a animação para no passo que falhou, e nenhum depois dele parece feito")
    func stopsWhereItFailed() throws {
        let steps = try Self.shared("join-steps.json", as: Steps.self)
        let whys = try Self.shared("join-ends.json", as: [End].self).filter { $0.here == "mac" }.map(\.why)
        let vouch = confirming.hearing(.waitsForAVouch(HostVouchWait(secondsLeft: 240, by: [])), now: Self.start)
        let stages: [String: Joining] = [
            "calling": .calling, "waiting": .waiting, "numbers": numbers, "confirming": confirming, "theirs": confirming.hearing(.waitsForTheirYes),
            "vouch": vouch,
        ]
        #expect(Set(stages.keys) == Set(steps.stages.keys) && whys.count == 19)
        for (at, joining) in stages {
            let reached = try #require(steps.stages[at])
            #expect(joining.step == reached, "\(at)")
            for why in whys {
                let over = joining.hearing(.ended(.notDone(why)))
                #expect(over.isBad && over.step == (steps.numbersFailed.contains(why) ? min(2, reached) : reached), "\(at) \(why)")
            }
        }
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

    @Test("à espera do sim de outro computador, o número continua à vista e o prazo é o novo")
    func waitsForAnotherYes() throws {
        let mac = try #require(DemoVouch.server)
        let wait = HostNews.waitsForAVouch(HostVouchWait(secondsLeft: 60, by: [mac]))
        #expect(Joining.waiting.hearing(wait) == .waiting)
        let waits = confirming.hearing(wait, now: Self.start)
        #expect(waits.step == 3 && waits.meeting?.met == confirming.meeting?.met)
        #expect(waits.meeting?.endsAt == Self.start.addingTimeInterval(60))
        #expect(waits.hearing(.ended(.notDone(.notVouched))).isBad)
    }

    @Test("onde dar o sim só se diz quando se sabe")
    func whereToSayYes() throws {
        let (mac, tower) = (try #require(DemoVouch.server), try #require(DemoHub.laptop))
        let machines = [
            HostAccount.Computer(
                number: 1, since: 0, saysItIs: .mac, machine: mac, isYou: false, isLinkedToYou: false, isLoose: false, isForgotten: false,
                enteredByCode: false)
        ]
        func says(_ place: String) -> String { "Agora abra a Bridge \(place) e digite lá este número." }
        #expect(Vouching.place([mac], names: [:], among: machines) == says("no Mac"))
        #expect(Vouching.place([mac, tower], names: [mac: "Um Mac", tower: "Torre"], among: machines) == says("no Mac ou em “Torre”"))
        for by in [[], [mac], [mac, tower]] { #expect(Vouching.place(by, names: [:], among: []) == says("em outro computador seu")) }
        #expect(
            Vouching.leavesToo([tower], names: [tower: "Torre"], on: "Servidor") == [
                "“Torre” também perde a ligação com “Servidor”: entrou nele com o sim deste computador."
            ])
    }

    private struct VouchEnd: Decodable {
        let ended: HostEnded
        let title: String?
        let lines: [String]
        let isGood: Bool
    }

    @Test("o fim de um sim diz o mesmo nos dois apps")
    func sameWordsForAYes() throws {
        let file = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().appending(path: "shared/vouch-ends.json")
        let ends = try JSONDecoder().decode([VouchEnd].self, from: Data(contentsOf: file))
        #expect(ends.count == 11)
        for end in ends {
            let said = Vouching.said(end.ended, on: "“Servidor”")
            #expect(said?.title == end.title && said?.lines ?? [] == end.lines && said?.isGood ?? false == end.isGood)
        }
    }

    @Test func forgettingOneThatControlsSaysTheYesThatComesNext() throws {
        let machines = try ["05", "02", "04", "06"].map { try #require(HostMachine(String(repeating: $0, count: 32))) }
        func one(_ at: Int, _ name: String, controls: Bool, waiting: Bool = false) -> HostComputer {
            HostComputer(machine: machines[at], name: name, system: nil, controls: controls, waiting: waiting)
        }
        let all = [
            one(0, "Torre", controls: true), one(1, "Servidor", controls: false), one(2, "Novo", controls: false, waiting: true), one(3, "Mac", controls: true),
        ]
        let line = "Para o tirar de “Servidor”, você confirma a seguir. Saem também os que ele deixou entrar lá."
        #expect(Vouching.confirms(machines[0], controls: true, among: all) == [line])
        #expect(Vouching.confirms(machines[0], controls: false, among: all).isEmpty)
    }
}
