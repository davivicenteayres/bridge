import Foundation
import LocalAuthentication
import Synchronization

/// Por que um pedido não foi aprovado.
public enum Denial: Equatable, Sendable {
    case canceledByUser
    case failed
    case timedOut
    case canceledBySystem
    case lockedOut
    case notInteractive
    case unavailable(String)
    case other(String)

    /// Código curto e estável, pro JSON e pros scripts.
    public var code: String {
        switch self {
        case .canceledByUser: "user_cancel"
        case .failed: "failed"
        case .timedOut: "timeout"
        case .canceledBySystem: "system_cancel"
        case .lockedOut: "locked_out"
        case .notInteractive: "not_interactive"
        case .unavailable: "unavailable"
        case .other: "other"
        }
    }

    public var message: String {
        switch self {
        case .canceledByUser: "cancelado por você"
        case .failed: "digital ou senha não conferiu"
        case .timedOut: "tempo esgotado sem resposta"
        case .canceledBySystem: "o macOS cancelou (tela bloqueada ou outro app tomou a frente)"
        case .lockedOut: "Touch ID travado por tentativas erradas; desbloqueie com a senha e tente de novo"
        case .notInteractive: "não há tela pra mostrar o Touch ID (rodou fora da sessão gráfica?)"
        case .unavailable(let detail): "Touch ID indisponível: \(detail)"
        case .other(let detail): "erro: \(detail)"
        }
    }
}

public enum AuthResult: Equatable, Sendable {
    case approved
    case denied(Denial)
}

public enum AuthPolicy: Sendable {
    /// Digital, com a opção de usar a senha do Mac.
    case biometricsOrPassword
    /// Só digital.
    case biometricsOnly
}

public protocol Authenticator: Sendable {
    func authenticate(reason: String, policy: AuthPolicy, timeout: Duration) async -> AuthResult
}

/// Touch ID de verdade, pelo LocalAuthentication.
public struct LocalAuthenticator: Authenticator {
    public init() {}

    public func authenticate(reason: String, policy: AuthPolicy, timeout: Duration) async -> AuthResult {
        let laPolicy: LAPolicy = switch policy {
        case .biometricsOrPassword: .deviceOwnerAuthentication
        case .biometricsOnly: .deviceOwnerAuthenticationWithBiometrics
        }
        let box = ContextBox()

        var availability: NSError?
        guard box.context.canEvaluatePolicy(laPolicy, error: &availability) else {
            if let code = availability.flatMap({ LAError.Code(rawValue: $0.code) }) {
                return .denied(Self.denial(for: code, detail: availability?.localizedDescription ?? ""))
            }
            return .denied(.unavailable(availability?.localizedDescription ?? "motivo desconhecido"))
        }

        let timedOut = Mutex(false)
        let timer = Task {
            try? await Task.sleep(for: timeout)
            guard !Task.isCancelled else { return }
            timedOut.withLock { $0 = true }
            box.context.invalidate()
        }
        defer { timer.cancel() }

        let (success, error) = await withTaskCancellationHandler {
            await withCheckedContinuation { (continuation: CheckedContinuation<(Bool, NSError?), Never>) in
                box.context.evaluatePolicy(laPolicy, localizedReason: reason) { success, error in
                    continuation.resume(returning: (success, error as NSError?))
                }
            }
        } onCancel: {
            box.context.invalidate()
        }

        if success { return .approved }
        guard let error else { return .denied(.failed) }
        guard error.domain == LAError.errorDomain, let code = LAError.Code(rawValue: error.code) else {
            return .denied(.other(error.localizedDescription))
        }
        if code == .appCancel, timedOut.withLock({ $0 }) { return .denied(.timedOut) }
        return .denied(Self.denial(for: code, detail: error.localizedDescription))
    }

    static func denial(for code: LAError.Code, detail: String) -> Denial {
        switch code {
        case .userCancel, .userFallback: .canceledByUser
        case .authenticationFailed: .failed
        case .systemCancel, .appCancel: .canceledBySystem
        case .biometryLockout: .lockedOut
        case .notInteractive: .notInteractive
        case .biometryNotAvailable, .biometryNotEnrolled, .passcodeNotSet,
             .biometryDisconnected, .biometryNotPaired, .invalidDimensions:
            .unavailable(detail)
        default: .other("\(detail) (LAError \(code.rawValue))")
        }
    }
}

/// O LAContext não é Sendable, mas o `invalidate()` é feito pra ser chamado de
/// outra thread enquanto a avaliação está pendente.
private final class ContextBox: @unchecked Sendable {
    let context = LAContext()
}
