import Foundation
import Testing
@testable import BridgeCore

@Suite struct EloReadsFixtureTests {
    static let fixture = URL(filePath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        .appending(path: "tauri/core/src/mac_view/swift-reads.jsonl")

    static func reads() async -> String {
        let builds = BuildApprovals()
        builds.serve(true)
        let waiting = Task { await builds.answer(for: BuildApprovalsTests.build()) }
        defer { waiting.cancel() }
        await BuildApprovalsTests.waitUntil(builds, has: 1)
        let folder = FileManager.default.temporaryDirectory.appending(path: "elo-reads-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        let keys = EloKeyStore(url: folder.appending(path: "elo-keys.json"))
        if let spki = try? EloWindowsHelloTests.shared().spki {
            try? keys.add(EloKey(name: "windows-hello", publicKey: spki, addedAt: Date(timeIntervalSince1970: 0)))
        }
        let talk = EloConversation(mac: FakeEloMac(), sessions: FakeEloSessions(), keys: keys, builds: builds)
        _ = await talk.receive(EloConversationTests.hello)
        var lines: [String] = []
        for action in ["mac.status", "mac.sessions", "mac.seats", "mac.settings", "mac.presets", "build.pending"] {
            lines += await talk.receive(EloProtocolTests.request(action, "{}")).lines
        }
        return lines.joined(separator: "\n") + "\n"
    }

    @Test func theFileTheRustReadsIsWhatTheMacWrites() async throws {
        let written = await Self.reads()
        if ProcessInfo.processInfo.environment["KIWIBRIDGE_WRITE_FIXTURES"] == "1" {
            try written.write(to: Self.fixture, atomically: true, encoding: .utf8)
        }
        let kept = try String(contentsOf: Self.fixture, encoding: .utf8)
        #expect(kept == written, "rode com KIWIBRIDGE_WRITE_FIXTURES=1 e confira o diff do swift-reads.jsonl")
    }
}
