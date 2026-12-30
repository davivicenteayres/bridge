import Foundation
import Testing

@testable import BridgeCore

@Suite("Os resultados guardados atravessam com a conversa") struct CrossingResultsTests {
    static let big = WindowsFilesTests.bytes(3 << 20)
    static let saved = ["tool-results/b1.txt": big, "subagents/model-calls/calls.jsonl.record": Data("um\n".utf8), "vazio.txt": Data()]

    static func write(_ files: [String: Data], in root: String) throws {
        for (path, data) in files {
            let full = "\(root)/\(path)"
            try FileManager.default.createDirectory(atPath: (full as NSString).deletingLastPathComponent, withIntermediateDirectories: true)
            try data.write(to: URL(filePath: full))
        }
    }

    static func read(_ root: String) -> [String: Data] {
        var found: [String: Data] = [:]
        for path in (try? FileManager.default.subpathsOfDirectory(atPath: root)) ?? [] {
            var isFolder: ObjCBool = false
            if FileManager.default.fileExists(atPath: "\(root)/\(path)", isDirectory: &isFolder), !isFolder.boolValue {
                found[path] = FileManager.default.contents(atPath: "\(root)/\(path)")
            }
        }
        return found
    }

    struct Trip {
        let world: NativeWorld
        let engine: CrossingEngine
        let store: URL
        var there: String { world.windows.path(String(nativeConversation.dropLast(6))) }
        var here: String { String(world.macConversation.dropLast(6)) }

        init() async throws {
            world = try await NativeWorld()
            (engine, store) = try world.engine()
            try CrossingResultsTests.write(CrossingResultsTests.saved, in: there)
        }

        func end() {
            try? FileManager.default.removeItem(atPath: world.root)
            try? FileManager.default.removeItem(at: store)
        }
    }

    @Test func theyGoToTheMacAndComeBackWithWhatWasAddedThere() async throws {
        let trip = try await Trip()
        defer { trip.end() }
        _ = try await trip.engine.cross(trip.world.agent).get()
        #expect(Self.read(trip.here) == Self.saved)
        #expect(!FileManager.default.fileExists(atPath: trip.there), "depois de o Mac retomar, nada fica no Windows")

        let added = ["tool-results/b2.txt": Data("do mac".utf8), "subagents/model-calls/calls.jsonl.record": Data("um\ndois\n".utf8)]
        try Self.write(added, in: trip.here)
        #expect(await trip.engine.sendBack(trip.world.agent.sessionID).failureValue == nil)
        #expect(Self.read(trip.there) == Self.saved.merging(added) { $1 })
        #expect(!FileManager.default.fileExists(atPath: trip.here))
        #expect(!trip.world.onWindows(".kiwibridge/\(trip.world.agent.sessionID).side"))
    }

    @Test func whatIsOnlyOnTheOtherSideStaysAndALinkIsNotFollowed() async throws {
        let trip = try await Trip()
        defer { trip.end() }
        try Self.write(["tool-results/so-aqui.txt": Data("mac".utf8)], in: trip.here)
        let secret = "\(trip.world.root)/fora.txt"
        try Data("segredo".utf8).write(to: URL(filePath: secret))
        try FileManager.default.createSymbolicLink(atPath: "\(trip.there)/atalho.txt", withDestinationPath: secret)

        let record = try await trip.engine.cross(trip.world.agent).get()
        #expect(Self.read(trip.here) == Self.saved.merging(["tool-results/so-aqui.txt": Data("mac".utf8)]) { $1 })
        #expect(FileManager.default.contents(atPath: secret) == Data("segredo".utf8))
        #expect(record.warnings.contains { $0.contains("1 arquivo guardado") }, "\(record.warnings)")
    }

    @Test func aFailureOnTheMacLeavesThemOnWindowsOnly() async throws {
        let trip = try await Trip()
        defer { trip.end() }
        trip.world.mac.state.withLock { $0.failsResume = true }
        #expect(await trip.engine.cross(trip.world.agent).failureValue != nil)
        #expect(Self.read(trip.there) == Self.saved)
        #expect(!FileManager.default.fileExists(atPath: trip.here))
    }

    @Test func aFailureOnWindowsLeavesThemOnTheMacOnly() async throws {
        let trip = try await Trip()
        defer { trip.end() }
        _ = try await trip.engine.cross(trip.world.agent).get()
        trip.world.windows.state.withLock { $0.failsResume = true }
        #expect(await trip.engine.sendBack(trip.world.agent.sessionID).failureValue != nil)
        #expect(Self.read(trip.here) == Self.saved)
        #expect(!FileManager.default.fileExists(atPath: trip.there))
    }

