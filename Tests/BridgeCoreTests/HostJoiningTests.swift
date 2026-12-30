import CryptoKit
import Foundation
import LocalAuthentication
import Synchronization
import Testing

@testable import BridgeCore

private final class JoinKeys: HostKeys {
    let orders: Data
    let made: Data
    let answersBox: Bool
    let fails: Bool
    let owner: String
    let said = Mutex<[String]>([])
    let boxes = Mutex<[HostBox]>([])

    init(orders: Data, made: Data, answersBox: Bool = true, fails: Bool = false, owner: String = String(repeating: "01", count: 32)) {
        self.owner = owner
        self.orders = orders
        self.made = made
        self.answersBox = answersBox
        self.fails = fails
    }

    private func note(_ what: String) { said.withLock { $0.append(what) } }

    func orderPoint(of machine: HostMachine) throws -> Data? { machine.text == owner ? orders : nil }
    func makeOrderKey(of machine: HostMachine) throws -> Data { orders }
    func deleteOrderKey(of machine: HostMachine) throws {}
    func signOrder(_ text: String, by machine: HostMachine) throws -> Data? { nil }
    func confirmPoint(of bridge: BridgeName) throws -> Data? { nil }
    func deleteConfirmKey(of bridge: BridgeName) throws { note("delete") }
    func keepConfirmKey(of bridge: BridgeName) throws { note("keep") }

    func makeConfirmKey(for bridge: BridgeName) throws -> Data {
        note("make")
        return made
    }

    func confirm(_ box: HostBox) async -> HostConfirmed {
        note(box.text)
        boxes.withLock { $0.append(box) }
        if fails { return .failed }
        guard !answersBox else { return .signed(Data([5])) }
        try? await Task.sleep(for: .seconds(60))
        return Task.isCancelled ? .refused : .signed(Data([6]))
    }
}

@Suite("Juntar: a caixa só abre depois do número, e a chave só fica depois da caixa") struct HostJoiningTests {
    private struct Shared: Decodable {
        struct Case: Decodable {
            let line: HostLine
            let text: String
        }
        struct Vouch: Decodable {
            let line: HostLine
            let typed: String
            let text: String
        }
        let joins: [Case]
        let vouches: [Vouch]
    }

    private static let repo = URL(filePath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
    private static let file = repo.appending(path: "Tests/shared/host-link.json")
    private static let bridge = String(repeating: "ab", count: 16)
    private let cases: [Shared.Case]
    private let vouches: [Shared.Vouch]
    private let lines: [String]
    private let vouchLines: [String]
    private let joining: HostJoining
    private let made: Data

    init() throws {
        let data = try Data(contentsOf: Self.file)
        let shared = try JSONDecoder().decode(Shared.self, from: data)
        (cases, vouches) = (shared.joins, shared.vouches)
        guard case .asks(let ask) = cases.first?.line, case .acceptJoin(_, let joining) = ask.what,
            case .enclave(let made) = joining.ours.confirms
        else { throw CocoaError(.coderInvalidValue) }
        self.joining = joining
        self.made = made
        let whole = try #require(try JSONSerialization.jsonObject(with: data) as? NSDictionary)
        let read = { (part: String) in
            try #require(whole[part] as? [NSDictionary]).map { one in
                let line = try #require(one["line"] as? NSDictionary)
                return String(decoding: try JSONSerialization.data(withJSONObject: line), as: UTF8.self)
            }
        }
        (lines, vouchLines) = (try read("joins"), try read("vouches"))
    }

