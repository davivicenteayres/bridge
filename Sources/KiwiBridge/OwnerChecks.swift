import BridgeCore
import Foundation
import LocalAuthentication

struct MacOwnerCheck: OwnerCheck {
    func confirm(reason: String) async -> OwnerAnswer {
        let context = LAContext()
        do {
            return try await context.evaluatePolicy(.deviceOwnerAuthentication, localizedReason: reason) ? .approved : .failed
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
