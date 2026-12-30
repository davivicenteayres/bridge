import Foundation
import Testing

@testable import BridgeCore

@Suite struct CrossingWithoutFilesTests {
    struct Loose {
        let world: NativeWorld
        let agent: CrossingAgent
        let engine: CrossingEngine
        let dir: URL

        init(trusted: Bool = true, hasKiwi: Bool = false) async throws {
            world = try await NativeWorld(hasKiwi: hasKiwi)
            let store = DefaultFolderStore(url: URL(fileURLWithPath: "\(world.root)/default-folder.json"), home: URL(fileURLWithPath: world.root))
            var agent = world.agent
            agent.macFolder = store.factory
            agent.project = "Meus agentes"
            agent.filesStay = true
            self.agent = agent
            let claude = URL(fileURLWithPath: "\(world.root)/claude.json")
            try Data(#"{"projects":{"\#(store.factory)":{"hasTrustDialogAccepted":\#(trusted)}}}"#.utf8).write(to: claude)
            var ops = world.ops
            ops.standard = store
            ops.trust = ClaudeTrust(url: claude)
            let (crossings, dir) = try tempCrossingStore()
            self.dir = dir
            engine = CrossingEngine(
                ops: ops, store: crossings, seatTimeout: .seconds(2), seatPoll: .milliseconds(1), clock: .stepped, stayHere: { StayHereList() })
        }

        var macConversation: String { "\(world.mac.home)/.claude/projects/\(MacCrossingSide.claudeProjectFolder(agent.macFolder))/\(agent.sessionID).jsonl" }

        func clean() {
            try? FileManager.default.removeItem(atPath: world.root)
            try? FileManager.default.removeItem(at: dir)
        }
    }

    static let gitWork = ["git commit", "git reset", "git update-ref", "bundle", "fetch"]

    @Test(arguments: [false, true]) func theConversationGoesAndComesBackWithNoGitAndTheFilesStayPut(hasKiwi: Bool) async throws {
        let loose = try await Loose(hasKiwi: hasKiwi)
        defer { loose.clean() }
        let there = try await loose.world.windowsGit("git status --porcelain")

        let events = Events()
        let came = await loose.engine.cross(loose.agent) { events.add($0) }
        #expect(came.failureValue == nil, "\(String(describing: came.failureValue))")
        #expect(FileManager.default.contents(atPath: loose.macConversation) == NativeWorld.conversationBytes)
        #expect(!loose.world.onWindows(nativeConversation))
        #expect(try FileManager.default.contentsOfDirectory(atPath: loose.agent.macFolder).isEmpty)
        let steps = events.all.compactMap { if case .step(let step) = $0 { step } else { nil } }
        #expect(steps == CrossingStep.steps(of: loose.agent) && !steps.contains(.commitWork) && !steps.contains(.bringCode))
        #expect(loose.world.mac.state.withLock { $0.resumedWith }.last == loose.agent.arrivalPrompt)

        try Data("novo".utf8).write(to: URL(fileURLWithPath: "\(loose.agent.macFolder)/nota.txt"))
        let back = await loose.engine.sendBack(loose.agent.sessionID)
        #expect(back.failureValue == nil, "\(String(describing: back.failureValue))")
        #expect((try? back.get()) != nil && FileManager.default.contents(atPath: loose.world.windows.path(nativeConversation)) == NativeWorld.conversationBytes)
        #expect(!FileManager.default.fileExists(atPath: loose.macConversation))
        #expect(FileManager.default.fileExists(atPath: "\(loose.agent.macFolder)/nota.txt"))
        #expect(!loose.world.windows.log.contains { Self.gitWork.contains($0) }, "\(loose.world.windows.log)")
        #expect(try await loose.world.windowsGit("git status --porcelain") == there)
        #expect(loose.world.windows.state.withLock { $0.resumedWith }.last == loose.agent.returnPrompt)
    }

    @Test func aFailedCrossingPutsTheConversationBackAndTouchesNoFile() async throws {
        let loose = try await Loose()
        defer { loose.clean() }
        loose.world.mac.state.withLock { $0.failsResume = true }
        guard case .failed(.startOnMac, _) = await loose.engine.cross(loose.agent).failureValue else { Issue.record("should fail"); return }
        #expect(loose.world.onWindows(nativeConversation) && !FileManager.default.fileExists(atPath: loose.macConversation))
        #expect(!loose.world.windows.log.contains { Self.gitWork.contains($0) })
        #expect(loose.world.windows.state.withLock { $0.session.pid } == 5151)
    }

    @Test func theTimeItPromisesIsAboutWhatARealCrossingTook() {
        #expect(CrossingPlan.timeLine(1) == "Costuma levar menos de 1 minuto.")
        #expect(CrossingPlan.timeLine(2) == "Um de cada vez, cerca de 1 minuto cada um.")
    }

    @Test func aMacFolderWithoutTrustOrThatChangedIsRefusedBeforeAnythingStops() async throws {
        let loose = try await Loose(trusted: false)
        defer { loose.clean() }
        #expect(await loose.engine.cross(loose.agent).failureValue == .refused(NativeCrossingOps.standardUntrusted, twin: false))
        var elsewhere = loose.agent
        elsewhere.macFolder = "\(loose.world.root)/mac-repo"
        #expect(await loose.engine.cross(elsewhere).failureValue == .refused(NativeCrossingOps.standardMoved, twin: false))
        #expect(!loose.world.windows.log.contains { $0.hasPrefix("stop") })
    }

