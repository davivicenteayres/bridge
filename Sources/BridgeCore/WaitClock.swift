import Foundation

public struct WaitClock: Sendable {
    public let now: @Sendable () -> Duration
    public let sleep: @Sendable (Duration) async -> Void

    public init(now: @escaping @Sendable () -> Duration, sleep: @escaping @Sendable (Duration) async -> Void) {
        self.now = now
        self.sleep = sleep
    }

    public static var real: WaitClock {
        let start = ContinuousClock.now
        return WaitClock(now: { ContinuousClock.now - start }, sleep: { try? await Task.sleep(for: $0) })
    }
}
