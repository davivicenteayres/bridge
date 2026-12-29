import Foundation
import Testing

@testable import BridgeCore

@Suite struct NativeReturnTests {
    func arrived() async throws -> (NativeWorld, CrossingEngine, URL, Int) {
        let world = try await NativeWorld()
        let (engine, dir) = try world.engine()
        _ = try await engine.cross(world.agent).get()
        _ = try await world.git("echo four >> a.txt && echo mac > m.txt")
        world.windows.state.withLock { $0.watched = world.macConversation }
        return (world, engine, dir, world.windows.log.count)
    }

    @Test func theAgentGoesBackAndTheMacCopyLeavesOnlyAfterTheWindowsResumes() async throws {
        let (world, engine, dir, before) = try await arrived()
        defer {
            try? FileManager.default.removeItem(atPath: world.root)
            try? FileManager.default.removeItem(at: dir)
        }

        let back = await engine.sendBack(world.agent.sessionID)
        #expect(back.failureValue == nil, "\(String(describing: back.failureValue))")

        let log = Array(world.windows.log.dropFirst(before))
        let order = indexes(
            log, ["fetch", "upload \(nativeConversation)", "upload \(nativeKey)", "kiwi seat bind +token", "resume windows com opções sem jobs mac=1"])
        #expect(!order.contains(-1) && order == order.sorted(), "\(log)")
        #expect(world.mac.log == ["mac seat release", "mac resume \(world.agent.macFolder)", "mac seat hold", "mac stop"])

        #expect(FileManager.default.contents(atPath: world.windows.path(nativeConversation)) == NativeWorld.conversationBytes)
        #expect(world.onWindows(nativeKey) && world.onWindows(nativeCursor) && world.onWindows(".claude/jobs/7f3c2a10"))
        #expect(!FileManager.default.fileExists(atPath: world.macConversation))
        #expect(!FileManager.default.fileExists(atPath: "\(world.mac.home)/\(nativeKey)"))
        #expect(!FileManager.default.fileExists(atPath: "\(world.mac.home)/.claude/jobs/7f3c2a10"))
        #expect(!world.onWindows(".kiwibridge/\(world.agent.sessionID)-volta.bundle"))

        let resumed = world.windows.state.withLock { $0.resumedWith }
        let model = try #require(resumed.firstIndex(of: "--model"))
        #expect(resumed[model + 1] == world.agent.preset?.model.family, "na volta, a versão é a do Claude Code do Windows")
        #expect(resumed.contains("--model") && resumed.last == world.agent.returnPrompt)
        #expect(Array(resumed.prefix(2)) == ["--name", world.agent.tab], "a volta mantém o nome do agente")
        #expect(world.agent.returnPrompt.contains(nativeFolder))

        #expect(try await world.windowsGit("git symbolic-ref --short HEAD") == "t12-fix")
        #expect(try await world.windowsGit("cat a.txt") == "one\ntwo\nthree\nfour")
        #expect(try await world.windowsGit("git status --porcelain") == "M a.txt\n?? b.txt\n?? m.txt")
        #expect(try await world.windowsGit("git for-each-ref refs/kiwibridge").isEmpty)
        #expect(try await world.git("git status --porcelain").isEmpty)
        #expect(try await world.git("git for-each-ref --format='%(refname)' refs/kiwibridge") == "refs/kiwibridge/travessia/\(world.agent.sessionID)")
    }

    @Test func whenTheWindowsCannotResumeTheAgentStaysOnTheMacAsItWas() async throws {
        let (world, engine, dir, before) = try await arrived()
        defer {
            try? FileManager.default.removeItem(atPath: world.root)
            try? FileManager.default.removeItem(at: dir)
        }
        world.windows.state.withLock { $0.failsResume = true }
        let windowsHead = try await world.windowsGit("git rev-parse HEAD")

        let back = await engine.sendBack(world.agent.sessionID)
        guard case .failedBack(.startOnWindows, _) = back.failureValue else {
            Issue.record("devia falhar no startOnWindows: \(String(describing: back.failureValue))")
            return
        }
        let log = Array(world.windows.log.dropFirst(before))
        let undo = indexes(log, ["resume windows", "kiwi seat hold", "download \(nativeKey)", "remove \(nativeConversation)"])
        #expect(!undo.contains(-1) && undo == undo.sorted(), "\(log)")

        #expect(!world.onWindows(nativeConversation) && !world.onWindows(nativeKey) && !world.onWindows(".claude/jobs/7f3c2a10"))
        #expect(FileManager.default.contents(atPath: world.macConversation) == NativeWorld.conversationBytes)
        #expect(FileManager.default.fileExists(atPath: "\(world.mac.home)/\(nativeKey)"))
        #expect(try await world.windowsGit("git rev-parse HEAD") == windowsHead)
        #expect(try await world.windowsGit("git status --porcelain").isEmpty)
        #expect(try await world.windowsGit("git for-each-ref refs/kiwibridge/chegada").isEmpty)
        #expect(try await world.git("git status --porcelain") == "M a.txt\n?? b.txt\n?? m.txt")

        let mac = world.mac.state.withLock { $0 }
        #expect(mac.resumes == 2 && mac.alive)
        #expect(Array(mac.log.suffix(4)) == ["mac seat hold", "mac stop", "mac resume \(world.agent.macFolder)", "mac seat bind +token"])
        #expect(mac.resumedWith == ["--resume", world.agent.sessionID, "--bg", world.agent.stayedPrompt])
    }