    @Test func aProjectWithGitStillNeedsARepoOnTheMac() async throws {
        let loose = try await Loose()
        defer { loose.clean() }
        var project = loose.agent
        project.filesStay = false
        project.project = "side-project"
        try FileManager.default.createDirectory(atPath: project.macFolder, withIntermediateDirectories: true)
        guard case .refused(let why, _) = await loose.engine.cross(project).failureValue else { Issue.record("should refuse"); return }
        #expect(why.contains("não é um repo git"))
    }

    @Test func theAgentAndThePersonHearThatTheFilesStay() {
        var agent = crossingAgent
        agent.filesStay = true
        for text in [agent.arrivalPrompt, agent.returnPrompt] {
            #expect(text.contains("Só a conversa") && !text.contains("O código chegou"))
        }
        #expect(agent.arrivalPrompt.contains("kiwi join"))
        #expect(!crossingAgent.arrivalPrompt.contains("Só a conversa") && !crossingAgent.returnPrompt.contains("Só a conversa"))

        func ponte(_ name: String, _ filesStay: Bool) -> PonteAgent {
            PonteAgent(
                agent: Agent(pid: 1, block: "win-bg:\(name)", claudeSessionID: name, cwd: nativeFolder, args: "", sessionName: name), filesStay: filesStay)
        }
        let plan = CrossingPlan.make(agents: [ponte("a", true), ponte("b", false), ponte("c", true)])
        #expect(plan.filesLine == "Os arquivos do a e do c ficam no Windows. Só a conversa vem.")
        #expect(CrossingPlan.make(agents: [ponte("b", false)]).filesLine == nil)
        #expect(BringConsent(agents: plan.coming).warnings == [plan.filesLine])
        let asking = BringConsent(agents: plan.coming, trustsFolder: true)
        #expect(asking.warnings.last == BringConsent.trustLine && asking.reason.contains("confiar na pasta padrão do Mac"))
    }

    @Test func whatThePersonApprovedIsWhatHappens() {
        func ponte(_ name: String, _ filesStay: Bool) -> PonteAgent {
            PonteAgent(
                agent: Agent(pid: 1, block: "win-bg:\(name)", claudeSessionID: name, cwd: nativeFolder, args: "", sessionName: name), filesStay: filesStay)
        }
        let loose = ponte("a", true), project = ponte("b", false)
        #expect(BringConsent.asking([loose, project], trustable: { true }).trustsFolder)
        #expect(!BringConsent.asking([loose], trustable: { false }).trustsFolder)
        #expect(!BringConsent.asking([project], trustable: { true }).trustsFolder)

        let asked = BringConsent.asking([loose, project], trustable: { true })
        #expect(asked.refusal(of: loose, trusted: false) == BringConsent.notTrusted)
        #expect(asked.refusal(of: loose, trusted: true) == nil)
        #expect(asked.refusal(of: project, trusted: false) == nil, "quem tem git não depende dessa pasta")

        var moved = crossingAgent
        moved.macFolder = "/Users/dev/outra"
        var conversationOnly = crossingAgent
        conversationOnly.filesStay = true
        #expect(BringConsent.changed(approved: crossingAgent, now: crossingAgent) == nil)
        for now in [moved, conversationOnly] { #expect(BringConsent.changed(approved: crossingAgent, now: now) == BringConsent.folderChanged) }
        #expect(BringConsent.changed(approved: conversationOnly, now: crossingAgent) == BringConsent.folderChanged)
        #expect(BringConsent.changed(approved: nil, now: crossingAgent) == BringConsent.folderChanged)

        #expect(!CrossingError.refused("x", twin: false).holdsTheOthers)
        #expect(CrossingError.failed(.stopAgent, "x").holdsTheOthers && CrossingError.cancelled.holdsTheOthers)
    }

    @Test func theWindowsHearsAboutTheTrustWithTheWayOutThatWorks() throws {
        let error = CrossingError.refused(NativeCrossingOps.standardUntrusted, twin: false)
        let empty = try #require(EloMoves.untrusted(error, trustable: true)), full = try #require(EloMoves.untrusted(error, trustable: false))
        #expect(empty.message.contains("pela Bridge do Mac") && !full.message.contains("pela Bridge do Mac"))
        #expect(!NativeCrossingOps.standardUntrusted.contains("pela Bridge do Mac"))
        #expect(EloMoves.untrusted(.refused("O b1 trabalha em /Users/dev/x", twin: false), trustable: true) == nil)
    }

    @Test func theDiaryRemembersThatTheFilesStayedAndOldOnesDoNot() throws {
        var agent = crossingAgent
        agent.filesStay = true
        for one in [agent, crossingAgent] {
            let data = try CrossingStore.encoder.encode(one)
            #expect(try CrossingStore.decoder.decode(CrossingAgent.self, from: data) == one)
            #expect(String(decoding: data, as: UTF8.self).contains("filesStay") == one.filesStay)
        }
    }
}
