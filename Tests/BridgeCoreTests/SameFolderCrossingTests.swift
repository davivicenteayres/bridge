import Foundation
import Testing

@testable import BridgeCore

private extension NativeWorld {
    func neighbour() async throws -> NativeWorld {
        let other = try await NativeWorld()
        for (theirs, ours) in [(other.windows.repo, windows.repo), (other.agent.macFolder, agent.macFolder)] {
            try FileManager.default.removeItem(atPath: theirs)
            try FileManager.default.createSymbolicLink(atPath: theirs, withDestinationPath: ours)
        }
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
