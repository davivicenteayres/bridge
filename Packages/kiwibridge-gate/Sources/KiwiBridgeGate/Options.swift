/// O que a linha de comando pediu.
public struct Options: Equatable, Sendable {
    /// Texto do pedido como veio; `nil` quando é pra ler da entrada padrão (`-`).
    public var text: String?
    public var timeoutSeconds: Int = 120
    public var biometricsOnly = false
    public var json = false

    public init(text: String? = nil, timeoutSeconds: Int = 120, biometricsOnly: Bool = false, json: Bool = false) {
        self.text = text
        self.timeoutSeconds = timeoutSeconds
        self.biometricsOnly = biometricsOnly
        self.json = json
    }
}

public enum Command: Equatable, Sendable {
    case help
    case run(Options)
}

public struct UsageError: Error, Equatable, CustomStringConvertible {
    public let description: String
    public init(_ description: String) { self.description = description }
}

public enum ArgumentParser {
    public static let timeoutRange = 1...600

    public static let usage = """
    uso: kiwibridge-gate [opções] "texto do pedido"
         kiwibridge-gate [opções] -          (lê o texto da entrada padrão)

    Mostra o Touch ID do macOS com o texto do pedido.
    Sai com 0 se aprovado, 1 se negado (cancelado, falhou, tempo esgotado ou
    Touch ID indisponível) e 2 se a chamada estiver errada.

    opções:
      --timeout SEG       nega sozinho depois de SEG segundos (1 a 600, padrão 120)
      --biometrics-only   só digital, sem a opção de usar a senha
      --json              imprime o resultado em JSON
      -h, --help          mostra esta ajuda
    """

    public static func parse(_ arguments: [String]) throws(UsageError) -> Command {
        var options = Options()
        var words: [String] = []
        var readStdin = false
        var onlyWords = false
        var index = arguments.startIndex

        while index < arguments.endIndex {
            let arg = arguments[index]
            index += 1
            if onlyWords {
                words.append(arg)
                continue
            }
            switch arg {
            case "-h", "--help":
                return .help
            case "--":
                onlyWords = true
            case "--biometrics-only":
                options.biometricsOnly = true
            case "--json":
                options.json = true
            case "-":
                readStdin = true
            case "--timeout":
                guard index < arguments.endIndex else { throw UsageError("--timeout precisa de um número de segundos") }
                options.timeoutSeconds = try parseTimeout(arguments[index])
                index += 1
            default:
                if arg.hasPrefix("--timeout=") {
                    options.timeoutSeconds = try parseTimeout(String(arg.dropFirst("--timeout=".count)))
                } else if arg.hasPrefix("-") && arg.count > 1 {
                    throw UsageError("opção desconhecida: \(arg)")
                } else {
                    words.append(arg)
                }
            }
        }

        if readStdin {
            guard words.isEmpty else { throw UsageError("use o texto ou '-' (entrada padrão), não os dois") }
            options.text = nil
        } else {
            guard !words.isEmpty else { throw UsageError("falta o texto do pedido") }
            options.text = words.joined(separator: " ")
        }
        return .run(options)
    }

    private static func parseTimeout(_ value: String) throws(UsageError) -> Int {
        guard let seconds = Int(value), timeoutRange.contains(seconds) else {
            throw UsageError("--timeout aceita de \(timeoutRange.lowerBound) a \(timeoutRange.upperBound) segundos, veio '\(value)'")
        }
        return seconds
    }
}
