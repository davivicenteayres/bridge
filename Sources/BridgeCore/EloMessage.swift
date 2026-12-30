import Foundation

extension Elo {
    public static let maxMessage = 4000

    static let refusedInMessage: [ClosedRange<UInt32>] = [
        0x0000...0x0008,
        0x000B...0x001F,
        0x007F...0x009F,
        0x00AD...0x00AD,
        0x034F...0x034F,
        0x0600...0x0605,
        0x061C...0x061C,
        0x06DD...0x06DD,
        0x070F...0x070F,
        0x0890...0x0891,
        0x08E2...0x08E2,
        0x115F...0x1160,
        0x17B4...0x17B5,
        0x180B...0x180F,
        0x200B...0x200C,
        0x200E...0x200F,
        0x2028...0x202E,
        0x2060...0x206F,
        0x2800...0x2800,
        0x3164...0x3164,
        0xFE00...0xFE0D,
        0xFEFF...0xFEFF,
        0xFFA0...0xFFA0,
        0xFFF0...0xFFFB,
        0x110BD...0x110BD,
        0x110CD...0x110CD,
        0x13430...0x1343F,
        0x1BCA0...0x1BCA3,
        0x1D173...0x1D17A,
        0xE0000...0xE0FFF,
    ]

    public static func messageProblem(_ message: String) -> String? {
        let scalars = message.unicodeScalars
        if let bad = scalars.first(where: { scalar in refusedInMessage.contains { $0.contains(scalar.value) } }) {
            let code = String(bad.value, radix: 16, uppercase: true)
            let padded = String(repeating: "0", count: max(0, 4 - code.count)) + code
            return "A mensagem tem um caractere que não aparece na tela (U+\(padded)). Tire e tente de novo."
        }
        if message.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { return "A mensagem está em branco." }
        if scalars.count > maxMessage { return "A mensagem passou de \(maxMessage) caracteres." }
        if let first = scalars.first(where: { !$0.properties.isWhitespace }), ["-", "/", "!"].contains(first) {
            return "A mensagem não pode começar com -, / nem !: o Claude Code pode ler como comando."
        }
        return nil
    }

    static let oldWindows = Failure(.badArgs, "A Bridge do Windows está desatualizada. Atualize lá pra abrir um agente neste Mac.")

    struct LooseStart: Decodable {
        var args: Raw

        struct Raw: Decodable {
            var join: Strict.Raw?
            var message: Strict.Raw?
        }
    }

    struct LooseChallenge: Decodable {
        var args: Args

        struct Args: Decodable {
            var action: String
            var args: LooseStart.Raw
        }
    }

    static func startRefusal(_ action: Action, _ data: Data, _ decoder: JSONDecoder) -> Failure? {
        let raw: LooseStart.Raw?
        switch action {
        case .sessionStart, .sessionMessage:
            raw = (try? decoder.decode(LooseStart.self, from: data))?.args
        case .eloChallenge:
            let asked = try? decoder.decode(LooseChallenge.self, from: data)
            raw = [Action.sessionStart, .sessionMessage].map(\.rawValue).contains(asked?.args.action) ? asked?.args.args : nil
        default:
            raw = nil
        }
        guard let raw else { return nil }
        if raw.join != nil { return oldWindows }
        guard case .string(let message) = raw.message else { return nil }
        return messageProblem(message).map { Failure(.badArgs, $0) }
    }
}
