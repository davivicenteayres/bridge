import Foundation
import Security

public struct EloKey: Sendable, Equatable, Codable {
    public var name: String
    public var publicKey: String
    public var addedAt: Date

    public init(name: String, publicKey: String, addedAt: Date) {
        self.name = name
        self.publicKey = publicKey
        self.addedAt = addedAt
    }
}

public struct EloKeyStore: Sendable {
    public let url: URL

    public init(url: URL = EloKeyStore.defaultURL) { self.url = url }

    public static var defaultURL: URL {
        URL.applicationSupportDirectory.appending(path: "KiwiBridge/elo-keys.json")
    }

    public func load() -> [EloKey] {
        guard let data = try? Data(contentsOf: url) else { return [] }
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        return (try? decoder.decode([EloKey].self, from: data)) ?? []
    }

    public func key(named name: String) -> EloKey? {
        load().first { $0.name == name }
    }

    public func add(_ key: EloKey) throws {
        try save(load().filter { $0.name != key.name } + [key])
    }

    public func remove(named name: String) throws {
        try save(load().filter { $0.name != name })
    }

    func save(_ keys: [EloKey]) throws {
        let fm = FileManager.default
        let folder = url.deletingLastPathComponent()
        try fm.createDirectory(at: folder, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        let encoder = JSONEncoder()
        encoder.dateEncodingStrategy = .iso8601
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        let temp = folder.appending(path: ".\(url.lastPathComponent).\(UUID().uuidString)")
        guard fm.createFile(atPath: temp.path, contents: try encoder.encode(keys), attributes: [.posixPermissions: 0o600]) else {
            throw CocoaError(.fileWriteUnknown)
        }
        _ = try fm.replaceItemAt(url, withItemAt: temp, options: .usingNewMetadataOnly)
    }
}

public enum EloRSA {
    public static let minBits = 2048
    public static let maxBits = 4096

    static let rsaEncryption: [UInt8] = [0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x01, 0x01]

    public static func isUsable(spki: Data) -> Bool {
        publicKey(spki: spki) != nil
    }

    public static func verify(_ text: String, signature: Data, spki: Data) -> Bool {
        guard let key = publicKey(spki: spki) else { return false }
        var error: Unmanaged<CFError>?
        let ok = SecKeyVerifySignature(
            key, .rsaSignatureMessagePKCS1v15SHA256, Data(text.utf8) as CFData, signature as CFData, &error)
        error?.release()
        return ok
    }

    static func publicKey(spki: Data) -> SecKey? {
        guard let pkcs1 = pkcs1(fromSPKI: spki) else { return nil }
        let attributes = [kSecAttrKeyType: kSecAttrKeyTypeRSA, kSecAttrKeyClass: kSecAttrKeyClassPublic] as CFDictionary
        var error: Unmanaged<CFError>?
        guard let key = SecKeyCreateWithData(pkcs1 as CFData, attributes, &error) else {
            error?.release()
            return nil
        }
        let bits = SecKeyGetBlockSize(key) * 8
        return (minBits...maxBits).contains(bits) ? key : nil
    }

    static func pkcs1(fromSPKI spki: Data) -> Data? {
        var outer = DER(Array(spki))
        guard let info = outer.read(tag: 0x30), outer.isAtEnd else { return nil }
        var fields = DER(info)
        guard let algorithm = fields.read(tag: 0x30), let bits = fields.read(tag: 0x03), fields.isAtEnd else { return nil }
        var algo = DER(algorithm)
        guard algo.read(tag: 0x06) == rsaEncryption else { return nil }
        if !algo.isAtEnd {
            guard algo.read(tag: 0x05) == [], algo.isAtEnd else { return nil }
        }
        guard bits.first == 0x00, bits.count > 1 else { return nil }
        var key = DER(Array(bits.dropFirst()))
        guard key.read(tag: 0x30) != nil, key.isAtEnd else { return nil }
        return Data(bits.dropFirst())
    }

    struct DER {
        let bytes: [UInt8]
        var at = 0

        init(_ bytes: [UInt8]) { self.bytes = bytes }

        var isAtEnd: Bool { at == bytes.count }

        mutating func read(tag: UInt8) -> [UInt8]? {
            guard at + 2 <= bytes.count, bytes[at] == tag else { return nil }
            var index = at + 1
            var length = Int(bytes[index])
            index += 1
            if length & 0x80 != 0 {
                let count = length & 0x7F
                guard (1...3).contains(count), index + count <= bytes.count, bytes[index] != 0 else { return nil }
                length = bytes[index..<index + count].reduce(0) { $0 << 8 | Int($1) }
                guard length >= 0x80 else { return nil }
                index += count
            }
            guard index + length <= bytes.count else { return nil }
            at = index + length
            return Array(bytes[index..<index + length])
        }
    }
}
