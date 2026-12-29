import Foundation
import TestSupport
import Testing
@testable import BridgeCore

private let liveSession = ProcessInfo.processInfo.environment["BRIDGE_LIVE_MESSAGE_SESSION"]

@Suite(.enabled(if: liveSession != nil)) struct AgentMessageLiveTests {
    @Test func aLiveAgentGetsTwoMessagesAwakeAndOneAsleep() async throws {
        let id = try #require(liveSession)
        let sessions = BackgroundSessions(device: .mac)
        #expect(await sessions.send("Responda só: \"um\"\ne nada mais", to: id) == .delivered)
        try await Task.sleep(for: .seconds(8))
        let short = try #require(await sessions.list().sessions.first { $0.sessionID == id }?.shortID)
        #expect(await sessions.stop(short) == nil)
        try await Task.sleep(for: .seconds(3))
        async let first = sessions.send("Responda só: dois", to: id)
        async let second = sessions.send("Responda só: tres", to: id)
        let both = await [first, second]
        #expect(both.allSatisfy { $0 == .delivered || $0 == .queued })
        #expect(await sessions.list().sessions.filter { $0.cwd.hasSuffix("T12656-prova") }.count == 1)
    }
}

private let emptyFolder = ProcessInfo.processInfo.environment["BRIDGE_LIVE_EMPTY_FOLDER"]

@Suite(.enabled(if: emptyFolder != nil), .serialized) struct EmptyAgentLiveTests {
    @Test(arguments: [false, true]) func theFirstMessageReachesAnAgentThatOpenedEmpty(asleep: Bool) async throws {
        var config = BackgroundSessionsConfig()
        config.accepts = []
        let sessions = BackgroundSessions(device: .mac, config: config)
        let request = SessionStart(
            name: asleep ? "kb-vazio-dormindo" : "kb-vazio-acordado", folder: try #require(emptyFolder), prompt: nil,
            options: ["--model", "haiku"])
        let started = try await sessions.start(request).get()
        try await Task.sleep(for: .seconds(8))
        let id = try #require(await sessions.list().sessions.first { $0.shortID == started.shortID }?.sessionID)
        if asleep {
            #expect(await sessions.stop(started.shortID) == nil)
            try await Task.sleep(for: .seconds(3))
        }
        let (outcome, took) = await WallClock.time { await sessions.send("Responda só: um", to: id) }
        print("vazio, dormindo \(asleep):", started.shortID, outcome, "em", took)
        try await Task.sleep(for: .seconds(15))
        for session in await sessions.list().sessions where session.cwd == emptyFolder {
            print("ficou:", session.shortID ?? "?", session.name ?? "?", session.isAlive, String(describing: session.status))
        }
        #expect(outcome == .delivered || outcome == .queued)
        _ = await sessions.stop(started.shortID)
    }
}

private let windowsMessage = ProcessInfo.processInfo.environment["BRIDGE_LIVE_WINDOWS_MESSAGE"]

@Suite(.enabled(if: windowsMessage != nil)) struct AgentMessageWindowsLiveTests {
    @Test func aWindowsAgentGetsTheMessage() async throws {
        let parts = try String(contentsOfFile: #require(windowsMessage), encoding: .utf8).split(separator: "\n", maxSplits: 1).map(String.init)
        let sessions = BackgroundSessions(device: .windows)
        let named = await sessions.list().sessions.filter { $0.name == parts[0] && $0.kind == .background }
        for session in named { print("antes:", session.shortID ?? "?", session.isAlive, String(describing: session.status), String(describing: session.state)) }
        let id = try #require(named.count == 1 ? named[0].sessionID : nil)
        guard parts.count == 2 else { return }
        let (outcome, took) = await WallClock.time { await sessions.send(parts[1], to: id) }
        print("resultado:", outcome, "em", took)
        #expect(outcome == .delivered || outcome == .queued)
    }
}
