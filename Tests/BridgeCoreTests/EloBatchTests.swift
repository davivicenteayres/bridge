import Foundation
import Synchronization
import Testing
@testable import BridgeCore

final class BatchTarget: EloMoveTarget {
    private struct State {
        var ran: [String] = []
        var gate: CheckedContinuation<Void, Never>?
    }

    let onMac: [String: EloMoveSubject]
    let failing: Set<String>
    let holds: Bool
    private let state = Mutex(State())

    init(onMac: [String: EloMoveSubject], failing: Set<String> = [], holds: Bool = false) {
        self.onMac = onMac
        self.failing = failing
        self.holds = holds
    }

    var ran: [String] { state.withLock { $0.ran } }
    var holding: Bool { state.withLock { $0.gate != nil } }

    func parkCount() async -> Int { 0 }
    func resumeCount() async -> Int { 0 }

    func subject(_ move: EloMove) async -> Result<EloMoveSubject, Elo.Failure> {
        guard case .toWindows(let session) = move, let found = onMac[session] else { return .failure(EloMoves.notHere(move)) }
        return .success(found)
    }

    func run(_ move: EloMove, progress: @escaping @Sendable (EloProgress) -> Void) async -> Result<EloMoved, Elo.Failure> {
        guard case .toWindows(let session) = move, let subject = onMac[session] else { return .failure(EloMoves.notHere(move)) }
        state.withLock { $0.ran.append(session) }
        progress(EloProgress(step: "abrindo \(subject.name) no Windows", done: 1, of: 1))
        if holds {
            await withCheckedContinuation { continuation in state.withLock { $0.gate = continuation } }
        }
        if failing.contains(session) { return .failure(Elo.Failure(.failed, "\(subject.name) não abriu no Windows.")) }
        return .success(EloMoved(done: [subject.name]))
    }

    func release() {
        let gate = state.withLock { state in
            let gate = state.gate
            state.gate = nil
            return gate
        }
        gate?.resume()
    }
}

