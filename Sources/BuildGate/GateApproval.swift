import BridgeCore
import Foundation
import KiwiBridgeGate

extension BuildGateService {
    public enum Approval: Sendable, Equatable {
        case finger(AuthResult)
        case windows(BuildApprovals.Answer)
    }

    struct Settling {
        private var fingerSaid: AuthResult?

        mutating func take(_ next: Approval) -> Approval? {
            if case .finger(let said) = next, !BuildGateService.decides(said) {
                fingerSaid = said
                return nil
            }
            if case .finger(.denied(.timedOut)) = next, let fingerSaid { return .finger(fingerSaid) }
            return next
        }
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
            var settling = Settling()
            var result: Approval = .finger(.denied(.timedOut))
            while let next = await group.next() {
                guard let next, let settled = settling.take(next) else { continue }
                result = settled
                break
            }
            group.cancelAll()
            return result
        }
    }
}
