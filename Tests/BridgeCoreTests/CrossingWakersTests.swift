import Foundation
import Synchronization
import Testing

@testable import BridgeCore

final class Meddler: Sendable {
    enum Kind: Sendable { case wakes, closesBefore, closesAfter }
    private struct State {
        var count = 0
        var hasHit = false
        var journal: Data?
        var twoAwake: [String] = []
    }
    private let state = Mutex(State())
    let world: NativeWorld
    let journal: URL
    let kind: Kind
    let at: Int

    init(_ world: NativeWorld, _ journal: URL, _ kind: Kind, at: Int) {
        self.world = world
        self.journal = journal
        self.kind = kind
        self.at = at
    }

    var hasHit: Bool { state.withLock { $0.hasHit } }
    var twoAwake: [String] { state.withLock { $0.twoAwake } }

    func starts() {
        world.windows.state.withLock { $0.pulse = { [self] in step($0) } }
        world.mac.state.withLock { $0.pulse = { [self] in step($0) } }
    }

    func ends() {
        world.windows.state.withLock {
            $0.pulse = nil
            $0.isDead = false
        }
        world.mac.state.withLock {
            $0.pulse = nil
            $0.isDead = false
        }
        guard kind != .wakes, hasHit else { return }
        try? FileManager.default.removeItem(at: journal)
        if let data = state.withLock({ $0.journal }) { try? data.write(to: journal) }
    }

    private func step(_ name: String) -> Bool {
        let isNow = state.withLock { s in
            s.count += 1
            guard s.count == at else { return false }
            s.hasHit = true
            return true
        }
        if isNow, kind == .wakes { wake() }
        if world.windows.isAwake, world.mac.state.withLock({ $0.alive }) { state.withLock { $0.twoAwake.append(name) } }
        guard isNow, kind != .wakes else { return true }
        let saved = FileManager.default.contents(atPath: journal.path)
        state.withLock { $0.journal = saved }
        world.windows.state.withLock { $0.isDead = true }
        world.mac.state.withLock { $0.isDead = true }
        return kind == .closesAfter
    }

    private func wake() {
        if FileManager.default.fileExists(atPath: world.windows.jobFolder) {
            world.windows.state.withLock { s in
                guard !s.session.isAlive else { return }
                s.session.pid = 6161
                s.running = [6161]
            }
        }
        world.mac.state.withLock { if $0.listed { $0.alive = true } }
    }
}

@Suite struct CrossingWakersTests {
    enum Options: CaseIterable, Sendable { case known, unknown, worktree, refuses }
    static let steps = 1...34

    struct Scene {
        let world: NativeWorld
        let dir: URL
        let store: CrossingStore
        let engine: CrossingEngine
        var journal: URL { store.url(world.agent.sessionID) }

        init(_ options: Options) async throws {
            world = try await NativeWorld()
            (store, dir) = try tempCrossingStore()
            engine = CrossingEngine(
                ops: world.ops, store: store, awakeTimeout: .seconds(2), awakePoll: .milliseconds(1), clock: .stepped, stayHere: { StayHereList() })
            let state = URL(filePath: world.windows.jobFolder).appending(path: "state.json")
            switch options {
            case .known: break
            case .unknown: try Data("{}".utf8).write(to: state)
            case .worktree: try FakeNativeWindows.state(NativeWorld.options, worktree: "/x").write(to: state)
            case .refuses: world.windows.state.withLock { $0.refusesToLeave = true }
            }
            if options == .worktree { world.mac.state.withLock { $0.worktree = "/x" } }
            if options == .unknown { world.mac.state.withLock { $0.saves = ["--print"] } }
        }

        func clean() {
            try? FileManager.default.removeItem(atPath: world.root)
            try? FileManager.default.removeItem(at: dir)
        }

        func isWhole(_ case: String) {
            let onMac = world.mac.state.withLock { $0.alive }
            #expect(onMac != world.windows.isAwake, "\(`case`): Mac \(onMac), Windows \(world.windows.isAwake)")
            let talk = onMac ? world.macConversation : world.windows.path(nativeConversation)
            #expect(FileManager.default.contents(atPath: talk) == NativeWorld.conversationBytes, "\(`case`)")
            #expect(store.load(world.agent.sessionID)?.phase == (onMac ? .arrived : nil), "\(`case`)")
        }
    }

