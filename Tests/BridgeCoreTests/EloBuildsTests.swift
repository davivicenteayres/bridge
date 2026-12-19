import Foundation
import Synchronization
import TestSupport
import Testing
@testable import BridgeCore

@Suite struct BuildApprovalsTests {
    static func build(_ id: String = "req-1") -> PendingBuild {
        PendingBuild(
            id: id, repo: "side-project", commit: String(repeating: "a", count: 40), command: "test", from: "merry-dolphin",
            channel: "side-project", task: "T12", until: Date(timeIntervalSince1970: 1_797_000_120))
    }

    static func waitUntil(_ builds: BuildApprovals, has count: Int) async {
        let tries = Int(WallClock.slowRunner / .milliseconds(5))
        for _ in 0..<tries where builds.pending.count != count { try? await Task.sleep(for: .milliseconds(5)) }
    }

    @Test func theAnswerReachesTheOneWaitingAndClosesTheRequest() async {
        let builds = BuildApprovals()
        let waiting = Task { await builds.answer(for: Self.build()) }
        await Self.waitUntil(builds, has: 1)
        #expect(builds.pending == [Self.build()])
        #expect(builds.answer("req-1", .denied))
        #expect(await waiting.value == .denied)
        #expect(builds.pending.isEmpty)
        #expect(!builds.answer("req-1", .approved))
    }

    @Test func onlyTheFirstAnswerCountsAndAnUnknownRequestIsNoAnswer() async {
        let builds = BuildApprovals()
        #expect(!builds.answer("req-1", .approved))
        let waiting = Task { await builds.answer(for: Self.build()) }
        await Self.waitUntil(builds, has: 1)
        #expect(builds.answer("req-1", .approved))
        #expect(!builds.answer("req-1", .denied))
        #expect(await waiting.value == .approved)
    }

    @Test func whenTheMacDecidesTheRequestLeavesTheList() async {
        let builds = BuildApprovals()
        let waiting = Task { await builds.answer(for: Self.build()) }
        await Self.waitUntil(builds, has: 1)
        waiting.cancel()
        #expect(await waiting.value == nil)
        #expect(builds.pending.isEmpty)
        #expect(builds.build("req-1") == nil)
        #expect(!builds.answer("req-1", .approved))
    }
}

@Suite final class EloBuildsTests {
    struct Challenged: Decodable {
        struct Result: Decodable {
            var nonce: String
            var summary: [String]
            var signed: [String]
        }
        var result: Result?
    }

    let folder = FileManager.default.temporaryDirectory.appending(path: "elo-builds-\(UUID().uuidString)")
    let key: TestHelloKey
    let builds = BuildApprovals()

    init() throws {
        key = try TestHelloKey()
        builds.serve(true)
    }

    deinit { try? FileManager.default.removeItem(at: folder) }

    func talk() async throws -> EloConversation {
        let store = EloKeyStore(url: folder.appending(path: "elo-keys.json"))
        try store.add(EloKey(name: "windows-hello", publicKey: key.spki.base64EncodedString(), addedAt: Date()))
        let talk = EloConversation(mac: FakeEloMac(), keys: store, builds: builds)
        _ = await talk.receive(EloMovesTests.hello)
        return talk
    }

    func waiting() async -> Task<BuildApprovals.Answer?, Never> {
        let builds = builds
        let task = Task { await builds.answer(for: BuildApprovalsTests.build()) }
        await BuildApprovalsTests.waitUntil(builds, has: 1)
        return task
    }

    func challenge(_ talk: EloConversation, _ action: String) async throws -> (String, Challenged.Result?) {
        let asked = #"{"elo":1,"type":"request","id":"c-1","action":"elo.challenge","args":{"action":"\#(action)","args":{"request":"req-1"}}}"#
        let line = try #require(await talk.receive(asked).lines.first)
        return (line, try JSONDecoder().decode(Challenged.self, from: Data(line.utf8)).result)
    }

    func signed(_ talk: EloConversation, _ action: String) async throws -> String {
        let (line, challenged) = try await challenge(talk, action)
        let nonce = try #require(challenged?.nonce, "\(line)")
        let plain = #"{"elo":1,"type":"request","id":"r-9","action":"\#(action)","args":{"request":"req-1"}}"#
        let command = try #require(EloProtocolTests.command(plain))
        guard case .success(let checked) = await talk.checked(command), let body = EloApproval.body(command, checked: checked) else {
            throw CocoaError(.coderInvalidValue)
        }
        let signature = try key.sign(EloApproval.text(body: body, nonce: nonce))
        let request =
            #"{"elo":1,"type":"request","id":"r-9","action":"\#(action)","args":{"request":"req-1"},"approval":{"key":"windows-hello","nonce":"\#(nonce)","signature":"\#(signature)"}}"#
        return try #require(await talk.receive(request).lines.first)
    }

