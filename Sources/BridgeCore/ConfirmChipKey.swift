import CryptoKit
import Foundation
import LocalAuthentication
import Security

public struct BridgeName: Sendable, Equatable {
    public let text: String

    public init?(_ text: String) {
        guard text.utf8.count == 32, text.utf8.allSatisfy({ (48...57).contains($0) || (97...102).contains($0) }) else { return nil }
        self.text = text
    }
}

public struct ConfirmChipKey: Sendable {
    public static let headers = [
        "kiwibridge-host-confirm-v1\n", "kiwibridge-host-pass-v1\n", "kiwibridge-host-join-v1\n",
        "kiwibridge-host-stand-v1\n",
    ]

    private let stored: Data
    public let publicPoint: Data

    public static var defaultFolder: URL {
        URL.applicationSupportDirectory.appending(path: "KiwiBridge/confirm-keys")
    }

    public static func make() throws -> ConfirmChipKey {
        guard SecureEnclave.isAvailable else { throw OrderChipError.noChip }
        return ConfirmChipKey(try SecureEnclave.P256.Signing.PrivateKey(accessControl: askingThePerson()))
    }

    public func keep(for bridge: BridgeName, in folder: URL = defaultFolder) throws {
        let url = folder.appending(path: bridge.text)
        guard !FileManager.default.fileExists(atPath: url.path) else { throw OrderChipError.exists }
        try ChipFile.save(stored, at: url)
    }

    public static func open(for bridge: BridgeName, in folder: URL = defaultFolder) throws -> ConfirmChipKey {
        guard SecureEnclave.isAvailable else { throw OrderChipError.noChip }
        let data = try ChipFile.read(at: folder.appending(path: bridge.text))
        guard let key = try? SecureEnclave.P256.Signing.PrivateKey(dataRepresentation: data) else {
            throw OrderChipError.otherChip
        }
        return ConfirmChipKey(key)
    }

    public static func delete(for bridge: BridgeName, in folder: URL = defaultFolder) throws {
        try ChipFile.delete(at: folder.appending(path: bridge.text))
    }

    public func sign(_ text: String, reason: String) throws -> Data {
        let context = LAContext()
        context.localizedReason = reason
        return try sign(text, asking: context)
    }

    func sign(_ text: String, asking context: LAContext) throws -> Data {
        guard Self.isConfirmation(text) else { throw OrderChipError.notAnOrder }
        let key = try SecureEnclave.P256.Signing.PrivateKey(dataRepresentation: stored, authenticationContext: context)
        return try key.signature(for: Data(text.utf8)).rawRepresentation
    }

    static func isConfirmation(_ text: String) -> Bool {
        text.utf8.count <= OrderChipKey.maxBytes && headers.contains { text.utf8.starts(with: $0.utf8) }
    }

    private init(_ key: SecureEnclave.P256.Signing.PrivateKey) {
        stored = key.dataRepresentation
        publicPoint = key.publicKey.x963Representation
    }

    static func askingThePerson() throws -> SecAccessControl {
        guard
            let control = SecAccessControlCreateWithFlags(
                nil, kSecAttrAccessibleWhenUnlockedThisDeviceOnly, [.privateKeyUsage, .userPresence], nil)
        else { throw OrderChipError.noChip }
        return control
    }
}
