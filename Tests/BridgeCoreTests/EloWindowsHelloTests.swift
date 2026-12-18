import Foundation
import Testing
@testable import BridgeCore

@Suite struct EloWindowsHelloTests {
    struct Shared {
        var spki: String
        var sha256: String
    }

    static let vector = URL(filePath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        .appending(path: "tauri/core/src/elo/windows-hello-sha256.txt")

    static func shared() throws -> Shared {
        let lines = try String(contentsOf: vector, encoding: .utf8).split(separator: "\n")
        func value(_ name: String) -> String {
            lines.first { $0.hasPrefix("\(name):") }.map { String($0.dropFirst(name.count + 1)) } ?? ""
        }
        return Shared(spki: value("spki"), sha256: value("sha256"))
    }

    static func json(_ hello: EloOut.WindowsHello) throws -> String {
        let encoder = JSONEncoder()
        encoder.outputFormatting = .sortedKeys
        return String(decoding: try encoder.encode(hello), as: UTF8.self)
    }

    @Test func theDigestIsTheOneTheWindowsComputesFromTheSharedVector() throws {
        let shared = try Self.shared()
        let spki = try #require(Data(base64Encoded: shared.spki))
        #expect(EloOut.WindowsHello.digest(spki) == shared.sha256)
        #expect(shared.sha256.count == 64)
        let hello = EloOut.WindowsHello(EloKey(name: "windows-hello", publicKey: shared.spki, addedAt: Date()))
        #expect(try Self.json(hello) == #"{"registered":true,"sha256":"\#(shared.sha256)"}"#)
    }

    @Test func aMacWithoutTheKeySaysSoInsteadOfLeavingTheFieldOut() throws {
        #expect(try Self.json(EloOut.WindowsHello(nil)) == #"{"registered":false}"#)
        let settings = EloOut.Settings(MacSettings(liveCrossing: false, stayHere: nil, projectFolders: [:]))
        let encoder = JSONEncoder()
        encoder.outputFormatting = .sortedKeys
        let line = String(decoding: try encoder.encode(settings), as: UTF8.self)
        #expect(line.contains(#""windowsHello":{"registered":false}"#))
    }

    @Test func macSettingsSendsOnlyTheDigestOfTheKeyTheStoreKeeps() async throws {
        let shared = try Self.shared()
        let folder = FileManager.default.temporaryDirectory.appending(path: "elo-hello-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        let keys = EloKeyStore(url: folder.appending(path: "elo-keys.json"))
        let talk = EloConversation(mac: FakeEloMac(), keys: keys)
        _ = await talk.receive(EloConversationTests.hello)
        let before = await talk.receive(EloProtocolTests.request("mac.settings", "{}")).lines.joined()
        #expect(before.contains(#""windowsHello":{"registered":false}"#))
        try keys.add(EloKey(name: "windows-hello", publicKey: shared.spki, addedAt: Date()))
        let after = await talk.receive(EloProtocolTests.request("mac.settings", "{}")).lines.joined()
        #expect(after.contains(shared.sha256))
        #expect(!after.contains(shared.spki))
        #expect(!after.contains(String(shared.spki.prefix(40))))
    }
}
