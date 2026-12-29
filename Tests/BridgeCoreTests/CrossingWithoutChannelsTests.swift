import Foundation
import Testing

@testable import BridgeCore

@Suite struct CrossingWithoutChannelsTests {
    static func noSeat() -> CrossingAgent {
        var agent = crossingAgent
        agent.seat = nil
        agent.tab = "revisão de textos"
        agent.handle = agent.tab
        agent.preset = Preset.builtIns.first
        return agent
    }

    @Test func anAgentCrossesAndGoesBackWithNoKiwiInstalledAnywhere() async throws {
        let world = try await NativeWorld(hasKiwi: false)
        let (engine, dir) = try world.engine()
        defer {
            try? FileManager.default.removeItem(atPath: world.root)
            try? FileManager.default.removeItem(at: dir)
        }
        let events = Events()
        let came = await engine.cross(world.agent) { events.add($0) }
        #expect(came.failureValue == nil, "\(String(describing: came.failureValue))")
        #expect(FileManager.default.contents(atPath: world.macConversation) == NativeWorld.conversationBytes)
        #expect(!world.onWindows(nativeConversation) && !world.onWindows(".claude/jobs/7f3c2a10"))
        #expect(try await world.git("git status --porcelain") == "M a.txt\n?? b.txt")
        let steps = events.all.compactMap { if case .step(let step) = $0 { step } else { nil } }
        #expect(steps == CrossingStep.steps(of: world.agent))
        #expect(!steps.contains(.holdSeat) && !steps.contains(.moveKey) && !steps.contains(.moveCursor))

        let back = await engine.sendBack(world.agent.sessionID)
        #expect(back.failureValue == nil, "\(String(describing: back.failureValue))")
        #expect(FileManager.default.contents(atPath: world.windows.path(nativeConversation)) == NativeWorld.conversationBytes)
        #expect(!FileManager.default.fileExists(atPath: world.macConversation))
        #expect(world.windows.log.filter { $0.hasPrefix("kiwi") }.isEmpty)
        #expect(!world.mac.log.contains("mac kiwi"))
    }

    @Test func aCrossingWithoutASeatThatFailsPutsTheWindowsBack() async throws {
        let world = try await NativeWorld(hasKiwi: false)
        world.mac.state.withLock { $0.failsResume = true }
        let (engine, dir) = try world.engine()
        defer {
            try? FileManager.default.removeItem(atPath: world.root)
            try? FileManager.default.removeItem(at: dir)
        }
        let result = await engine.cross(world.agent)
        guard case .failed(.startOnMac, _) = result.failureValue else { Issue.record("\(result)"); return }
        #expect(world.onWindows(nativeConversation) && !FileManager.default.fileExists(atPath: world.macConversation))
        #expect(world.windows.state.withLock { $0.session.pid } == 5151)
        #expect(world.windows.log.filter { $0.hasPrefix("kiwi") }.isEmpty)
        #expect(CrossingStore(folder: dir.appending(path: "crossings")).all().isEmpty)
    }

    @Test func withoutASeatTheWindowsCopyOnlyLeavesWithTheAgentAliveOnTheMac() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps()
        ops.state.withLock { $0.aliveOnMac = false }
        let result = await engine(ops, store).cross(Self.noSeat())
        guard case .failure(.failed(.waitForSeat, _)) = result else { Issue.record("\(result)"); return }
        #expect(!ops.calls.contains("release") && ops.calls.contains("restart"))
        #expect(!ops.calls.contains("versions") && !ops.calls.contains("hold") && !ops.calls.contains("seat?"))
        #expect(!ops.calls.contains { $0.hasPrefix("giveBack") })
    }

    @Test func aWayBackWithoutASeatThatFailsKeepsTheAgentOnTheMac() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps(failing: ["startWin"])
        ops.state.withLock { $0.aliveOnMac = true }
        let agent = Self.noSeat()
        let engine = CrossingEngine(ops: ops, store: store, seatPoll: .milliseconds(5), clock: .stepped, stayHere: { StayHereList() })
        _ = try await engine.cross(agent).get()
        guard case .failure = await engine.sendBack(agent.sessionID) else { Issue.record("should fail"); return }
        #expect(ops.calls.contains("startStayed") && !ops.calls.contains("hold"))
        #expect(store.load(agent.sessionID)?.phase == .arrived)
    }

    @Test func anAgentThatNeverGotAMessageIsRefusedWithTheReason() async throws {
        let world = try await NativeWorld(hasKiwi: false)
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        try FileManager.default.removeItem(atPath: world.windows.path(nativeConversation))
        world.windows.state.withLock { $0.session.state = .fresh }
        await #expect(throws: CrossingError.refused(NativeCrossingOps.nothingSaid, twin: false)) { try await world.ops.preflight(world.agent) }
    }

    @Test func theMessagesOnlyTalkAboutTheChannelToWhoIsInOne() {
        let agent = Self.noSeat()
        for text in [agent.arrivalPrompt, agent.returnPrompt, agent.stayedPrompt, NativeCrossingOps.stayedMessage(agent)] {
            for word in ["kiwi", "canal", "assento"] { #expect(!text.contains(word), "\(text)") }
        }
        for step in CrossingStep.steps(of: agent) { #expect(!step.title(for: agent).contains("canal")) }
        for step in ReturnStep.steps(of: agent) { #expect(!step.title.contains("canal") && !step.title.contains("assento")) }
    }

    @Test func theDiaryKeepsTheSeatFlatAsBeforeAndReadsOneWithout() throws {
        let old = try CrossingStore.decoder.decode(
            CrossingRecord.self,
            from: Data(
                #"""
                {"agent":{"handle":"b1","channelCode":"mc2-x","roomId":"r1","windowsAlias":"w","macAlias":"m","sessionID":"7f3c2a10-0000-4000-8000-0000000000b1",
                "pid":2,"project":"side-project","macFolder":"/x","tab":"b1","neverLeaves":false},
                "phase":"arrived","done":[],"files":[],"moved":[],"warnings":[],"startedAt":"2026-12-28T10:00:00Z"}
                """#.utf8))
        #expect(old.agent.seat == CrossingSeat(channelCode: "mc2-x", roomId: "r1", windowsAlias: "w", macAlias: "m"))
        for agent in [old.agent, Self.noSeat()] {
            let data = try CrossingStore.encoder.encode(agent)
            #expect(try CrossingStore.decoder.decode(CrossingAgent.self, from: data) == agent)
            #expect(String(decoding: data, as: UTF8.self).contains("channelCode") == (agent.seat != nil))
        }
    }

    @Test func aWindowsWithoutKiwiHasNoSeatsAndOneThatFailsStillHoldsEveryoneBack() {
        #expect(WindowsSeatsRead.from(.failure(.claudeMissing)) == .read(ChannelSeats(seats: [])))
        #expect(WindowsSeatsRead.from(.failure(.failed("x"))).refusal != nil)
    }
}
