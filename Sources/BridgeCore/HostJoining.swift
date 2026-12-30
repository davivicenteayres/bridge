import CryptoKit
import Foundation

struct HostBytes: Sendable, Equatable, Decodable {
    let bytes: Data

    init(_ bytes: Data) { self.bytes = bytes }

    init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        guard let bytes = Data(base64Encoded: try container.decode(String.self)) else {
            throw DecodingError.dataCorruptedError(in: container, debugDescription: "not base64")
        }
        self.bytes = bytes
    }
}

struct HostCard: Sendable, Equatable, Decodable {
    enum Role: String, Sendable, Decodable {
        case controls, receives
    }

    enum Confirms: Sendable, Equatable, Decodable {
        case enclave(Data)
        case hello(Data)

        init(from decoder: any Decoder) throws {
            let one = try HostCase(decoder)
            switch one.name {
            case "enclave": self = .enclave(try one.read(HostBytes.self).bytes)
            case "hello": self = .hello(try one.read(HostBytes.self).bytes)
            default: throw one.unknown
            }
        }
    }

    let identity: HostMachine
    let orders: HostBytes?
    let confirms: Confirms?
    let role: Role
    let salt: HostNonce

    fileprivate var framed: Data {
        let (kind, key): (String, Data) =
            switch confirms {
            case nil: ("none", Data())
            case .enclave(let key): ("enclave", key)
            case .hello(let key): ("hello", key)
            }
        return HostJoining.framed([identity.bytes, orders?.bytes ?? Data(), Data(kind.utf8), key, Data(role.rawValue.utf8)])
    }
}

struct HostJoining: Sendable, Equatable, Decodable {
    let session: HostNonce
    let isSideA: Bool
    let ours: HostCard
    let theirs: HostCard

    var text: String { signed("side:\(isSideA ? "a" : "b")", "accepted") }

    var numberThere: String {
        let side = Data((isSideA ? "b" : "a").utf8)
        let number = hash([label("number"), transcript, side]).prefix(8).reduce(UInt64(0)) { $0 << 8 | UInt64($1) } % 1_000_000
        let digits = String(number)
        return String(repeating: "0", count: 6 - digits.count) + digits
    }

    func vouchText(by machine: HostMachine) -> String { signed("vouch:\(machine.text)", "vouched") }

    func isAskedOf(_ machine: HostMachine) -> Bool {
        ours.role == .receives && theirs.role == .controls && Set([ours.identity, theirs.identity, machine]).count == 3
    }

    func isOurs(orders: Data, confirms: Data) -> Bool {
        ours.role == .controls && ours.orders?.bytes == orders && ours.confirms == .enclave(confirms) && ours.identity != theirs.identity
    }

    private var sides: (a: HostCard, b: HostCard) { isSideA ? (ours, theirs) : (theirs, ours) }

    private var transcript: Data {
        let (a, b) = sides
        return hash([
            label("transcript"), session.bytes, commitment(a, "a"), commitment(b, "b"), a.framed, a.salt.bytes, b.framed, b.salt.bytes,
        ])
    }

    private func signed(_ first: String, _ last: String) -> String {
        let written = transcript.map { String(UInt16($0) + 0x100, radix: 16).dropFirst() }.joined()
        return ConfirmChipKey.headers[2]
            + "\(first)\ntranscript:\(written)\na:\(sides.a.identity.text)\nb:\(sides.b.identity.text)\n\(last)\n"
    }

    private func commitment(_ card: HostCard, _ side: String) -> Data {
        hash([label("commitment"), session.bytes, Data(side.utf8), card.framed, card.salt.bytes])
    }

    private func label(_ word: String) -> Data { Data("kiwibridge-host-join-v1 \(word)".utf8) }

    private func hash(_ fields: [Data]) -> Data { Data(SHA256.hash(data: Self.framed(fields))) }

    fileprivate static func framed(_ fields: [Data]) -> Data {
        fields.reduce(into: Data()) { all, field in
            withUnsafeBytes(of: UInt64(field.count).bigEndian) { all.append(contentsOf: $0) }
            all.append(field)
        }
    }
}

extension HostMachine {
    fileprivate var bytes: Data {
        let digits = Array(text.utf8).map { $0 < 58 ? $0 - 48 : $0 - 87 }
        return Data(stride(from: 0, to: digits.count, by: 2).map { digits[$0] << 4 | digits[$0 + 1] })
    }
}
