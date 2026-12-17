import CryptoKit
import Foundation

public struct EloPairRequest: Sendable, Equatable, Identifiable {
    public let id: UUID
    public let key: String
    public let publicKey: String
    public let code: String
    public let askedAt: Date
    public let replaces: Date?

    public init(id: UUID = UUID(), key: String, publicKey: String, code: String, askedAt: Date, replaces: Date? = nil) {
        self.id = id
        self.key = key
        self.publicKey = publicKey
        self.code = code
        self.askedAt = askedAt
        self.replaces = replaces
    }
}

public enum EloPairCard: Sendable, Equatable, Identifiable {
    case asking(EloPairRequest)
    case clash(UUID)

    public var id: UUID {
        switch self {
        case .asking(let request): request.id
        case .clash(let id): id
        }
    }
}

public enum EloPairCode {
    public static func code(spki: Data, pairNonce: Data) -> String {
        let hash = SHA256.hash(data: spki + pairNonce)
        let number = hash.prefix(4).reduce(UInt32(0)) { $0 << 8 | UInt32($1) }
        let digits = String(number % 1_000_000)
        return String(repeating: "0", count: 6 - digits.count) + digits
    }

    public static func shown(_ code: String) -> String {
        "\(code.prefix(3)) \(code.dropFirst(3))"
    }

    public static func newPairNonce() -> Data {
        var generator = SystemRandomNumberGenerator()
        return Data((0..<32).map { _ in UInt8.random(in: .min ... .max, using: &generator) })
    }
}

public enum EloPairOutcome: Sendable, Equatable {
    case added
    case gone
    case failed(String)
}

public actor EloPairings {
    public static let lifetime: TimeInterval = 300

    let keys: EloKeyStore
    let now: @Sendable () -> Date
    let onChange: @Sendable (EloPairCard?) -> Void
    private var pending: EloPairRequest?
    private var clashed = false

    public init(
        keys: EloKeyStore = EloKeyStore(), now: @escaping @Sendable () -> Date = { Date() },
        onChange: @escaping @Sendable (EloPairCard?) -> Void = { _ in }
    ) {
        self.keys = keys
        self.now = now
        self.onChange = onChange
    }

    public func ask(key: String, spki: Data, pairNonce: Data = EloPairCode.newPairNonce()) -> String? {
        if clashed { return nil }
        if current != nil {
            pending = nil
            clashed = true
            onChange(.clash(UUID()))
            return nil
        }
        let request = EloPairRequest(
            key: key, publicKey: spki.base64EncodedString(), code: EloPairCode.code(spki: spki, pairNonce: pairNonce), askedAt: now(),
            replaces: keys.key(named: key)?.addedAt)
        pending = request
        onChange(.asking(request))
        return EloApproval.base64URL(pairNonce)
    }

    public var current: EloPairRequest? {
        guard let pending, isFresh(pending) else { return nil }
        return pending
    }

    public func accept(_ id: UUID) -> EloPairOutcome {
        guard let request = pending, request.id == id else { return .gone }
        clear()
        guard isFresh(request) else { return .gone }
        do {
            try keys.add(EloKey(name: request.key, publicKey: request.publicKey, addedAt: now()))
            return .added
        } catch {
            return .failed("Não consegui gravar a chave (\(error.localizedDescription)).")
        }
    }

    public func closeClash() {
        guard clashed else { return }
        clashed = false
        onChange(nil)
    }

    public func decline(_ id: UUID) {
        guard pending?.id == id else { return }
        clear()
    }

    public func expire(_ id: UUID) {
        guard let request = pending, request.id == id, !isFresh(request) else { return }
        clear()
    }

    private func isFresh(_ request: EloPairRequest) -> Bool {
        let age = now().timeIntervalSince(request.askedAt)
        return age >= 0 && age <= Self.lifetime
    }

    private func clear() {
        pending = nil
        onChange(nil)
    }
}
