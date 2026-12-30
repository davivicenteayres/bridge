import Foundation
import Testing

@testable import BridgeCore

@Suite("Esquecer o Windows de casa")
struct HomeLeavingTests {
    private let home = HostMachine(String(repeating: "07", count: 32))
    private let other = HostMachine(String(repeating: "02", count: 32))

    private func leaving() throws -> HomeLeaving {
        let folder = URL.temporaryDirectory.appending(path: "home-leaving-\(UUID().uuidString)")
        let keys = EloKeyStore(url: folder.appending(path: "elo-keys.json"))
        try keys.add(EloKey(name: EloOut.WindowsHello.keyName, publicKey: "AAAA", addedAt: .now))
        return HomeLeaving(road: HomeRoad(url: folder.appending(path: "home-road.json")), keys: keys)
    }

    @Test("só o de casa, e só com certeza de que é ele")
    func onlyTheProvenOne() throws {
        let home = try #require(home), other = try #require(other), leaving = try leaving()
        #expect(try !leaving.ends(other, home: home, name: nil, by: .us) && leaving.road.isOpen)
        #expect(try !leaving.ends(home, home: nil, name: nil, by: .us) && leaving.road.isOpen)
        #expect(leaving.keys.load().count == 1)
        #expect(try leaving.ends(home, home: home, name: "Torre", by: .us) && !leaving.road.isOpen)
        #expect(leaving.keys.load().isEmpty && HomeClosed.told(leaving.road.kept) == nil)
    }

    @Test("quando é o outro que esquece, para e diz quem foi, mas a chave só sai com o sim daqui")
    func theOtherSideOnlyStopsIt() throws {
        let home = try #require(home), leaving = try leaving()
        #expect(try leaving.ends(home, home: home, name: "Torre", by: .them) && !leaving.road.isOpen)
        #expect(HomeClosed.told(leaving.road.kept) == "“Torre” esqueceu este Mac. A Bridge deixou de usar a rede de casa com ele.")
        #expect(leaving.keys.load().count == 1)
        #expect(try leaving.ends(home, home: nil, name: "Torre", by: .us))
        #expect(leaving.keys.load().isEmpty && !leaving.road.isOpen)
    }

    @Test("voltar a usar vale até se juntar de novo; juntar nunca reabre sozinho")
    func reopeningHoldsUntilTheNextJoin() throws {
        let home = try #require(home), leaving = try leaving()
        try leaving.ends(home, home: home, name: nil, by: .us)
        try leaving.joined(home)
        #expect(!leaving.road.isOpen)
        try leaving.road.reopen()
        #expect(try !leaving.ends(home, home: home, name: nil, by: .us) && leaving.road.isOpen)
        try leaving.joined(home)
        #expect(leaving.road.isOpen && leaving.road.kept == nil)
        #expect(try leaving.ends(home, home: home, name: nil, by: .us) && !leaving.road.isOpen)
    }

    @Test("a folha diz o que se perde, e só segura enquanto o Windows pode responder")
    func theSheetSaysWhatIsLost() {
        typealias Facts = HomeFarewell.Facts
        let plain = HomeFarewell.home(Facts(answers: true))
        #expect(plain.first != nil && plain.lines.isEmpty && plain.details.count == 2 && plain.waits == nil && !plain.offersWake)
        let freed = HomeFarewell.home(Facts(isFreed: true, answers: true, hasBuilds: true))
        #expect(freed.lines.count == 2 && freed.waits == nil && freed.offersWake)
        #expect(HomeFarewell.home(Facts(isBusy: true)).waits != nil)
        #expect(HomeFarewell.home(Facts(answers: true, stuck: ["docs-1"])).waits?.contains("“docs-1”") == true)
        let lost = HomeFarewell.home(Facts(answers: false, stuck: ["docs-1", "web"]))
        #expect(lost.waits == nil && lost.lines.last?.contains("“docs-1”, “web”") == true)
        #expect(HomeFarewell.maybe(false) == .nothing && HomeFarewell.maybe(true).lines.count == 1)
    }
}
