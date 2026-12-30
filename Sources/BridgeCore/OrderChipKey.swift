import CryptoKit
import Foundation

public enum OrderChipError: Error, Equatable {
    case noChip
    case noKey
    case exists
    case otherChip
    case notAnOrder
}

public struct OrderChipKey: Sendable {
    public static let header = "kiwibridge-host-order-v1\n"
    public static let forgetHeader = "kiwibridge-host-forget-v1\n"
    public static let listHeader = "kiwibridge-host-list-v1\n"
    public static let maxBytes = 4096

    private let key: SecureEnclave.P256.Signing.PrivateKey

    public static var defaultURL: URL {
        URL.applicationSupportDirectory.appending(path: "KiwiBridge/order-key")
    }

    public static func create(at url: URL = defaultURL) throws -> OrderChipKey {
        guard SecureEnclave.isAvailable else { throw OrderChipError.noChip }
        guard !FileManager.default.fileExists(atPath: url.path) else { throw OrderChipError.exists }
        let key = try SecureEnclave.P256.Signing.PrivateKey()
        try ChipFile.save(key.dataRepresentation, at: url)
        return OrderChipKey(key: key)
    }

    public static func open(at url: URL = defaultURL) throws -> OrderChipKey {
        guard SecureEnclave.isAvailable else { throw OrderChipError.noChip }
        let data = try ChipFile.read(at: url)
        guard let key = try? SecureEnclave.P256.Signing.PrivateKey(dataRepresentation: data) else {
            throw OrderChipError.otherChip
        }
        return OrderChipKey(key: key)
    }

    public static func delete(at url: URL = defaultURL) throws {
        try ChipFile.delete(at: url)
    }

    public var publicPoint: Data { key.publicKey.x963Representation }

    public func sign(_ text: String) throws -> Data {
        guard Self.isOrder(text) else { throw OrderChipError.notAnOrder }
        return try key.signature(for: Data(text.utf8)).rawRepresentation
    }

    static func isList(_ text: String) -> Bool {
        [listHeader, forgetHeader].contains { text.utf8.starts(with: $0.utf8) }
    }

    static func isOrder(_ text: String) -> Bool {
        text.utf8.count <= maxBytes && [header, forgetHeader, listHeader].contains { text.utf8.starts(with: $0.utf8) }
    }
}
