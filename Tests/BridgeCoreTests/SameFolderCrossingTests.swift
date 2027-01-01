import Foundation
import Testing

@testable import BridgeCore

private extension NativeWorld {
    func neighbour() async throws -> NativeWorld {
        let other = try await NativeWorld(sessionID: "7f3c2a10-0000-4000-8000-0000000000b2", macFolder: agent.macFolder)
        try FileManager.default.removeItem(atPath: other.windows.repo)
        try FileManager.default.createSymbolicLink(atPath: other.windows.repo, withDestinationPath: windows.repo)
        other.windows.state.withLock { $0.neighbour = windows }
        other.mac.state.withLock { $0.neighbour = mac }
        return other
    }
}

@Suite struct SameFolderCrossingTests {
    struct Two {
        let first: NativeWorld
        let second: NativeWorld
        let engines: [CrossingEngine]
        let dirs: [URL]

        init() async throws {
            first = try await NativeWorld()
            second = try await first.neighbour()
            let made = try [first.engine(), second.engine()]
            (engines, dirs) = (made.map(\.0), made.map(\.1))
        }

        func clean() {
            for it in [first, second] { try? FileManager.default.removeItem(atPath: it.root) }
            for dir in dirs { try? FileManager.default.removeItem(at: dir) }
        }

        func seen(_ folder: String) async throws -> String { try await NativeWorld.sh(folder, "cat a.txt; cat b.txt 2>/dev/null; git status --porcelain") }
        var mac: String { first.agent.macFolder }
        var windows: String { first.windows.repo }
    }

    static let work = "one\ntwo\nthree\nnew\n M a.txt\n?? b.txt"
    static let bare = "one\ntwo"

    @Test func theSecondOfTheSameFolderGoesAndComesBackTooAndTheWorkStaysWhole() async throws {
        let two = try await Two()
        defer { two.clean() }
        for (engine, world) in zip(two.engines, [two.first, two.second]) {
            #expect(await engine.cross(world.agent).failureValue == nil)
            #expect(try await two.seen(two.mac) == Self.work)
            #expect(try await two.seen(two.windows) == Self.bare)
        }
        for (engine, world) in zip(two.engines, [two.first, two.second]) {
            #expect(await engine.sendBack(world.agent.sessionID).failureValue == nil)
            #expect(try await two.seen(two.windows) == Self.work)
            #expect(try await two.seen(two.mac) == Self.bare)
        }
    }

    @Test(arguments: [false, true]) func undoingTheSecondTouchesNothingTheFirstBrought(goesBack: Bool) async throws {
        let two = try await Two()
        defer { two.clean() }
        #expect(await two.engines[0].cross(two.first.agent).failureValue == nil)
        if goesBack {
            #expect(await two.engines[1].cross(two.second.agent).failureValue == nil)
            #expect(await two.engines[0].sendBack(two.first.agent.sessionID).failureValue == nil)
            two.second.windows.state.withLock { $0.failsResume = true }
            #expect(await two.engines[1].sendBack(two.second.agent.sessionID).failureValue != nil)
        } else {
            two.second.mac.state.withLock { $0.failsResume = true }
            #expect(await two.engines[1].cross(two.second.agent).failureValue != nil)
        }
        #expect(try await two.seen(goesBack ? two.windows : two.mac) == Self.work)
        #expect(try await two.seen(goesBack ? two.mac : two.windows) == Self.bare)
        let aside = try await NativeWorld.sh(goesBack ? two.windows : two.mac, "git for-each-ref refs/kiwibridge/guardado")
        #expect(aside.isEmpty, "\(aside)")
    }

    private static let hers = "echo 'da pessoa' >> a.txt"

    enum Before: CaseIterable { case nobody, clean, gone }

