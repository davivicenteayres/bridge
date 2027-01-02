import BridgeCore
import Foundation
import LocalAuthentication

struct MacOwnerCheck: OwnerCheck {
    var canAsk: Bool {
        var why: NSError?
        return LAContext().canEvaluatePolicy(.deviceOwnerAuthentication, error: &why) || (why as? LAError)?.code != .passcodeNotSet
    }

    func confirm(reason: String) async -> OwnerAnswer { await Self.ask(.deviceOwnerAuthentication, reason) }

    static func ask(_ policy: LAPolicy, _ reason: String) async -> OwnerAnswer {
        let context = LAContext()
        do {
            return try await context.evaluatePolicy(policy, localizedReason: reason) ? .approved : .failed
        } catch let error as LAError {
            // Each LocalAuthentication error becomes one answer, and none of them lets the crossing start.
            switch error.code {
            case .userCancel, .appCancel, .systemCancel, .userFallback: return .cancelled
            case .passcodeNotSet: return .unavailable
            default: return .failed
            }
        } catch {
            // An error outside LAError still means nobody confirmed, so nothing moves.
            return .failed
        }
    }
}

struct FingerFirstCheck: OwnerCheck {
    var whyNoFinger: @Sendable () -> LAError.Code? = {
        var why: NSError?
        guard !LAContext().canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: &why) else { return nil }
        return (why as? LAError)?.code
    }
    var ask: @Sendable (LAPolicy, String) async -> OwnerAnswer = MacOwnerCheck.ask

    func confirm(reason: String) async -> OwnerAnswer {
        switch whyNoFinger() {
        case .biometryNotAvailable, .biometryNotEnrolled, .biometryNotPaired, .biometryDisconnected:
            await ask(.deviceOwnerAuthentication, reason)
        default:
            await ask(.deviceOwnerAuthenticationWithBiometrics, reason)
        }
    }
}

struct YesOwnerCheck: OwnerCheck {
    func confirm(reason: String) async -> OwnerAnswer { .approved }
}

struct NoOwnerCheck: OwnerCheck {
    func confirm(reason: String) async -> OwnerAnswer { .failed }
}

struct DemoOwnerCheck: OwnerCheck {
    let holds: Bool
    let declines: Bool

    static var fromArguments: DemoOwnerCheck {
        DemoOwnerCheck(
            holds: CommandLine.arguments.contains("--demo-bring-ask"),
            declines: CommandLine.arguments.contains("--demo-bring-no"))
    }

    func confirm(reason: String) async -> OwnerAnswer {
        if holds {
            try? await Task.sleep(for: .seconds(3600))
            return .cancelled
        }
        try? await Task.sleep(for: .milliseconds(600))
        return declines ? .cancelled : .approved
    }
}
