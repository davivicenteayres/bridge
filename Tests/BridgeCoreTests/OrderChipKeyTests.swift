import CryptoKit
import Foundation
import Testing

@testable import BridgeCore

@Suite struct OrderChipKeyTests {
    private let folder = FileManager.default.temporaryDirectory.appending(path: "order-chip-\(UUID().uuidString)")
    private var url: URL { folder.appending(path: "order-key") }
    private let text = OrderChipKey.header + "from:a\nto:b\naction:see\nnonce:c\n"

    @Test(.enabled(if: SecureEnclave.isAvailable))
    func theKeyIsMadeOnceComesBackTheSameAndSigns() throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        #expect(throws: OrderChipError.noKey) { try OrderChipKey.open(at: url) }
        let made = try OrderChipKey.create(at: url)
        #expect(throws: OrderChipError.exists) { try OrderChipKey.create(at: url) }
        let again = try OrderChipKey.open(at: url)
        #expect(again.publicPoint == made.publicPoint)
        #expect(made.publicPoint.count == 65)
        let signature = try again.sign(text)
        #expect(signature.count == 64)
        let key = try P256.Signing.PublicKey(x963Representation: made.publicPoint)
        #expect(key.isValidSignature(try P256.Signing.ECDSASignature(rawRepresentation: signature), for: Data(text.utf8)))
        let mode = try FileManager.default.attributesOfItem(atPath: url.path)[.posixPermissions] as? Int
        #expect(mode == 0o600)
        try OrderChipKey.delete(at: url)
        #expect(throws: OrderChipError.noKey) { try OrderChipKey.open(at: url) }
    }

    @Test(.enabled(if: SecureEnclave.isAvailable))
    func aFileFromAnotherChipIsRefusedAndNeverReplaced() throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let foreign = Data(repeating: 7, count: 284)
        try foreign.write(to: url)
        #expect(throws: OrderChipError.otherChip) { try OrderChipKey.open(at: url) }
        #expect(throws: OrderChipError.exists) { try OrderChipKey.create(at: url) }
        #expect(try Data(contentsOf: url) == foreign)
    }

    @Test(.enabled(if: !SecureEnclave.isAvailable))
    func aMacWithoutAChipMakesNoKey() {
        #expect(throws: OrderChipError.noChip) { try OrderChipKey.create(at: url) }
        #expect(!FileManager.default.fileExists(atPath: url.path))
    }

    @Test func onlyAnOrderTextIsSigned() {
        #expect(OrderChipKey.isOrder(text))
        #expect(OrderChipKey.isOrder(OrderChipKey.listHeader + "from:a\n"))
        for other in ["", "see", "kiwibridge-host-order-v1", "kiwibridge-host-order-v2\n"] {
            #expect(!OrderChipKey.isOrder(other))
        }
        #expect(!OrderChipKey.isOrder(text + String(repeating: "a", count: OrderChipKey.maxBytes)))
    }

    @Test(.enabled(if: SecureEnclave.isAvailable)) func eachIdentityHasItsOwnKeyAndLosesOnlyThat() throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: "order-keys-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        let keys = HostChipKeys(orderKeys: folder) { _ in "" }
        let old = try #require(HostMachine(String(repeating: "01", count: 32)))
        let new = try #require(HostMachine(String(repeating: "02", count: 32)))
        let points = try [keys.makeOrderKey(of: old), keys.makeOrderKey(of: new)]
        #expect(points[0] != points[1])
        try keys.deleteOrderKey(of: old)
        try keys.deleteOrderKey(of: old)
        #expect(try keys.orderPoint(of: old) == nil && keys.signOrder(text, by: old) == nil)
        #expect(try keys.orderPoint(of: new) == points[1])
    }
}
