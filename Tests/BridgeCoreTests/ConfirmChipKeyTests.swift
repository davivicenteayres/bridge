import CryptoKit
import Foundation
import LocalAuthentication
import Testing

@testable import BridgeCore

@Suite struct ConfirmChipKeyTests {
    private static let isInCI = ProcessInfo.processInfo.environment["GITHUB_ACTIONS"] == "true"
    private let folder = FileManager.default.temporaryDirectory.appending(path: "confirm-chip-\(UUID().uuidString)")
    private let text = ConfirmChipKey.headers[0] + "from:a\nto:b\naction:open\ndata:c\nnonce:d\n"

    @Test(.enabled(if: isInCI && SecureEnclave.isAvailable, "só no GitHub: nunca abre uma caixa no Mac de alguém"))
    func theKeyOfConfirmationNeverSignsWithoutThePerson() throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let silent = LAContext()
        silent.interactionNotAllowed = true
        let made = try ConfirmChipKey.create(at: folder.appending(path: "confirm-key"))
        let again = try ConfirmChipKey.open(at: folder.appending(path: "confirm-key"))
        #expect(again.publicPoint == made.publicPoint)
        #expect(throws: (any Error).self) { try again.sign(text, asking: silent) }
        let free = try SecureEnclave.P256.Signing.PrivateKey()
        let freeAgain = try SecureEnclave.P256.Signing.PrivateKey(
            dataRepresentation: free.dataRepresentation, authenticationContext: silent)
        #expect(throws: Never.self) { try freeAgain.signature(for: Data(text.utf8)) }
    }

    @Test func eachKeyOnlySignsItsOwnTexts() {
        let order = OrderChipKey.header + "from:a\n"
        #expect(!ConfirmChipKey.isConfirmation(order))
        #expect(!ConfirmChipKey.isConfirmation("kiwibridge-elo-action-v1\n"))
        for header in ConfirmChipKey.headers {
            #expect(ConfirmChipKey.isConfirmation(header + "from:a\n"))
            #expect(!OrderChipKey.isOrder(header + "from:a\n"))
        }
        #expect(!ConfirmChipKey.isConfirmation(text + String(repeating: "a", count: OrderChipKey.maxBytes)))
    }
}
