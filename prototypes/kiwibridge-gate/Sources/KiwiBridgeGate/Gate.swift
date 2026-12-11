import Foundation

/// Códigos de saída do `kiwibridge-gate`.
public enum ExitCode: Int32, Sendable {
    case approved = 0
    case denied = 1
    case usage = 2
}

public struct GateOutcome: Equatable, Sendable {
    public let exitCode: ExitCode
    /// O que vai pra saída padrão.
    public let stdout: String
    /// O que vai pra saída de erro.
    public let stderr: String
}

/// O porteiro: limpa o texto, pede o Touch ID e decide a saída.
/// Qualquer coisa que não seja uma aprovação explícita vira negado (fecha por padrão).
public struct Gate: Sendable {
    let authenticator: any Authenticator

    public init(authenticator: any Authenticator = LocalAuthenticator()) {
        self.authenticator = authenticator
    }

    public func run(arguments: [String], readStdin: () -> String?) async -> GateOutcome {
        let command: Command
        do {
            command = try ArgumentParser.parse(arguments)
        } catch {
            return GateOutcome(exitCode: .usage, stdout: "", stderr: "kiwibridge-gate: \(error)\n\n\(ArgumentParser.usage)\n")
        }

        guard case .run(let options) = command else {
            return GateOutcome(exitCode: .approved, stdout: ArgumentParser.usage + "\n", stderr: "")
        }

        guard let raw = options.text ?? readStdin() else {
            return GateOutcome(exitCode: .usage, stdout: "", stderr: "kiwibridge-gate: não consegui ler a entrada padrão\n")
        }
        let text = RequestText.sanitize(raw)
        guard !text.isEmpty else {
            return GateOutcome(exitCode: .usage, stdout: "", stderr: "kiwibridge-gate: o texto do pedido está vazio\n")
        }

        let result = await authenticator.authenticate(
            reason: RequestText.reason(for: text),
            policy: options.biometricsOnly ? .biometricsOnly : .biometricsOrPassword,
            timeout: .seconds(options.timeoutSeconds)
        )
        return Self.outcome(for: result, json: options.json)
    }

    static func outcome(for result: AuthResult, json: Bool) -> GateOutcome {
        switch result {
        case .approved:
            let line = json ? #"{"approved":true,"result":"approved"}"# : "aprovado"
            return GateOutcome(exitCode: .approved, stdout: line + "\n", stderr: "")
        case .denied(let denial):
            let line = json
                ? jsonLine(["approved": false, "result": "denied", "reason": denial.code, "message": denial.message])
                : "negado: \(denial.message)"
            return GateOutcome(exitCode: .denied, stdout: line + "\n", stderr: "")
        }
    }

    private static func jsonLine(_ object: [String: Any]) -> String {
        let data = (try? JSONSerialization.data(withJSONObject: object, options: [.sortedKeys, .withoutEscapingSlashes])) ?? Data()
        return String(decoding: data, as: UTF8.self)
    }
}
