import Foundation
import Testing
@testable import BridgeCore

@Suite struct UnnotedCommitTests {
    static let asItWas = "M a.txt\n?? b.txt"

    static func clean(_ paths: String...) { for path in paths { try? FileManager.default.removeItem(atPath: path) } }

    @Test func aLinkCutRightAfterTheCommitLeavesTheWindowsAsItWas() async throws {
        let world = try await NativeWorld()
        let (engine, dir) = try world.engine()
        defer { Self.clean(world.root, dir.path) }
        let head = try await world.windowsGit("git rev-parse HEAD")
        world.windows.state.withLock { $0.cut.isArmed = true }

        let result = await engine.cross(world.agent)
        guard case .failed(.commitWork, _) = result.failureValue else {
            Issue.record("devia falhar no commitWork: \(String(describing: result.failureValue))")
            return
        }
        #expect(world.windows.log.contains("git commit"))
        #expect(try await world.windowsGit("git rev-parse HEAD") == head)
        #expect(try await world.windowsGit("git status --porcelain") == Self.asItWas)
        #expect(await engine.stuck().isEmpty)
    }

    @Test func aBridgeClosedRightAfterTheCommitUndoesItWhenItOpens() async throws {
        let world = try await NativeWorld()
        let (store, dir) = try tempCrossingStore()
        defer { Self.clean(world.root, dir.path) }
        let head = try await world.windowsGit("git rev-parse HEAD")
        _ = try await world.ops.commitWork(world.agent)
        var record = CrossingRecord(agent: world.agent, startedAt: Date(timeIntervalSince1970: 1_797_000_000))
        record.done = [.preflight, .holdSeat, .stopAgent]
        try store.save(record)

        let engine = CrossingEngine(ops: world.ops, store: store, clock: .stepped, stayHere: { StayHereList() })
        #expect(await engine.recover()[world.agent.sessionID] == [])
        #expect(try await world.windowsGit("git rev-parse HEAD") == head)
        #expect(try await world.windowsGit("git status --porcelain") == Self.asItWas)
    }

    @Test func aCutRightAfterTheCommitOnTheWayBackLeavesTheMacAsItWas() async throws {
        let world = try await NativeWorld()
        let (engine, dir) = try world.engine()
        defer { Self.clean(world.root, dir.path) }
        #expect(await engine.cross(world.agent).failureValue == nil)
        let (head, work) = (try await world.git("git rev-parse HEAD"), try await world.git("git status --porcelain"))
        world.mac.state.withLock { $0.cut.isArmed = true }

        let back = await engine.sendBack(world.agent.sessionID)
        guard case .failedBack(.commitWork, _) = back.failureValue else {
            Issue.record("devia falhar no commitWork: \(String(describing: back.failureValue))")
            return
        }
        #expect(!work.isEmpty)
        #expect(try await world.git("git rev-parse HEAD") == head)
        #expect(try await world.git("git status --porcelain") == work)
    }

    @Test(arguments: [
        ("git update-ref refs/remotes/origin/t12-fix HEAD", "enviado pro remoto"),
        ("git commit -q --allow-empty -m depois", "trabalho por cima"),
        ("git checkout -q -b outro main", "em outro branch"),
    ])
    func aCommitSentOrBuiltOnIsLeftAloneAndSaid(_ after: String, _ why: String) async throws {
        let world = try await NativeWorld()
        defer { Self.clean(world.root) }
        let commit = try #require(try await world.ops.commitWork(world.agent).wip)
        _ = try await world.windowsGit(after)
        let before = try await world.windowsGit("git for-each-ref && git rev-parse HEAD")

        let said = try #require(try await world.ops.undoUnnotedCommit(world.agent))
        #expect(said.contains(why) && said.contains(commit.prefix(10)) && said.contains("Windows"))
        #expect(try await world.windowsGit("git for-each-ref && git rev-parse HEAD") == before)
    }

    @Test(arguments: ["kiwibridge: travessia 00000000-0000-4000-8000-000000000000", "conserto", "nota sobre MARCA", "nota\n\nMARCA"])
    func aCommitThatIsNotFromThisCrossingIsNeverTouched(_ message: String) async throws {
        let world = try await NativeWorld()
        defer { Self.clean(world.root) }
        let text = message.replacingOccurrences(of: "MARCA", with: UnnotedCommit.mark(world.agent))
        _ = try await world.windowsGit("git add -A && git commit -q -m '\(text)'")
        let head = try await world.windowsGit("git rev-parse HEAD")

        #expect(try await world.ops.undoUnnotedCommit(world.agent) == nil)
        #expect(try await world.windowsGit("git rev-parse HEAD") == head)
    }
}
