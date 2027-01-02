import CryptoKit
import Foundation

public struct HostMachine: Sendable, Hashable, Codable {
    public let text: String

    public init?(_ text: String) {
        guard text.utf8.count == 64, text.utf8.allSatisfy({ (48...57).contains($0) || (97...102).contains($0) }) else { return nil }
        self.text = text
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        guard let machine = HostMachine(try container.decode(String.self)) else {
            throw DecodingError.dataCorruptedError(in: container, debugDescription: "not a machine id")
        }
        self = machine
    }

    public func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        try container.encode(text)
    }
}

public enum HostAction: String, Sendable, Codable {
    case see, agents, stop, open, message, move, follow, code
}

public enum HostAllows: String, Sendable, Codable {
    case lookAndStop, everything

    var word: String {
        switch self {
        case .lookAndStop: "look-and-stop"
        case .everything: "everything"
        }
    }
}

public struct HostNonce: Sendable, Equatable, Decodable {
    let bytes: Data

    init?(_ bytes: Data) {
        guard bytes.count == 32 else { return nil }
        self.bytes = bytes
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        guard let bytes = Data(base64Encoded: try container.decode(String.self)), let nonce = HostNonce(bytes) else {
            throw DecodingError.dataCorruptedError(in: container, debugDescription: "not a nonce")
        }
        self = nonce
    }

    var text: String { bytes.base64EncodedString() }
}

public struct HostOrder: Sendable, Equatable, Decodable {
    public let from: HostMachine
    public let to: HostMachine
    public let action: HostAction
    let data: String
    let nonce: HostNonce

    public static func == (one: HostOrder, other: HostOrder) -> Bool {
        one.from == other.from && one.to == other.to && one.action == other.action && one.nonce == other.nonce
            && one.data.utf8.elementsEqual(other.data.utf8)
    }

    var orderText: String { text(OrderChipKey.header) }
    var confirmText: String { text(ConfirmChipKey.headers[0]) }

    private func text(_ header: String) -> String {
        let hash = Data(SHA256.hash(data: Data(data.utf8))).base64EncodedString()
        return header + "from:\(from.text)\nto:\(to.text)\naction:\(action.rawValue)\ndata:\(hash)\nnonce:\(nonce.text)\n"
    }
}

public struct HostPass: Sendable, Equatable, Decodable {
    public let from: HostMachine
    public let to: HostMachine
    public let allows: HostAllows
    let nonce: HostNonce

    var text: String {
        ConfirmChipKey.headers[1]
            + "from:\(from.text)\nto:\(to.text)\nallows:\(allows.word)\nnonce:\(nonce.text)\n"
    }
}

public struct HostStandOrder: Sendable, Equatable, Decodable {
    public let at: HostMachine
    public let by: HostMachine
    public let gone: HostMachine
    let bridge: HostMachine

    var text: String {
        "kiwibridge-host-stand-v1\nat:\(at.text)\nby:\(by.text)\ngone:\(gone.text)\nbridge:\(bridge.text)\n"
    }
}

public enum HostToConfirm: Sendable, Equatable, Decodable {
    case order(HostOrder)
    case pass(HostPass)
    case forget(HostStandOrder)

    private enum CodingKeys: CodingKey {
        case order, pass, forget
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        guard container.allKeys.count == 1, let key = container.allKeys.first else {
            throw DecodingError.dataCorrupted(.init(codingPath: container.codingPath, debugDescription: "not one thing to confirm"))
        }
        switch key {
        case .order: self = .order(try container.decode(HostOrder.self, forKey: .order))
        case .pass: self = .pass(try container.decode(HostPass.self, forKey: .pass))
        case .forget: self = .forget(try container.decode(HostStandOrder.self, forKey: .forget))
        }
    }

    var asker: HostMachine {
        switch self {
        case .order(let order): order.from
        case .pass(let pass): pass.from
        case .forget(let standing): standing.by
        }
    }

    var text: String {
        switch self {
        case .order(let order): order.confirmText
        case .pass(let pass): pass.text
        case .forget(let standing): standing.text
        }
    }
}
