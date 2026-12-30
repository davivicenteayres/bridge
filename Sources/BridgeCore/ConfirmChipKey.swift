import CryptoKit
import Foundation
import LocalAuthentication
import Security

public struct ConfirmChipKey: Sendable {
    public static let headers = ["kiwibridge-host-confirm-v1\n", "kiwibridge-host-pass-v1\n"]

    private let stored: Data
    public let publicPoint: Data

    public static var defaultURL: URL {
        URL.applicationSupportDirectory.appending(path: "KiwiBridge/confirm-key")
    }

    public static func create(at url: URL = defaultURL) throws -> ConfirmChipKey {
        guard SecureEnclave.isAvailable else { throw OrderChipError.noChip }
        guard !FileManager.default.fileExists(atPath: url.path) else { throw OrderChipError.exists }
        let key = try SecureEnclave.P256.Signing.PrivateKey(accessControl: askingThePerson())
        try ChipFile.save(key.dataRepresentation, at: url)
        return ConfirmChipKey(key)
    }

    public static func open(at url: URL = defaultURL) throws -> ConfirmChipKey {
        guard SecureEnclave.isAvailable else { throw OrderChipError.noChip }
        let data = try ChipFile.read(at: url)
        guard let key = try? SecureEnclave.P256.Signing.PrivateKey(dataRepresentation: data) else {
            throw OrderChipError.otherChip
        }
        return ConfirmChipKey(key)
    }

    public static func delete(at url: URL = defaultURL) throws {
        try ChipFile.delete(at: url)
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

    private static func askingThePerson() throws -> SecAccessControl {
        guard
            let control = SecAccessControlCreateWithFlags(
                nil, kSecAttrAccessibleWhenUnlockedThisDeviceOnly, [.privateKeyUsage, .userPresence], nil)
        else { throw OrderChipError.noChip }
        return control
    }
}