    @Test(arguments: Options.allCases, [false, true])
    func whoeverWakesItAtAnyStepOnlyOneStaysAwake(options: Options, goesBack: Bool) async throws {
        var hits = 0
        for at in Self.steps {
            let scene = try await Scene(options)
            defer { scene.clean() }
            if goesBack { _ = try await scene.engine.cross(scene.world.agent).get() }
            let meddler = Meddler(scene.world, scene.journal, .wakes, at: at)
            meddler.starts()
            let result = goesBack ? await scene.engine.sendBack(scene.world.agent.sessionID) : await scene.engine.cross(scene.world.agent)
            meddler.ends()
            guard meddler.hasHit else { break }
            hits += 1
            let name = "\(options) \(goesBack ? "volta" : "ida") \(at)"
            scene.isWhole(name)
            if options == .known, result.failureValue == nil { #expect(meddler.twoAwake.isEmpty, "\(name): \(meddler.twoAwake)") }
        }
        #expect(hits > 8)
    }

    @Test(arguments: [Meddler.Kind.closesBefore, .closesAfter], [false, true])
    func whereverTheBridgeClosesItComesBackToOneAgent(kind: Meddler.Kind, goesBack: Bool) async throws {
        for options in [Options.known, .worktree] {
            var hits = 0
            for at in Self.steps {
                let scene = try await Scene(options)
                defer { scene.clean() }
                if goesBack { _ = try await scene.engine.cross(scene.world.agent).get() }
                let meddler = Meddler(scene.world, scene.journal, kind, at: at)
                meddler.starts()
                if goesBack { _ = await scene.engine.sendBack(scene.world.agent.sessionID) } else { _ = await scene.engine.cross(scene.world.agent) }
                meddler.ends()
                guard meddler.hasHit else { break }
                hits += 1
                _ = await scene.engine.recover()
                scene.isWhole("\(options) \(goesBack ? "volta" : "ida") \(at)")
            }
            #expect(hits > 8)
        }
    }

    @Test(arguments: Options.allCases) func whoStaysOnTheListIsNamedAndNobodyAsksToRemoveAWorktree(options: Options) async throws {
        let scene = try await Scene(options)
        defer { scene.clean() }
        let there = try await scene.engine.cross(scene.world.agent).get()
        let log = scene.world.windows.log
        #expect(log.contains("rm 7f3c2a10") == [.known, .refuses].contains(options))
        #expect(scene.world.onWindows(".claude/jobs/7f3c2a10") == (options == .worktree))
        #expect(there.warnings == (options == .worktree ? [NativeCrossingOps.keptInList(on: .windows)] : []))

        let back = Mutex<[String]>([])
        _ = try await scene.engine.sendBack(scene.world.agent.sessionID) { event in
            if case .back(_, let warnings) = event { back.withLock { $0 = warnings } }
        }.get()
        #expect(back.withLock { $0 } == (options == .worktree ? [NativeCrossingOps.keptInList(on: .mac)] : []))
        if options == .worktree { #expect(!(scene.world.windows.log + scene.world.mac.log).contains { $0.contains("rm") }) }
        scene.isWhole("\(options)")
    }

    @Test func whoWakesWhileListedStopsTheMoveAtTheNextStep() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps()
        let mover = backEngine(ops, store)
        for calm in 0...3 {
            ops.state.withLock {
                $0.calls = []
                $0.options = nil
                $0.aliveOnWindows = Array(repeating: false, count: calm) + [true]
            }
            guard case .failure(.failed(let step, _)) = await mover.cross(returningAgent) else { Issue.record("devia parar"); return }
            #expect(step == [.commitWork, .bringCode, .moveConversation, .startOnMac][calm] && !ops.calls.contains("start"))
        }
        ops.state.withLock { $0.options = ["--model", "haiku"] }
        _ = try await arrived(ops, mover)
        for calm in 0...3 {
            ops.state.withLock {
                $0.calls = []
                $0.options = nil
                $0.dying = Array(repeating: false, count: calm) + [true]
            }
            guard case .failure(.failedBack(let step, _)) = await mover.sendBack(returningAgent.sessionID) else { Issue.record("devia parar"); return }
            #expect(step == [.commitWork, .sendCode, .moveConversation, .startOnWindows][calm] && !ops.calls.contains("startWin"))
        }
    }

    @Test func theUndoResumesWithTheSameOptionsOnBothSides() async throws {
        let scene = try await Scene(.known)
        defer { scene.clean() }
        scene.world.mac.state.withLock { $0.failsResume = true }
        #expect(await scene.engine.cross(scene.world.agent).failureValue != nil)
        #expect(scene.world.windows.state.withLock { $0.resumedWith }.dropFirst(2).dropLast() == NativeWorld.options[...])
        scene.isWhole("ida desfeita")
    }
}
