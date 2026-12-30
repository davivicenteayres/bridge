import Foundation

public struct HostPhoto: Sendable, Equatable {
    public static let side = 128
    public static let bytes = side * side * 3

    public let pixels: Data

    public init?(pixels: Data) {
        guard pixels.count == Self.bytes else { return nil }
        self.pixels = pixels
    }
}

extension HostPhoto: Codable {
    public init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        let text = try container.decode(String.self)
        guard let pixels = Data(base64Encoded: text), let photo = Self(pixels: pixels) else {
            throw DecodingError.dataCorruptedError(in: container, debugDescription: "not a photo")
        }
        self = photo
    }

    public func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        try container.encode(pixels.base64EncodedString())
    }
}

public struct HostUnopenedPhoto: Sendable, Equatable, Decodable {
    public enum Kind: String, Sendable, Decodable { case png, jpeg }

    public let number: UInt64
    public let kind: Kind
    public let bytes: Data
}

public struct HostYou: Sendable, Equatable, Decodable {
    public let machine: HostMachine?
    public let name: String?
    public let provider: HostProvider?
    public let photo: HostPhoto?
    public let hasAccountPhoto: Bool
    public let usesAccountPhoto: Bool
}
