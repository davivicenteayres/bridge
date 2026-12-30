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
}