    @Test func theHelloListsTheBuildsOnlyWhenTheGateIsOn() async {
        let with = EloConversation(mac: FakeEloMac(), builds: builds).opening()
        #expect(with.contains(#""build.pending","build.approve","build.deny""#), "\(with)")
        builds.serve(false)
        let off = EloConversation(mac: FakeEloMac(), builds: builds).opening()
        #expect(!off.contains("build."), "\(off)")
        let without = EloConversation(mac: FakeEloMac()).opening()
        #expect(!without.contains("build."), "\(without)")
    }

    @Test func thePendingReadShowsTheRequestWithoutAPath() async throws {
        let talk = try await talk()
        let empty = await talk.receive(EloProtocolTests.request("build.pending", "{}")).lines
        #expect(empty == [#"{"elo":1,"id":"r-1","ok":true,"result":{"builds":[]},"type":"response"}"#])
        let waiting = await waiting()
        defer { waiting.cancel() }
        let line = try #require(await talk.receive(EloProtocolTests.request("build.pending", "{}")).lines.first)
        #expect(
            line
                == #"{"elo":1,"id":"r-1","ok":true,"result":{"builds":[{"channel":"side-project","command":"test","commit":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","from":"merry-dolphin","repo":"side-project","request":"req-1","task":"T12","until":"2026-12-11T14:42:00Z"}]},"type":"response"}"#
        )
        #expect(!line.contains("/Users/"))
    }

    @Test func thePendingReadCarriesWhatRunsTheBranchTheSubjectAndWhenItCame() async throws {
        let talk = try await talk()
        var full = BuildApprovalsTests.build()
        full.run = "swift test"
        full.branch = "t12-search"
        full.subject = "Search: ignore accents"
        full.asked = Date(timeIntervalSince1970: 1_797_000_000)
        let builds = builds
        let waiting = Task { await builds.answer(for: full) }
        await BuildApprovalsTests.waitUntil(builds, has: 1)
        defer { waiting.cancel() }
        let line = try #require(await talk.receive(EloProtocolTests.request("build.pending", "{}")).lines.first)
        #expect(
            line
                == #"{"elo":1,"id":"r-1","ok":true,"result":{"builds":[{"asked":"2026-12-11T14:40:00Z","branch":"t12-search","channel":"side-project","command":"test","commit":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","from":"merry-dolphin","repo":"side-project","request":"req-1","run":"swift test","subject":"Search: ignore accents","task":"T12","until":"2026-12-11T14:42:00Z"}]},"type":"response"}"#
        )
    }

    @Test func theChallengeShowsTheBuildAndSignsRepoCommitAndCommand() async throws {
        let talk = try await talk()
        let waiting = await waiting()
        defer { waiting.cancel() }
        let (line, challenged) = try await challenge(talk, "build.approve")
        let result = try #require(challenged, "\(line)")
        #expect(
            result.summary == [
                "Aprovar o build de side-project no Mac: test em aaaaaaaaaa", "Pedido por @merry-dolphin no canal side-project (T12)",
            ])
        #expect(result.signed == ["repo:side-project", "commit:\(String(repeating: "a", count: 40))", "command:test"])
        let (_, deny) = try await challenge(talk, "build.deny")
        #expect(deny?.summary.first == "Negar o build de side-project no Mac: test em aaaaaaaaaa")
    }

    @Test func aSignedYesApprovesTheBuildWaitingOnTheMac() async throws {
        let talk = try await talk()
        let waiting = await waiting()
        let line = try await signed(talk, "build.approve")
        #expect(line.contains(#""ok":true"#) && line.contains("Aprovado pelo Windows"), "\(line)")
        #expect(await waiting.value == .approved)
        #expect(builds.pending.isEmpty)
    }

    @Test func denyingAlsoNeedsTheHello() async throws {
        let talk = try await talk()
        let waiting = await waiting()
        let unsigned = await talk.receive(EloProtocolTests.request("build.deny", #"{"request":"req-1"}"#)).lines
        #expect(unsigned.count == 1 && unsigned[0].contains(#""ok":false"#), "\(unsigned)")
        #expect(builds.pending.count == 1)
        let line = try await signed(talk, "build.deny")
        #expect(line.contains(#""ok":true"#) && line.contains("Negado pelo Windows"), "\(line)")
        #expect(await waiting.value == .denied)
    }

    @Test func aRequestTheMacAlreadyAnsweredIsNotFound() async throws {
        let talk = try await talk()
        let (line, challenged) = try await challenge(talk, "build.approve")
        #expect(challenged == nil)
        #expect(line.contains(#""code":"not_found""#) && line.contains("não está mais esperando"), "\(line)")
    }
}
