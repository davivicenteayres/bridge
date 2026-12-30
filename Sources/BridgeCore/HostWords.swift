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
            ("preset", text(opening.preset)), ("project", opening.project.map(text)), ("name", text(opening.name)),
            ("message", text(opening.message)),
        ])
    }

    static func landing(_ landing: HostLanding, through: HostMachine?) -> String {
        object([
            ("name", text(landing.name)), ("preset", text(landing.preset)), ("project", landing.project.map(text)),
            ("through", through.map { text($0.text) }),
        ])
    }

    static func giving(_ agent: String, _ invented: HostInvented) -> String? {
        guard let crossing = invented.give?.crossing.text else { return nil }
        return object([("give", object([("crossing", text(crossing)), ("agent", text(agent))]))])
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
        let crossing: BridgeName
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

extension HostOrder {
    var crossing: String? {
        guard action == .move, let invented = try? JSONDecoder().decode(HostInvented.self, from: Data(data.utf8)) else { return nil }
        return (invented.give?.crossing ?? invented.take?.crossing)?.text
    }
}