    var talk: (Trip) -> CrossingFile {
        { CrossingFile(kind: .conversation, windowsPath: nativeConversation, macPath: $0.world.macConversation) }
    }

    @Test func aReturnRefusedBecauseTheConversationsDivergedChangesNoResult() async throws {
        let trip = try await Trip()
        defer { trip.end() }
        let mine = ["tool-results/b1.txt": Data("do mac".utf8)]
        try Self.write(mine, in: trip.here)
        try Data("outra conversa".utf8).write(to: URL(filePath: trip.world.macConversation))
        await #expect(throws: CrossingError.self) { try await trip.world.ops.sendToWindows(talk(trip)) }
        #expect(Self.read(trip.there) == Self.saved)
        #expect(Self.read(trip.here) == mine)
    }

    @Test func theSourceLosesOnlyTheContentThatWasCopied() async throws {
        let trip = try await Trip()
        defer { trip.end() }
        _ = try await trip.world.ops.moveToMac(talk(trip))
        try Self.write(["tool-results/b1.txt": Data("mudou no windows".utf8)], in: trip.there)
        try Self.write(["subagents/model-calls/calls.jsonl.record": Data("um\ndois\n".utf8)], in: trip.here)
        let said = try #require(await trip.world.ops.leaveResults(talk(trip), onWindows: true))
        #expect(said.contains("1 arquivo guardado"), "\(said)")
        #expect(Self.read(trip.there) == ["tool-results/b1.txt": Data("mudou no windows".utf8)])
    }

    @Test func undoingWithWindowsAheadKeepsTheMacsOwnVersionAndSaysSo() async throws {
        let trip = try await Trip()
        defer { trip.end() }
        _ = try await trip.world.ops.moveToMac(talk(trip))
        try (NativeWorld.conversationBytes + Data("mais\n".utf8)).write(to: URL(filePath: trip.world.windows.path(nativeConversation)))
        try Self.write(["tool-results/b1.txt": Data("do mac".utf8), "tool-results/novo.txt": Data("novo".utf8)], in: trip.here)
        _ = try await trip.world.ops.moveToWindows(talk(trip))
        let said = await trip.world.ops.leaveResults(talk(trip), onWindows: false)
        #expect(said?.contains("1 arquivo guardado") == true, "\(String(describing: said))")
        #expect(Self.read(trip.there) == Self.saved.merging(["tool-results/novo.txt": Data("novo".utf8)]) { $1 })
        #expect(Self.read(trip.here) == ["tool-results/b1.txt": Data("do mac".utf8)])
    }

    @Test func leavingOnWindowsKeepsTheMacsResultsNextToItsConversation() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        let (engine, store, dir) = try world.recoveryEngine()
        defer { try? FileManager.default.removeItem(at: dir) }
        let there = world.windows.path(String(nativeConversation.dropLast(6))), here = String(world.macConversation.dropLast(6))
        let mine = ["tool-results/b1.txt": Data("do mac".utf8), "tool-results/novo.txt": Data("novo".utf8)]
        try Self.write(Self.saved, in: there)
        try Self.write(mine, in: here)
        try store.save(try await world.stuckAfterStart(macAlive: false, windowsTurn: true))

        let left = await engine.leaveOnWindows(world.agent.sessionID)
        #expect(left.problems.isEmpty, "\(left.problems)")
        let kept = try #require(left.kept)
        #expect(FileManager.default.contents(atPath: kept) == NativeWorld.conversationBytes + NativeWorld.macTurn)
        #expect(Self.read(String(kept.dropLast(6))) == mine)
        #expect(!FileManager.default.fileExists(atPath: here))
        #expect(Self.read(there) == Self.saved)
    }

    @Test func aNameOrPathWindowsRefusesStaysAndDoesNotStopTheRest() throws {
        for bad in ["aux.txt", "tool-results/COM1", "a/b.", "nul", "a:b", "../x"] { #expect(!SideFolder.isValid(bad), "\(bad)") }
        for good in ["console.txt", "tool-results/ação 1.txt", "com10.txt"] { #expect(SideFolder.isValid(good), "\(good)") }
        let long = SideFile(path: "tool-results/" + String(repeating: "x", count: 60), size: 0, sha: "a")
        let short = SideFile(path: "b.txt", size: 0, sha: "b")
        #expect(SideTree(files: [long, short]).missing(from: SideTree(rootLength: 200), replacing: true) == [short])
    }
}