@Suite final class EloBatchTests {
    static let first = "5af853de-38d0-483b-94c0-0f58eb87dc79"
    static let second = "0c9e7f52-1b2a-4c3d-9e8f-7a6b5c4d3e2f"
    static let third = "9d1c2b3a-4e5f-4a6b-8c7d-0e1f2a3b4c5d"
    static let folder = "/Users/dev/work/hidden-project"
    static let mac: [String: EloMoveSubject] = [
        first: EloMoveSubject(name: "b1", project: "side-project", macFolder: folder),
        second: EloMoveSubject(name: "b2", project: "side-project", macFolder: folder),
        third: EloMoveSubject(name: "rev", project: "web-server", macFolder: folder),
    ]
    static let sharedBatch = URL(filePath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        .appending(path: "tauri/core/src/elo/signed-batch.txt")

    static func args(_ ids: [String]) -> String {
        #"{"sessions":[\#(ids.map { "\"\($0)\"" }.joined(separator: ","))]}"#
    }

    let folder = FileManager.default.temporaryDirectory.appending(path: "elo-batch-\(UUID().uuidString)")
    let key: TestHelloKey

    init() throws { key = try TestHelloKey() }

    deinit { try? FileManager.default.removeItem(at: folder) }

    func talk(_ target: BatchTarget, sleep: @escaping @Sendable (Duration) async throws -> Void = { try await Task.sleep(for: $0) }) async throws
        -> EloConversation
    {
        let store = EloKeyStore(url: folder.appending(path: "elo-keys.json"))
        try store.add(EloKey(name: "windows-hello", publicKey: key.spki.base64EncodedString(), addedAt: Date()))
        let moves = EloMoves(target: target, liveCrossing: { true }, stayHere: { StayHereList() }, sleep: sleep)
        let talk = EloConversation(mac: FakeEloMac(), moves: moves, keys: store)
        _ = await talk.receive(EloMovesTests.hello)
        return talk
    }

    func challenge(_ talk: EloConversation, _ ids: [String]) async throws -> (lines: [String], nonce: String?) {
        let asked = #"{"elo":1,"type":"request","id":"c-1","action":"elo.challenge","args":{"action":"crossing.toWindowsBatch","args":\#(Self.args(ids))}}"#
        let lines = await talk.receive(asked).lines
        let nonce = try JSONDecoder().decode(EloMovesTests.Challenged.self, from: Data(try #require(lines.first).utf8)).result?.nonce
        return (lines, nonce)
    }

    func approved(_ talk: EloConversation, signing signed: [String], sending sent: [String]) async throws -> [String] {
        let nonce = try #require(try await challenge(talk, signed).nonce)
        let text = EloApproval.text(
            body: try #require(EloApproval.body(.crossingToWindowsBatch(sessions: signed), checked: Elo.Checked(summary: []))), nonce: nonce)
        let line =
            #"{"elo":1,"type":"request","id":"r-9","action":"crossing.toWindowsBatch","args":\#(Self.args(sent)),"approval":{"key":"windows-hello","nonce":"\#(nonce)","signature":"\#(try key.sign(text))"}}"#
        let emitted = Mutex<[String]>([])
        let reply = await talk.receive(line, emit: { out in emitted.withLock { $0.append(out) } })
        return emitted.withLock { $0 } + reply.lines
    }

    @Test func aBatchIsOneToSixteenDifferentSessionsAndNothingElse() {
        let ok = EloProtocolTests.request("crossing.toWindowsBatch", Self.args([Self.first, Self.second]))
        #expect(EloProtocolTests.command(ok) == .crossingToWindowsBatch(sessions: [Self.first, Self.second]))
        let seventeen = (0..<17).map { String(format: "5af853de-38d0-483b-94c0-0f58eb87dc%02d", $0) }
        let bad = [
            Self.args([]), Self.args(seventeen), Self.args([Self.first, Self.first]), Self.args(["../etc"]),
            #"{"sessions":["\#(Self.first)"],"folder":"/Users/dev"}"#, #"{"session":"\#(Self.first)"}"#,
        ]
        for args in bad {
            #expect(EloProtocolTests.failure(EloProtocolTests.request("crossing.toWindowsBatch", args)) == .badArgs, "\(args)")
        }
    }

    @Test func theBatchSignsTheSameTextAsTheWindowsFromTheSharedVector() throws {
        let shared = try String(contentsOf: Self.sharedBatch, encoding: .utf8)
        #expect(EloSignedTextTests.text(.crossingToWindowsBatch(sessions: [Self.first, Self.second])) == shared)
        #expect(EloSignedTextTests.text(.crossingToWindowsBatch(sessions: [Self.second, Self.first])) != shared)
    }

    @Test func theChallengeListsEveryAgentAndOneThatCannotGoRefusesTheBatch() async throws {
        let talk = try await talk(BatchTarget(onMac: Self.mac))
        let listed = try await challenge(talk, [Self.first, Self.third])
        #expect(listed.nonce != nil)
        #expect(listed.lines[0].contains(#""summary":["b1 (side-project) vai do Mac pro Windows.","rev (web-server) vai do Mac pro Windows."]"#))
        let missing = "11111111-2222-4333-8444-555555555555"
        let refused = try await challenge(talk, [Self.first, missing])
        #expect(refused.nonce == nil)
        #expect(refused.lines[0].contains(#""code":"not_found""#) && refused.lines[0].contains("Agente 2 de 2: Essa sessão não está no Mac agora."))
    }

    @Test func oneHelloBringsTheWholeBatchInOrder() async throws {
        let target = BatchTarget(onMac: Self.mac)
        let out = try await approved(try await talk(target), signing: [Self.third, Self.first], sending: [Self.third, Self.first])
        #expect(target.ran == [Self.third, Self.first])
        let answer = try #require(out.last)
        #expect(
            answer.contains(
                #""agents":[{"done":["rev"],"outcome":"crossed","problems":[],"session":"\#(Self.third)"},{"done":["b1"],"outcome":"crossed","problems":[],"session":"\#(Self.first)"}]"#
            ), "\(answer)")
        #expect(out.contains { $0.contains(#""agent":2"#) && $0.contains(#""agents":2"#) && $0.contains("abrindo b1 no Windows") })
    }

    @Test func aListThatIsNotTheSignedOneRefusesTheWholeBatch() async throws {
        let signed = [Self.first, Self.second]
        for sent in [[Self.second, Self.first], [Self.first], [Self.first, Self.second, Self.third], [Self.first, Self.third]] {
            let target = BatchTarget(onMac: Self.mac)
            let out = try await approved(try await talk(target), signing: signed, sending: sent)
            #expect(out.count == 1 && out[0].contains(#""code":"not_allowed""#), "\(sent)")
            #expect(target.ran.isEmpty, "\(sent)")
        }
    }

    @Test func aBatchThatStopsSaysWhoCrossedWhoFailedAndWhoWasNotTried() async throws {
        let target = BatchTarget(onMac: Self.mac, failing: [Self.second])
        let out = try await approved(try await talk(target), signing: [Self.first, Self.second, Self.third], sending: [Self.first, Self.second, Self.third])
        #expect(target.ran == [Self.first, Self.second])
        let answer = try #require(out.last)
        #expect(answer.contains(#"{"done":["b1"],"outcome":"crossed","problems":[],"session":"\#(Self.first)"}"#), "\(answer)")
        #expect(answer.contains(#"{"code":"failed","message":"b2 não abriu no Windows.","outcome":"failed","session":"\#(Self.second)"}"#), "\(answer)")
        #expect(answer.contains(#"{"outcome":"notTried","session":"\#(Self.third)"}"#), "\(answer)")
    }

    static func pass(_ clock: ManualSleep, times: Int) async -> Bool {
        for _ in 0..<times {
            clock.pass()
            guard await eventually({ clock.pending == 1 }) else { return false }
        }
        return true
    }

    @Test func oneSignOfLifeCoversTheWholeBatchEvenBetweenTwoCrossings() async throws {
        let clock = ManualSleep()
        let lines = SentLines()
        let target = BatchTarget(onMac: Self.mac, holds: true)
        let moves = EloMoves(target: target, liveCrossing: { true }, stayHere: { StayHereList() }, sleep: clock.sleep)
        let run = Task { await moves.run(batch: [Self.first, Self.second], progress: lines.add) }
        #expect(await eventually { target.holding && clock.pending == 1 && lines.all.count == 2 })
        #expect(await Self.pass(clock, times: 4))
        let afterFirst = lines.all.count
        #expect(afterFirst >= 2 + 3)
        #expect(lines.all.last == EloProgress(step: "abrindo b1 no Windows", done: 1, of: 1, agent: 1, agents: 2))
        target.release()
        #expect(await eventually { target.holding && target.ran.count == 2 && lines.all.count == afterFirst + 2 })
        #expect(await Self.pass(clock, times: 4))
        #expect(lines.all.count >= afterFirst + 2 + 3)
        #expect(lines.all.last == EloProgress(step: "abrindo b2 no Windows", done: 1, of: 1, agent: 2, agents: 2))
        target.release()
        #expect(await run.value == [.crossed(EloMoved(done: ["b1"])), .crossed(EloMoved(done: ["b2"]))])
        #expect(clock.asked == Array(repeating: .seconds(30), count: clock.asked.count))
    }

    @Test func nothingTheBatchSaysCarriesAFolderOfTheMac() async throws {
        let target = BatchTarget(onMac: Self.mac, failing: [Self.second])
        let talk = try await talk(target)
        let ids = [Self.first, Self.second, Self.third]
        let said = try await challenge(talk, ids).lines + (try await approved(talk, signing: ids, sending: ids))
        #expect(!said.isEmpty)
        for line in said {
            #expect(!line.contains("/Users") && !line.contains("hidden-project"), "\(line)")
        }
    }
}
