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
        let bridge = try #require(BridgeName(String(repeating: "a1", count: 16)))
        let other = try #require(BridgeName(String(repeating: "b2", count: 16)))
        let made = try ConfirmChipKey.make()
        #expect(!FileManager.default.fileExists(atPath: folder.path))
        try made.keep(for: bridge, in: folder)
        try ConfirmChipKey.make().keep(for: other, in: folder)
        #expect(throws: OrderChipError.exists) { try ConfirmChipKey.make().keep(for: bridge, in: folder) }
        let again = try ConfirmChipKey.open(for: bridge, in: folder)
        #expect(try ConfirmChipKey.open(for: other, in: folder).publicPoint != made.publicPoint)
        #expect(again.publicPoint == made.publicPoint)
        let refused = #expect(throws: (any Error).self) { try again.sign(text, asking: silent) }
        let causes = Self.causes(of: refused)
        print("o chip recusou sem a pessoa: \(causes)")
        #expect(causes.contains { Self.notInteractive.contains($0) }, "recusou por outro motivo: \(causes)")
        let free = try SecureEnclave.P256.Signing.PrivateKey()
        let freeAgain = try SecureEnclave.P256.Signing.PrivateKey(
            dataRepresentation: free.dataRepresentation, authenticationContext: silent)
        #expect(throws: Never.self) { try freeAgain.signature(for: Data(text.utf8)) }
    }

    private static let notInteractive = [
        "\(LAError.errorDomain) \(LAError.notInteractive.rawValue)",
        "\(NSOSStatusErrorDomain) \(errSecInteractionNotAllowed)",
    ]

    private static func causes(of error: (any Error)?) -> [String] {
        var causes: [String] = []
        var next = error.map { $0 as NSError }
        while let cause = next, causes.count < 8 {
            causes.append("\(cause.domain) \(cause.code)")
            next = cause.userInfo[NSUnderlyingErrorKey] as? NSError
        }
        return causes
    }

    @Test func theNameOfABridgeIsNeverAPath() {
        #expect(BridgeName(String(repeating: "0f", count: 16)) != nil)
        for text in ["", "../../order-key", String(repeating: "0F", count: 16), String(repeating: "a", count: 33)] {
            #expect(BridgeName(text) == nil)
        }
    }

    @Test func eachKeyOnlySignsItsOwnTexts() {
        let order = OrderChipKey.header + "from:a\n"
        #expect(!ConfirmChipKey.isConfirmation(order))
        #expect(!ConfirmChipKey.isConfirmation("kiwibridge-elo-action-v1\n"))
        #expect(OrderChipKey.isOrder(OrderChipKey.forgetHeader + "from:a\n"))
        #expect(!ConfirmChipKey.isConfirmation(OrderChipKey.forgetHeader + "from:a\n"))
        #expect(!ConfirmChipKey.isConfirmation(OrderChipKey.listHeader + "from:a\n"))
        for header in ConfirmChipKey.headers {
            #expect(ConfirmChipKey.isConfirmation(header + "from:a\n"))
            #expect(!OrderChipKey.isOrder(header + "from:a\n"))
        }
        #expect(!ConfirmChipKey.isConfirmation(text + String(repeating: "a", count: OrderChipKey.maxBytes)))
    }
}
