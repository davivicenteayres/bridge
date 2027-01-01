import Foundation
import Testing

@testable import BridgeCore

@Suite("A versão")
struct BridgeVersionTests {
    @Test func itSaysItsDayAsOnTheWindows() throws {
        let file = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().appending(path: "shared/versions.json")
        for pair in try JSONDecoder().decode([[String]].self, from: Data(contentsOf: file)) { #expect(BridgeVersion.line(pair[0]) == pair[1]) }
    }
}