    @Test func aDirtyWindowsRepoOrAKeyAlreadyThereStopsNothingOnTheMac() async throws {
        let (world, engine, dir, _) = try await arrived()
        defer {
            try? FileManager.default.removeItem(atPath: world.root)
            try? FileManager.default.removeItem(at: dir)
        }
        _ = try await world.windowsGit("echo solto > solto.txt")
        let dirty = await engine.sendBack(world.agent.sessionID)
        guard case .refused(let why, _) = dirty.failureValue else {
            Issue.record("devia recusar: \(String(describing: dirty.failureValue))")
            return
        }
        #expect(why.contains("mudanças sem commit"))
        _ = try await world.windowsGit("rm solto.txt")

        #expect(FileManager.default.createFile(atPath: world.windows.path(nativeKey), contents: Data("outra".utf8)))
        let twice = await engine.sendBack(world.agent.sessionID)
        #expect(twice.failureValue == .refused("O Windows já tem a chave do b1: nunca duas cópias.", twin: false))

        #expect(world.mac.log == ["mac seat release", "mac resume \(world.agent.macFolder)"])
        #expect(world.mac.state.withLock { $0.alive })
        #expect(FileManager.default.fileExists(atPath: world.macConversation))
    }

    @Test func aMacSessionThatDoesNotStopGetsItsSeatBackAndNothingMoves() async throws {
        let (world, engine, dir, before) = try await arrived()
        defer {
            try? FileManager.default.removeItem(atPath: world.root)
            try? FileManager.default.removeItem(at: dir)
        }
        world.mac.state.withLock { $0.ignoresStop = true }

        let back = await engine.sendBack(world.agent.sessionID)
        guard case .failedBack(.stopOnMac, _) = back.failureValue else {
            Issue.record("devia falhar no stopOnMac: \(String(describing: back.failureValue))")
            return
        }
        #expect(Array(world.mac.log.dropFirst(2)) == ["mac seat hold", "mac stop", "mac seat bind +token"])
        #expect(Array(world.windows.log.dropFirst(before)) == ["kiwi --version"])
        #expect(FileManager.default.fileExists(atPath: world.macConversation))
        #expect(FileManager.default.fileExists(atPath: "\(world.mac.home)/\(nativeKey)"))
    }

    @Test func aCleanMacSendsJustTheBranchWithoutAWipCommit() async throws {
        let (world, engine, dir, _) = try await arrived()
        defer {
            try? FileManager.default.removeItem(atPath: world.root)
            try? FileManager.default.removeItem(at: dir)
        }
        _ = try await world.git("git add -A && git commit -qm more")
        let macHead = try await world.git("git rev-parse HEAD")
        let code = try await world.ops.commitOnMac(world.agent)
        #expect(code.wip == nil)
        #expect(code.base == macHead)

        let back = await engine.sendBack(world.agent.sessionID)
        #expect(back.failureValue == nil, "\(String(describing: back.failureValue))")
        #expect(try await world.windowsGit("git symbolic-ref --short HEAD") == "t12-fix")
        #expect(try await world.windowsGit("git rev-parse HEAD") == macHead)
        #expect(try await world.windowsGit("git log -1 --format=%s") == "more")
        #expect(try await world.windowsGit("git status --porcelain").isEmpty)
        #expect(try await world.git("git rev-parse HEAD") == macHead)
    }

    @Test func aWindowsFolderFromAnotherRepoIsRefusedBeforeAnythingStops() async throws {
        let (world, engine, dir, _) = try await arrived()
        defer {
            try? FileManager.default.removeItem(atPath: world.root)
            try? FileManager.default.removeItem(at: dir)
        }
        _ = try await world.windowsGit("rm -rf .git && git init -q -b main && git add -A && git commit -qm 'outro repo'")
        let back = await engine.sendBack(world.agent.sessionID)
        guard case .refused(let why, _) = back.failureValue else {
            Issue.record("devia recusar: \(String(describing: back.failureValue))")
            return
        }
        #expect(why.hasPrefix("A pasta do Windows é de outro repo"))
        #expect(world.mac.log == ["mac seat release", "mac resume \(world.agent.macFolder)"])
    }

    @Test func aWindowsBranchAheadOfTheMacIsRefused() async throws {
        let (world, engine, dir, _) = try await arrived()
        defer {
            try? FileManager.default.removeItem(atPath: world.root)
            try? FileManager.default.removeItem(at: dir)
        }
        _ = try await world.windowsGit("echo w > w.txt && git add w.txt && git commit -qm 'só no windows'")
        let back = await engine.sendBack(world.agent.sessionID)
        #expect(back.failureValue == .refused(MacCrossingSide.windowsAhead("t12-fix"), twin: false))
        #expect(world.mac.log == ["mac seat release", "mac resume \(world.agent.macFolder)"])
    }
}
