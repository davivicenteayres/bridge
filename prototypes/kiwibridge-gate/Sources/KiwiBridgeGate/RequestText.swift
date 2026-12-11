import Foundation

/// Limpa o texto do pedido antes de ir pro diálogo do Touch ID.
///
/// O texto vem de um agente do Windows, então não é de confiança: tira caracteres
/// de controle e de formatação (inclusive os que invertem a direção do texto, como
/// U+202E, e os de largura zero) pra que o que aparece na tela seja o que vai rodar,
/// e corta o tamanho pra caber no diálogo.
public enum RequestText {
    public static let maxLines = 12
    public static let maxCharacters = 600
    public static let reasonPrefix = "aprovar este pedido de build:"

    public static func sanitize(_ raw: String) -> String {
        let normalized = raw.replacingOccurrences(of: "\r\n", with: "\n")
            .replacingOccurrences(of: "\r", with: "\n")

        var cleaned = String.UnicodeScalarView()
        for scalar in normalized.unicodeScalars {
            if scalar == "\n" {
                cleaned.append(scalar)
            } else if scalar == "\t" {
                cleaned.append(" ")
            } else {
                switch scalar.properties.generalCategory {
                case .control, .format, .lineSeparator, .paragraphSeparator,
                     .privateUse, .surrogate, .unassigned:
                    cleaned.append(" ")
                default:
                    cleaned.append(scalar)
                }
            }
        }

        // Tira espaço sobrando de cada linha e junta linhas em branco seguidas.
        var lines: [String] = []
        for line in String(cleaned).split(separator: "\n", omittingEmptySubsequences: false) {
            let trimmed = line.split(separator: " ", omittingEmptySubsequences: true).joined(separator: " ")
            if trimmed.isEmpty, lines.last?.isEmpty ?? true { continue }
            lines.append(trimmed)
        }
        while lines.last?.isEmpty == true { lines.removeLast() }

        var truncated = false
        if lines.count > maxLines {
            lines = Array(lines.prefix(maxLines))
            truncated = true
        }
        var text = lines.joined(separator: "\n")
        if text.count > maxCharacters {
            text = String(text.prefix(maxCharacters))
            truncated = true
        }
        if truncated {
            text = text.trimmingTrailingWhitespace() + "…"
        }
        return text
    }

    /// Frase que vai no `localizedReason`. No macOS o diálogo mostra
    /// "<programa> quer <frase>", então ela começa com um verbo.
    public static func reason(for sanitized: String) -> String {
        "\(reasonPrefix)\n\n\(sanitized)"
    }
}

extension String {
    fileprivate func trimmingTrailingWhitespace() -> String {
        var s = Substring(self)
        while let last = s.last, last.isWhitespace { s = s.dropLast() }
        return String(s)
    }
}
