import Foundation
import Testing

@testable import BridgeCore

@Suite struct CrossingWithoutChannelsTests {
    static func named() -> CrossingAgent {
        var agent = crossingAgent
        agent.tab = "revisão de textos"
        agent.handle = agent.tab
        agent.preset = Preset.builtIns.first
        return agent
    }

    @Test func anAgentCrossesAndGoesBackWithNoKiwiInstalledAnywhere() async throws {
        let world = try await NativeWorld(named: "revisão de textos")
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

        let back = await engine.sendBack(world.agent.sessionID)
        #expect(back.failureValue == nil, "\(String(describing: back.failureValue))")
        #expect(FileManager.default.contents(atPath: world.windows.path(nativeConversation)) == NativeWorld.conversationBytes)
        #expect(!FileManager.default.fileExists(atPath: world.macConversation))
        #expect(!(world.windows.log + world.mac.log).contains { $0.contains("kiwi ") || $0.hasSuffix("kiwi") })
        #expect(world.mac.state.withLock { $0.resumedWith }.contains("revisão de textos"), "o nome livre vai junto")
        #expect(world.windows.state.withLock { $0.resumedWith }.contains("revisão de textos"), "e volta junto")
    }

    @Test func aCrossingThatFailsPutsTheWindowsBack() async throws {
        let world = try await NativeWorld(named: "revisão de textos")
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
        #expect(!(world.windows.log + world.mac.log).contains { $0.contains("kiwi ") || $0.hasSuffix("kiwi") })
        #expect(CrossingStore(folder: dir.appending(path: "crossings")).all().isEmpty)
    }

    @Test func anAgentThatNeverGotAMessageIsRefusedWithTheReason() async throws {
        let world = try await NativeWorld(named: "revisão de textos")
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        try FileManager.default.removeItem(atPath: world.windows.path(nativeConversation))
        world.windows.state.withLock { $0.session.state = .fresh }
        await #expect(throws: CrossingError.refused(NativeCrossingOps.nothingSaid, twin: false)) { try await world.ops.preflight(world.agent) }
    }

    @Test func theMessagesNeverTalkAboutAChannel() {
        let agent = Self.named()
        for text in [agent.arrivalPrompt, agent.returnPrompt, agent.stayedPrompt, NativeCrossingOps.stayedMessage(agent)] {
            for word in ["kiwi", "canal", "assento"] { #expect(!text.contains(word), "\(text)") }
        }
        for step in CrossingStep.steps(of: agent) { #expect(!step.title.contains("canal") && !step.title.contains("assento")) }
        for step in ReturnStep.steps(of: agent) { #expect(!step.title.contains("canal") && !step.title.contains("assento")) }
    }

    @Test func anEmptyAgentStaysAndDoesNotHoldTheOthers() throws {
        func ponte(_ name: String, _ shown: BackgroundSession.Shown) -> PonteAgent {
            var agent = Agent(
                pid: 1, block: "win-bg:\(name)", claudeSessionID: name, cwd: nativeFolder, args: "", sessionName: name)
            agent.shown = shown
            return PonteAgent(agent: agent)
        }
        let plan = CrossingPlan.make(agents: [ponte("a", .working), ponte("vazio", .ready), ponte("c", .working)])
        #expect(plan.coming.map(\.name) == ["a", "c"])
        #expect(plan.buttonTitle == "Trazer 2 pra cá")
        #expect(plan.stayLines() == ["O vazio fica no Windows: \(PonteAgent.nothingToBring)"])
    }

    @Test func aKeptNameMayHaveSpacesButNeverLooksLikeAnOption() {
        let long = String(repeating: "é", count: 200)
        for good in ["revisão de textos", "b-1", #"diz "oi" já"#, long] { #expect(BackgroundSessions.keptNameProblem(good) == nil) }
        for bad in ["", "  ", "--print", "a\nb", String(repeating: "é", count: 201)] { #expect(BackgroundSessions.keptNameProblem(bad) != nil) }
        #expect(BackgroundSessions.nameProblem("revisão de textos") != nil)
    }
}
