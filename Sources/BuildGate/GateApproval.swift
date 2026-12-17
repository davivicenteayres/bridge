import BridgeCore
import Foundation
import KiwiBridgeGate

extension BuildGateService {
    public enum Approval: Sendable, Equatable {
        case finger(AuthResult)
        case windows(BuildApprovals.Answer)
    }

    static func decides(_ finger: AuthResult) -> Bool {
        switch finger {
        case .approved, .denied(.canceledByUser), .denied(.failed), .denied(.timedOut): true
        case .denied(.canceledBySystem), .denied(.lockedOut), .denied(.notInteractive), .denied(.unavailable), .denied(.other): false
        }
    }

    public static func approval(
        finger: @escaping @Sendable () async -> AuthResult,
        windows: (@Sendable () async -> BuildApprovals.Answer?)?,
        timeout: Duration
    ) async -> Approval {
        guard let windows else { return .finger(await finger()) }
        return await withTaskGroup(of: Approval?.self) { group in
            group.addTask { .finger(await finger()) }
            group.addTask { await windows().map(Approval.windows) }
            group.addTask {
                try? await Task.sleep(for: timeout)
                return Task.isCancelled ? nil : .finger(.denied(.timedOut))
            }
            var fingerSaid: AuthResult?
            var result: Approval = .finger(.denied(.timedOut))
            while let next = await group.next() {
                guard let next else { continue }
                if case .finger(let said) = next, !decides(said) {
                    fingerSaid = said
                    continue
                }
                if case .finger(.denied(.timedOut)) = next, let fingerSaid {
                    result = .finger(fingerSaid)
                } else {
                    result = next
                }
                break
            }
            group.cancelAll()
            return result
        }
    }
}
