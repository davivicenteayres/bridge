import Foundation
import Synchronization
import Testing

@testable import BridgeCore

@Suite struct EloPairCodeTests {
    @Test func theCodeIsTheFirstFourBytesOfTheHashModAMillion() throws {
        let spki = try EloRSATests.data(EloRSATests.opensslSPKI)
        #expect(EloPairCode.code(spki: spki, pairNonce: Data(0..<32)) == "289956")
    }

    @Test func theCodeKeepsItsLeadingZeros() throws {
        let spki = try EloRSATests.data(EloRSATests.opensslSPKI)
        #expect(EloPairCode.code(spki: spki, pairNonce: Data(repeating: 3, count: 32)) == "023652")
    }

    @Test func aPairNonceIsThirtyTwoFreshBytes() {
        let one = EloPairCode.newPairNonce()
        let other = EloPairCode.newPairNonce()
        #expect(one.count == 32)
        #expect(one != other)
    }
}

final class PairChanges: Sendable {
    let seen = Mutex<[EloPairRequest?]>([])
    func record(_ request: EloPairRequest?) { seen.withLock { $0.append(request) } }
}

@Suite struct EloPairingsTests {
    let folder = FileManager.default.temporaryDirectory.appending(path: "elo-pairing-\(UUID().uuidString)")
    let clock = TestClock()
    let changes = PairChanges()

    var store: EloKeyStore { EloKeyStore(url: folder.appending(path: "elo-keys.json")) }

    func pairings() -> EloPairings {
        let clock = clock
        let changes = changes
        return EloPairings(keys: store, now: { clock.now() }, onChange: { changes.record($0) })
    }

    @Test func acceptingWritesTheKeyAndClosesTheCard() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let pairings = pairings()
        let spki = try EloRSATests.data(EloRSATests.opensslSPKI)
        let nonce = await pairings.ask(key: "windows-hello", spki: spki, pairNonce: Data(0..<32))
        #expect(nonce == EloApproval.base64URL(Data(0..<32)))
        let asked = try #require(await pairings.current)
        #expect(asked.code == "289956")
        #expect(asked.key == "windows-hello")
        #expect(await pairings.accept(asked.id) == .added)
        #expect(store.key(named: "windows-hello")?.publicKey == spki.base64EncodedString())
        #expect(await pairings.current == nil)
        #expect(changes.seen.withLock { $0 } == [asked, nil])
        let mode = try FileManager.default.attributesOfItem(atPath: store.url.path)[.posixPermissions] as? Int
        #expect(mode == 0o600)
    }

    @Test func decliningWritesNothing() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let pairings = pairings()
        _ = await pairings.ask(key: "windows-hello", spki: try EloRSATests.data(EloRSATests.opensslSPKI))
        let asked = try #require(await pairings.current)
        await pairings.decline(asked.id)
        #expect(await pairings.accept(asked.id) == .gone)
        #expect(store.load().isEmpty)
    }

    @Test func aCardOlderThanFiveMinutesAddsNothing() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let pairings = pairings()
        _ = await pairings.ask(key: "windows-hello", spki: try EloRSATests.data(EloRSATests.opensslSPKI))
        let asked = try #require(await pairings.current)
        clock.advance(EloPairings.lifetime + 1)
        #expect(await pairings.current == nil)
        #expect(await pairings.accept(asked.id) == .gone)
        #expect(store.load().isEmpty)
    }

    @Test func expiringOnlyClosesAnOldCard() async throws {
        let pairings = pairings()
        _ = await pairings.ask(key: "windows-hello", spki: try EloRSATests.data(EloRSATests.opensslSPKI))
        let asked = try #require(await pairings.current)
        await pairings.expire(asked.id)
        #expect(await pairings.current == asked)
        clock.advance(EloPairings.lifetime + 1)
        await pairings.expire(asked.id)
        #expect(changes.seen.withLock { $0 } == [asked, nil])
    }

    @Test func aNewAskReplacesTheOldCard() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let pairings = pairings()
        let spki = try EloRSATests.data(EloRSATests.opensslSPKI)
        _ = await pairings.ask(key: "first", spki: spki)
        let first = try #require(await pairings.current)
        _ = await pairings.ask(key: "second", spki: spki)
        #expect(await pairings.accept(first.id) == .gone)
        let second = try #require(await pairings.current)
        #expect(second.key == "second")
        #expect(await pairings.accept(second.id) == .added)
        #expect(store.load().map(\.name) == ["second"])
    }
}

@Suite struct EloPairConversationTests {
    let folder = FileManager.default.temporaryDirectory.appending(path: "elo-pair-talk-\(UUID().uuidString)")

    struct Paired: Decodable {
        struct Result: Decodable { var pairNonce: String }
        var result: Result?
    }

    func talk(_ pairings: EloPairings?) async -> EloConversation {
        let talk = EloConversation(mac: FakeEloMac(), keys: EloKeyStore(url: folder.appending(path: "elo-keys.json")), pairings: pairings)
        _ = await talk.receive(EloConversationTests.hello)
        return talk
    }

    static func pair(_ spki: String) -> String {
        #"{"elo":1,"type":"request","id":"p-1","action":"elo.pair","args":{"key":"windows-hello","publicKey":"\#(spki)"}}"#
    }

    @Test func theHelloListsPairOnlyWhenTheMacCanPair() async {
        #expect(await talk(nil).opening().contains("elo.pair") == false)
        #expect(await talk(EloPairings()).opening().contains(#""mac.history","elo.pair"]"#))
    }

    @Test func aGoodKeyGetsAPairNonceAndTheCardShowsTheSameCode() async throws {
        let pairings = EloPairings(keys: EloKeyStore(url: folder.appending(path: "elo-keys.json")))
        let talk = await talk(pairings)
        let line = try #require(await talk.receive(Self.pair(EloRSATests.opensslSPKI)).lines.first)
        let nonce = try #require(try JSONDecoder().decode(Paired.self, from: Data(line.utf8)).result).pairNonce
        #expect(nonce.wholeMatch(of: /[A-Za-z0-9_-]{43}/) != nil)
        let padded = nonce.replacingOccurrences(of: "-", with: "+").replacingOccurrences(of: "_", with: "/") + "="
        let nonceBytes = try #require(Data(base64Encoded: padded))
        let asked = try #require(await pairings.current)
        #expect(asked.code == EloPairCode.code(spki: try EloRSATests.data(EloRSATests.opensslSPKI), pairNonce: nonceBytes))
        #expect(EloKeyStore(url: folder.appending(path: "elo-keys.json")).load().isEmpty)
    }

    @Test(arguments: [EloRSATests.ecSPKI, EloRSATests.rsa1024SPKI, "AAAA"])
    func aKeyThatIsNotUsableRSAIsBadArgsAndShowsNoCard(_ spki: String) async throws {
        let pairings = EloPairings()
        let talk = await talk(pairings)
        let line = await talk.receive(Self.pair(spki)).lines.first
        #expect(try EloConversationTests.answer(line).error?.code == "bad_args")
        #expect(await pairings.current == nil)
    }

    @Test func withoutPairingTheMacDoesNotServeIt() async throws {
        let line = await talk(nil).receive(Self.pair(EloRSATests.opensslSPKI)).lines.first
        #expect(try EloConversationTests.answer(line).error?.code == "unknown_action")
    }
}
