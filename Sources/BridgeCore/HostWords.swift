import Foundation

enum HostWords {
    static func text(_ value: String) -> String {
        var out = "\""
        for scalar in value.unicodeScalars {
            switch scalar {
            case "\"": out += "\\\""
            case "\\": out += "\\\\"
            case "\u{08}": out += "\\b"
            case "\u{0C}": out += "\\f"
            case "\n": out += "\\n"
            case "\r": out += "\\r"
            case "\t": out += "\\t"
            case _ where scalar.value < 0x20: out += "\\u00" + (scalar.value < 0x10 ? "0" : "") + String(scalar.value, radix: 16)
            default: out.unicodeScalars.append(scalar)
            }
        }
        return out + "\""
    }

    static func object(_ fields: [(String, String?)]) -> String {
        let written = fields.compactMap { name, value in value.map { "\(text(name)):\($0)" } }
        return "{" + written.joined(separator: ",") + "}"
    }

    static func which(_ agent: String) -> String {
        object([("agent", text(agent))])
    }

    static func saying(_ agent: String, _ said: String) -> String {
        object([("agent", text(agent)), ("text", text(said))])
    }

    static func opening(_ opening: HostOpening) -> String {
        object([
            ("kind", text(opening.kind.rawValue)), ("preset", text(opening.preset)), ("project", opening.project.map(text)), ("name", text(opening.name)),
            ("message", text(opening.message)),
        ])
    }

    static func landing(_ landing: HostLanding, through: HostMachine?) -> String {
        object([
            ("kind", text(landing.kind.rawValue)), ("name", text(landing.name)), ("preset", text(landing.preset)), ("project", landing.project.map(text)),
            ("creates", landing.creates ? "true" : nil), ("through", through.map { text($0.text) }),
        ])
    }

    static func giving(_ agent: String, _ kind: HostAgentKind, _ code: HostTree?, _ invented: HostInvented) -> String? {
        guard let give = invented.give, (give.code == nil) == (code == nil) else { return nil }
        let wanted = give.code.map { wanted in
            object([
                ("seen", code.map { text($0.text) }), ("haves", "[" + wanted.haves.map { text($0.text) }.joined(separator: ",") + "]"),
                ("branch", wanted.branch.map { text($0.text) } ?? "null"), ("accepted", wanted.accepted.map { text($0.text) }),
            ])
        }
        let stays = give.seatStays == true ? "true" : nil
        let gives = object([
            ("kind", text(kind.rawValue)), ("crossing", text(give.crossing.text)), ("agent", text(agent)), ("code", wanted), ("seatStays", stays),
        ])
        return object([("give", gives)])
    }

    static func taking(_ agent: String, _ landing: HostLanding, _ invented: HostInvented) -> String? {
        guard let take = invented.take else { return nil }
        let total = object([("bytes", String(take.total.bytes)), ("sha256", text(take.total.sha256.text))])
        let lands = self.landing(landing, through: take.landing.through)
        return object([
            ("take", object([("crossing", text(take.crossing.text)), ("agent", text(agent)), ("total", total), ("landing", lands)]))
        ])
    }
}

struct HostInvented: Decodable {
    struct Give: Decodable {
        struct Code: Decodable {
            let haves: [HostTree]
            let branch: HostTree?
            let accepted: HostNonce?
        }

        let crossing: BridgeName
        let code: Code?
        let seatStays: Bool?
    }

    struct Take: Decodable {
        struct Total: Decodable {
            let bytes: UInt64
            let sha256: HostNonce
        }

        struct Landing: Decodable {
            let through: HostMachine?
        }

        let crossing: BridgeName
        let total: Total
        let landing: Landing
    }

    let give: Give?
    let take: Take?
}

struct HostLooked: Decodable {
    struct One: Decodable {
        let agent: String
    }

    let there: One?
    let seat: One?
    let room: One?
}

extension HostOrder {
    var crossing: String? {
        guard action == .move, let invented = try? JSONDecoder().decode(HostInvented.self, from: Data(data.utf8)) else { return nil }
        return (invented.give?.crossing ?? invented.take?.crossing)?.text
    }
}
