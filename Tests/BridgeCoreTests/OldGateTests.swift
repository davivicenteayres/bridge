import Foundation
import Testing

@testable import BridgeCore

@Suite struct OldGateTests {
    @Test func onlyTheFilesOfTheOldGateLeave() throws {
        let files = FileManager.default
        let folder = files.temporaryDirectory.appending(path: "old-gate-\(UUID().uuidString)")
        try files.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? files.removeItem(at: folder) }
        let stays = ["requests.json", "presets.json", "elo-keys.json"]
        for name in OldGate.names + stays { try Data("{}".utf8).write(to: folder.appending(path: name)) }
        for _ in 1...2 {
            OldGate.clear(in: folder)
            #expect(try files.contentsOfDirectory(atPath: folder.path).sorted() == stays.sorted())
        }
    }
}
