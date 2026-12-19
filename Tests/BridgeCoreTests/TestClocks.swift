import BridgeCore
import Synchronization

final class SteppedClock: Sendable {
    private let elapsed = Mutex(Duration.zero)
    private let sleeps = Mutex(0)

    var passed: Duration { elapsed.withLock { $0 } }
    var slept: Int { sleeps.withLock { $0 } }

    var clock: WaitClock {
        WaitClock(
            now: { self.passed },
            sleep: { step in
                self.elapsed.withLock { $0 += step }
                self.sleeps.withLock { $0 += 1 }
                await Task.yield()
            })
    }
}

extension WaitClock {
    static var stepped: WaitClock { SteppedClock().clock }

    static let stopped = WaitClock(now: { .zero }, sleep: { _ in try? await Task.sleep(for: .seconds(3600)) })
}