    private func talk(_ keys: JoinKeys, asks request: HostRequest = .join) async throws -> (HostTalk, FakeEloPipe) {
        let pipe = FakeEloPipe()
        let talk = HostTalk(pipe: pipe, keys: keys)
        Task { await talk.run() }
        pipe.say(#"{"ready":{"version":1}}"#)
        for await event in talk.events where event == .ready { break }
        try await talk.ask(request, as: 7)
        await pipe.waitFor(1)
        return (talk, pipe)
    }

    private func keys(answersBox: Bool = true) throws -> JoinKeys {
        JoinKeys(orders: try #require(joining.ours.orders?.bytes), made: made, answersBox: answersBox)
    }

    private func asks(_ word: String, _ number: Int, errand: Int = 7, bridge: String = bridge) -> String {
        #"{"asks":{"number":\#(number),"errand":\#(errand),"what":{"\#(word)":{"bridge":"\#(bridge)"}}}}"#
    }

    @Test func bothSidesSignTheSameWords() {
        #expect(cases.count == 2)
        for one in cases {
            guard case .asks(let ask) = one.line, case .acceptJoin(let bridge, let joining) = ask.what else {
                Issue.record("not a joining")
                continue
            }
            #expect(joining.text == one.text && bridge.text == Self.bridge && ConfirmChipKey.isConfirmation(joining.text))
        }
    }

    @Test func aWholeJoinOpensTheBoxOnceAndKeepsTheKeyAtTheEnd() async throws {
        let keys = try keys()
        let (talk, pipe) = try await talk(keys)
        #expect(await talk.typed("042917", for: 7) == false)
        pipe.say(asks("makeConfirmKey", 1))
        await pipe.waitFor(2)
        #expect(pipe.lines[1].contains(made.base64EncodedString().prefix(20)))
        pipe.say(asks("makeConfirmKey", 2))
        pipe.say(lines[0])
        pipe.say(asks("keepConfirmKey", 3))
        await pipe.waitFor(5)
        #expect(pipe.lines[2...4].allSatisfy { $0.contains(#""failed""#) })
        for wrong in ["", "42917", "04291７", "042 917", "0429171"] { #expect(await talk.typed(wrong, for: 7) == false) }
        #expect(await talk.typed("042917", for: 8) == false)
        #expect(await talk.typed("042917", for: 7))
        #expect(await talk.typed("042917", for: 7) == false)
        await pipe.waitFor(6)
        #expect(pipe.lines[5].contains(#""typed""#) && pipe.lines[5].contains(#""042917""#))
        pipe.say(lines[0])
        await pipe.waitFor(7)
        #expect(pipe.lines[6].contains(#""bytes":"BQ==""#))
        pipe.say(lines[0])
        pipe.say(asks("keepConfirmKey", 4, bridge: String(repeating: "cd", count: 16)))
        await pipe.waitFor(9)
        #expect(pipe.lines[7...8].allSatisfy { $0.contains(#""failed""#) })
        pipe.say(asks("keepConfirmKey", 5))
        await pipe.waitFor(10)
        #expect(pipe.lines[9].contains(#""done""#))
        #expect(keys.said.withLock { $0 } == ["make", cases[0].text, "keep"])
        let phrases = try #require(HostPhrases.load(Self.repo.appending(path: "Resources/host-phrases.json")))
        let shown = HostShown(agent: "", there: "outro computador")
        let box = try #require(keys.boxes.withLock { $0.first })
        #expect(phrases.reason(box, shown) == "juntar este computador ao que mostra o número 042 917")
        let bare = HostBox(errand: 7, request: .join, shows: .request, bridge: box.bridge, text: box.text)
        #expect(phrases.reason(bare, shown) == nil)
        await talk.stop()
    }

    @Test func onlyAJoinMayMakeAKeyAndOnlyOurOwnKeysAreSigned() async throws {
        let there = try #require(HostMachine(String(repeating: "02", count: 32)))
        let stopKeys = try keys()
        let (stopTalk, stopPipe) = try await talk(stopKeys, asks: .stop(on: there, agent: "a"))
        #expect(await stopTalk.typed("042917", for: 7) == false)
        stopPipe.say(asks("makeConfirmKey", 1))
        stopPipe.say(asks("makeConfirmKey", 2, errand: 9))
        stopPipe.say(lines[0])
        await stopPipe.waitFor(4)
        #expect(stopPipe.lines[1...3].allSatisfy { $0.contains(#""failed""#) } && stopKeys.said.withLock { $0.isEmpty })
        await stopTalk.stop()
        let ours = try keys()
        let another = String(repeating: "03", count: 32)
        for keys in [
            JoinKeys(orders: Data([1]), made: ours.made), JoinKeys(orders: ours.orders, made: Data([1])),
            JoinKeys(orders: ours.orders, made: ours.made, owner: another),
        ] {
            let (talk, pipe) = try await talk(keys)
            pipe.say(asks("makeConfirmKey", 1))
            await pipe.waitFor(2)
            #expect(await talk.typed("042917", for: 7))
            pipe.say(lines[0])
            await pipe.waitFor(4)
            #expect(pipe.lines[3].contains(#""failed""#) && keys.said.withLock { $0 } == ["make"])
            await talk.stop()
        }
    }

    @Test func theYesIsSignedOnceWithTheWordsMadeHereFromTheTypedNumber() async throws {
        let owner = String(repeating: "03", count: 32)
        let phrases = try #require(HostPhrases.load(Self.repo.appending(path: "Resources/host-phrases.json")))
        #expect(vouches.count == 2)
        for (one, line) in zip(vouches, vouchLines) {
            #expect(one.typed.hasPrefix("0") && one.typed.count == 6 && ConfirmChipKey.isConfirmation(one.text))
            let keys = JoinKeys(orders: Data([4]), made: made, owner: owner)
            let (talk, pipe) = try await talk(keys, asks: .vouch(request: 3, typed: one.typed))
            pipe.say(line)
            await pipe.waitFor(2)
            #expect(pipe.lines[1].contains(#""bytes":"BQ==""#))
            pipe.say(line)
            await pipe.waitFor(3)
            #expect(pipe.lines[2].contains(#""failed""#) && keys.said.withLock { $0 } == [one.text])
            let box = try #require(keys.boxes.withLock { $0.first })
            let number = "\(one.typed.prefix(3)) \(one.typed.suffix(3))"
            #expect(phrases.reason(box, HostShown(agent: "", there: "Servidor")) == "autorizar em “Servidor” o computador que mostra o número \(number)")
            await talk.stop()
        }
    }

    @Test func noYesIsSignedForAnotherNumberAnotherRequestOrAnotherComputer() async throws {
        let owner = String(repeating: "03", count: 32)
        let (typed, line) = (vouches[0].typed, vouchLines[0])
        let theirs = String(repeating: "01", count: 32)
        let wrong: [(HostRequest, String, String)] = [
            (.vouch(request: 3, typed: "999999"), owner, line),
            (.vouch(request: 3, typed: nil), owner, line),
            (.join, owner, line),
            (.vouch(request: 3, typed: typed), theirs, line),
            (.vouch(request: 3, typed: typed), theirs, line.replacing(owner, with: theirs)),
            (.vouch(request: 3, typed: typed), owner, line.replacing(#""errand":7"#, with: #""errand":8"#)),
            (.vouch(request: 3, typed: typed), owner, line.replacing(#""role":"receives""#, with: #""role":"controls""#)),
        ]
        for (request, owner, line) in wrong {
            let keys = JoinKeys(orders: Data([4]), made: made, owner: owner)
            let (talk, pipe) = try await talk(keys, asks: request)
            pipe.say(line)
            await pipe.waitFor(2)
            #expect(pipe.lines[1].contains(#""failed""#) && keys.said.withLock { $0.isEmpty })
            await talk.stop()
        }
    }

    @Test func aBoxThatDidNotOpenIsOurFailureAndNotARefusal() async throws {
        let owner = String(repeating: "03", count: 32)
        let keys = JoinKeys(orders: Data([4]), made: made, fails: true, owner: owner)
        let (talk, pipe) = try await talk(keys, asks: .vouch(request: 3, typed: vouches[0].typed))
        pipe.say(vouchLines[0])
        await pipe.waitFor(2)
        #expect(pipe.lines[1].contains(#""failed""#))
        await talk.stop()
        for code in [LAError.Code.userCancel, .systemCancel, .appCancel, .authenticationFailed] {
            #expect(HostConfirmed(notThere: LAError(code)) == .refused)
        }
        for code in [LAError.Code.passcodeNotSet, .notInteractive, .invalidContext] {
            #expect(HostConfirmed(notThere: LAError(code)) == .failed)
        }
        #expect(HostConfirmed(notThere: nil) == .failed)
    }

    @Test func givingUpWithTheBoxOpenSignsAndKeepsNothing() async throws {
        for isCancelled in [true, false] {
            let keys = try keys(answersBox: false)
            let (talk, pipe) = try await talk(keys)
            pipe.say(asks("makeConfirmKey", 1))
            await pipe.waitFor(2)
            #expect(await talk.typed("042917", for: 7))
            pipe.say(lines[0])
            for _ in 0..<500 where keys.said.withLock({ $0.count }) < 2 { try await Task.sleep(for: .milliseconds(5)) }
            if isCancelled {
                await talk.cancel(7)
                await pipe.waitFor(5)
                pipe.say(asks("keepConfirmKey", 2))
                await pipe.waitFor(6)
                #expect(pipe.lines[5].contains(#""failed""#))
            } else {
                await talk.stop()
            }
            #expect(!pipe.lines.dropFirst(2).contains { $0.contains(#""bytes""#) })
            #expect(keys.said.withLock { $0 } == ["make", cases[0].text])
            await talk.stop()
        }
    }

    @Test(
        .enabled(
            if: ProcessInfo.processInfo.environment["GITHUB_ACTIONS"] == "true" && SecureEnclave.isAvailable,
            "só no GitHub: nunca usa o chip do Mac de alguém"))
    func aKeyThatIsNotKeptNeverTouchesTheOneThatWorks() throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: "joining-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        let keys = HostChipKeys(orderKeys: folder.appending(path: "order"), confirmKeys: folder) { _ in nil }
        let bridge = try #require(BridgeName(Self.bridge))
        let first = try keys.makeConfirmKey(for: bridge)
        #expect(try keys.confirmPoint(of: bridge) == nil)
        try keys.keepConfirmKey(of: bridge)
        #expect(try keys.confirmPoint(of: bridge) == first)
        #expect(throws: OrderChipError.noKey) { try keys.keepConfirmKey(of: bridge) }
        #expect(try keys.makeConfirmKey(for: bridge) != first)
        #expect(throws: OrderChipError.exists) { try keys.keepConfirmKey(of: bridge) }
        #expect(try keys.confirmPoint(of: bridge) == first)
        try keys.deleteConfirmKey(of: bridge)
        #expect(try keys.confirmPoint(of: bridge) == nil)
    }
}
