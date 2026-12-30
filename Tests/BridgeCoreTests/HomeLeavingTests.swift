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
        try leaving.ends(other, home: home, name: nil, by: .us)
        try leaving.ends(home, home: nil, name: nil, by: .us)
        #expect(leaving.road.isOpen && leaving.keys.load().count == 1)
        try leaving.ends(home, home: home, name: "Torre", by: .us)
        #expect(!leaving.road.isOpen && leaving.keys.load().isEmpty && HomeClosed.told(leaving.road.kept) == nil)
    }

    @Test("sem o sim daqui para e diz porquê, uma vez, mas a chave fica", arguments: [HomeRoad.By.them, .elsewhere])
    func withoutAYesFromHereItOnlyStops(by: HomeRoad.By) throws {
        let home = try #require(home), leaving = try leaving()
        try leaving.ends(home, home: home, name: "Torre", by: by)
        let who = by == .them ? "“Torre” esqueceu este Mac." : "“Torre” foi esquecido em outro computador seu."
        #expect(HomeClosed.told(leaving.road.kept) == "\(who) A Bridge deixou de usar a rede de casa com ele.")
        #expect(!leaving.road.isOpen && leaving.keys.load().count == 1)
        try leaving.road.stopTelling()
        try leaving.ends(home, home: nil, name: nil, by: by)
        #expect(HomeClosed.told(leaving.road.kept) == nil && leaving.keys.load().count == 1)
        try leaving.ends(home, home: nil, name: nil, by: .us)
        #expect(!leaving.road.isOpen && leaving.keys.load().isEmpty)
    }

    @Test("voltar a usar vale até juntar de novo, antes ou depois; juntar nunca reabre sozinho")
    func reopeningHoldsUntilTheNextJoin() throws {
        let home = try #require(home), leaving = try leaving(), road = leaving.road
        func forget(by: HomeRoad.By = .us) throws { try leaving.ends(home, home: nil, name: nil, by: by) }
        try leaving.ends(home, home: home, name: nil, by: .them)
        try road.joined([home])
        #expect(!road.isOpen)
        try leaving.reopen()
        #expect(road.isOpen)
        try forget()
        #expect(!road.isOpen && leaving.keys.load().isEmpty)
        try leaving.reopen()
        try forget()
        #expect(road.isOpen)
        try road.joined([home])
        try forget(by: .them)
        #expect(!road.isOpen)
        try leaving.reopen()
        try forget(by: .them)
        #expect(road.isOpen)
        try forget()
        #expect(!road.isOpen)
    }

    @Test("espera pelo que está em andamento, também depois de reabrir, e nunca abre o que estava fechado")
    func itWaitsForWhatIsGoing() throws {
        let home = try #require(home), leaving = try leaving(), road = leaving.road
        try leaving.ends(home, home: home, name: "Torre", by: .us, waits: true)
        #expect(road.isOpen && HomeRoad(url: road.url).kept?.isWaiting == true && leaving.keys.load().count == 1)
        #expect(HomeClosed.told(road.kept)?.contains("assim que acabar") == true)
        try leaving.finish()
        #expect(!road.isOpen && road.kept?.isWaiting == false && leaving.keys.load().isEmpty)
        try leaving.ends(home, home: home, name: nil, by: .us, waits: true)
        #expect(!road.isOpen)
    }

    @Test("se a chave não sai, fica fechada e não volta a valer")
    func aKeyThatStaysNeverCountsAgain() throws {
        let home = try #require(home), leaving = try leaving(), folder = leaving.road.url.deletingLastPathComponent()
        try FileManager.default.setAttributes([.posixPermissions: 0o500], ofItemAtPath: folder.path)
        defer { try? FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: folder.path) }
        let away = HomeLeaving(road: HomeRoad(url: URL.temporaryDirectory.appending(path: "road-\(UUID().uuidString).json")), keys: leaving.keys)
        #expect(throws: (any Error).self) { try away.ends(home, home: home, name: nil, by: .us) }
        #expect(!away.road.isOpen)
        #expect(throws: (any Error).self) { try away.reopen() }
        #expect(!away.road.isOpen && away.keys.load().count == 1)
        try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: folder.path)
        try away.reopen()
        #expect(away.road.isOpen && away.keys.load().isEmpty)
    }

    @Test("decide fechar ou esperar, e diz por quê")
    func itClosesOnlyWhenNothingNeedsTheHomeLink() {
        func decide(
            _ by: HomeRoad.By, hasRecovered: Bool = true, busy: MacBusy = MacBusy(), isLeavingStuck: Bool = false, stuck: Int? = 0
        ) -> HomeClosing {
            .decide(.init(by: by, hasRecovered: hasRecovered, busy: busy, isLeavingStuck: isLeavingStuck, stuck: stuck))
        }
        let works = [
            MacBusy(switching: true), MacBusy(parking: true), MacBusy(crossing: true), MacBusy(elo: .resume),
        ]
        for by in [HomeRoad.By.us, .them, .elsewhere] {
            #expect(decide(by) == .closes)
            #expect(decide(by, hasRecovered: false) == .waits(.recovery))
            for busy in works { #expect(decide(by, busy: busy) == .waits(.work)) }
            #expect(decide(by, isLeavingStuck: true) == .waits(.stuckBeingLeft))
            #expect(decide(by, busy: works[2], stuck: 1) == .waits(.work))
        }
        for by in [HomeRoad.By.them, .elsewhere] {
            #expect(decide(by, stuck: nil) == .waits(.stuckNotRead))
            #expect(decide(by, stuck: 2) == .waits(.stuck))
        }
        #expect(decide(.us, stuck: nil) == .closes && decide(.us, stuck: 2) == .closes)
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
