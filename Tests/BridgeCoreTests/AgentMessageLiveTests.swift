import Foundation
import Testing
@testable import BridgeCore

private let liveSession = ProcessInfo.processInfo.environment["BRIDGE_LIVE_MESSAGE_SESSION"]

@Suite(.enabled(if: liveSession != nil)) struct AgentMessageLiveTests {
    @Test func aLiveAgentGetsTwoMessagesAwakeAndOneAsleep() async throws {
        let id = try #require(liveSession)
        let sessions = BackgroundSessions(device: .mac)
        #expect(await sessions.send("-p Responda só: \"um\"\ne nada mais", to: id) == .delivered)
        try await Task.sleep(for: .seconds(8))
        let short = try #require(await sessions.list().sessions.first { $0.sessionID == id }?.shortID)
        #expect(await sessions.stop(short) == nil)
        try await Task.sleep(for: .seconds(3))
        async let first = sessions.send("-p Responda só: dois", to: id)
        async let second = sessions.send("Responda só: tres", to: id)
        let both = await [first, second]
        #expect(both.allSatisfy { $0 == .delivered || $0 == .queued })
        #expect(await sessions.list().sessions.filter { $0.cwd.hasSuffix("T12656-prova") }.count == 1)
    }
}