    @Test(arguments: [false, true], Before.allCases)
    func whatThePersonWasWritingIsNeverTakenForAnAgents(goesBack: Bool, before: Before) async throws {
        let two = try await Two()
        defer { two.clean() }
        let arrival = goesBack ? two.windows : two.mac
        let (first, second) = (two.first.agent, two.second.agent)
        if goesBack {
            for (engine, agent) in zip(two.engines, [first, second]) { #expect(await engine.cross(agent).failureValue == nil) }
        }
        if before != .gone { _ = try await NativeWorld.sh(goesBack ? two.mac : two.windows, "git checkout -q . && git clean -fdq") }
        if before != .nobody {
            let went = goesBack ? await two.engines[0].sendBack(first.sessionID) : await two.engines[0].cross(first)
            #expect(went.failureValue == nil)
        } else if !goesBack {
            _ = try await NativeWorld.sh(two.mac, "git fetch -q '\(two.windows)' t12-fix && git checkout -q -B t12-fix FETCH_HEAD")
        }
        if before == .gone {
            try FileManager.default.removeItem(atPath: goesBack ? two.first.windows.jobFolder : "\(two.first.mac.home)/.claude/jobs/7f3c2a10")
            two.first.mac.state.withLock { $0.listed = false }
            _ = try await NativeWorld.sh(arrival, "git checkout -q . && git clean -fdq")
        }
        _ = try await NativeWorld.sh(arrival, Self.hers)
        let result = goesBack ? await two.engines[1].sendBack(second.sessionID) : await two.engines[1].cross(second)
        #expect(result.failureValue?.description.contains("mudanças sem commit") == true, "\(result)")
        #expect(try await two.seen(arrival) == "one\ntwo\nda pessoa\n M a.txt")
    }

    @Test(arguments: [false, true]) func whatThePersonWritesHalfwayIsNotTakenEither(goesBack: Bool) async throws {
        let world = try await NativeWorld()
        let (engine, dir) = try world.engine()
        defer {
            try? FileManager.default.removeItem(atPath: world.root)
            try? FileManager.default.removeItem(at: dir)
        }
        #expect(await engine.cross(world.agent).failureValue == nil)
        _ = try await NativeWorld.sh(world.agent.macFolder, "git checkout -q . && git clean -fdq")
        if !goesBack { #expect(await engine.sendBack(world.agent.sessionID).failureValue == nil) }
        let arrival = goesBack ? world.windows.repo : world.agent.macFolder
        let writes: @Sendable () async -> Void = { _ = try? await NativeWorld.sh(arrival, Self.hers) }
        if goesBack { world.mac.state.withLock { $0.onStop = writes } } else { world.windows.state.withLock { $0.onStop = writes } }
        let result = goesBack ? await engine.sendBack(world.agent.sessionID) : await engine.cross(world.agent)
        #expect(result.failureValue?.description.contains("mudanças sem commit") == true, "\(result)")
        #expect(try await NativeWorld.sh(arrival, "tail -n 1 a.txt") == "da pessoa")
    }

    @Test(arguments: [false, true]) func newWorkStillWaitsForACleanFolder(goesBack: Bool) async throws {
        let two = try await Two()
        defer { two.clean() }
        #expect(await two.engines[0].cross(two.first.agent).failureValue == nil)
        if goesBack {
            #expect(await two.engines[1].cross(two.second.agent).failureValue == nil)
            #expect(await two.engines[0].sendBack(two.first.agent.sessionID).failureValue == nil)
        }
        _ = try await NativeWorld.sh(goesBack ? two.mac : two.windows, "echo outra >> a.txt")
        let result = goesBack ? await two.engines[1].sendBack(two.second.agent.sessionID) : await two.engines[1].cross(two.second.agent)
        #expect(result.failureValue?.description.contains("mudanças sem commit") == true)
        #expect(try await two.seen(goesBack ? two.windows : two.mac) == Self.work)
        #expect(try await two.seen(goesBack ? two.mac : two.windows) == "one\ntwo\noutra\n M a.txt")
    }
}

@Suite struct SameFolderWordsTests {
    private struct Shared: Decodable {
        struct Person: Decodable {
            var name: String
            var folder: String
        }
        struct Case: Decodable {
            var from: String
            var comes: Bool
            var moving: [Person]
            var others: [Person]
            var lines: [String]
        }
        var title: String
        var cases: [Case]
    }

    @Test func bothAppsWarnWithTheSameWords() throws {
        let repo = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let shared = try JSONDecoder().decode(Shared.self, from: Data(contentsOf: repo.appending(path: "Tests/shared/same-folder.json")))
        #expect(shared.title == SameFolder.title && shared.cases.count == 4)
        for one in shared.cases {
            func those(_ people: [Shared.Person]) -> [SameFolder.One] { people.map { SameFolder.One(name: $0.name, folder: $0.folder) } }
            #expect(SameFolder.lines(those(one.moving), others: those(one.others), from: one.from, comes: one.comes) == one.lines)
        }
    }

    @Test func onlyWhoIsAwakeAndStaysCounts() throws {
        func line(_ id: String, _ pid: String) -> String {
            #"{\#(pid)"id":"7f3c2a1\#(id)","cwd":"C:\\Users\\dev\\code\\loja","kind":"background","startedAt":1797261269617,"sessionId":"s\#(id)","name":"b\#(id)","status":"idle","state":"done"}"#
        }
        let sessions = try #require(BackgroundSessions.parseList("[\(line("1", #""pid":11,"#)),\(line("2", #""pid":12,"#)),\(line("3", ""))]"))
        #expect(SameFolder.others(sessions, besides: ["s1"]).map(\.name) == ["b2"])
    }
}
