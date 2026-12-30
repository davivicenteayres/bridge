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
    public static let maxBytes = 4096

    private let key: SecureEnclave.P256.Signing.PrivateKey

    public static var defaultURL: URL {
        URL.applicationSupportDirectory.appending(path: "KiwiBridge/order-key")
    }

    public static func create(at url: URL = defaultURL) throws -> OrderChipKey {
        guard SecureEnclave.isAvailable else { throw OrderChipError.noChip }
        guard !FileManager.default.fileExists(atPath: url.path) else { throw OrderChipError.exists }
        let key = try SecureEnclave.P256.Signing.PrivateKey()
        try save(key.dataRepresentation, at: url)
        return OrderChipKey(key: key)
    }

    public static func open(at url: URL = defaultURL) throws -> OrderChipKey {
        guard SecureEnclave.isAvailable else { throw OrderChipError.noChip }
        guard FileManager.default.fileExists(atPath: url.path) else { throw OrderChipError.noKey }
        let data = try Data(contentsOf: url)
        guard let key = try? SecureEnclave.P256.Signing.PrivateKey(dataRepresentation: data) else {
            throw OrderChipError.otherChip
        }
        return OrderChipKey(key: key)
    }

    public static func delete(at url: URL = defaultURL) throws {
        guard FileManager.default.fileExists(atPath: url.path) else { return }
        try FileManager.default.removeItem(at: url)
    }

    public var publicPoint: Data { key.publicKey.x963Representation }

    public func sign(_ text: String) throws -> Data {
        guard Self.isOrder(text) else { throw OrderChipError.notAnOrder }
        return try key.signature(for: Data(text.utf8)).rawRepresentation
    }

    static func isOrder(_ text: String) -> Bool {
        text.utf8.count <= maxBytes && text.utf8.starts(with: header.utf8)
    }

    private static func save(_ data: Data, at url: URL) throws {
        let fm = FileManager.default
        try fm.createDirectory(
            at: url.deletingLastPathComponent(), withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        let temp = url.deletingLastPathComponent().appending(path: ".\(url.lastPathComponent).\(UUID().uuidString)")
        guard fm.createFile(atPath: temp.path, contents: data, attributes: [.posixPermissions: 0o600]) else {
            throw CocoaError(.fileWriteUnknown)
        }
        do {
            try fm.moveItem(at: temp, to: url)
        } catch {
            try? fm.removeItem(at: temp)
            throw error
        }
    }
}
