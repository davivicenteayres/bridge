import Foundation
import Synchronization

public final class HomeComputer: Sendable {
    private static let key = "homeComputer"

    private let ours = Mutex(Elo.OfComputer(isKnown: false, computer: nil))
    private let place: String
    private let suite: String?
    private let onHeard: @Sendable (HostMachine?) -> Void

    public init(windowsHost: String, suite: String? = nil, onHeard: @escaping @Sendable (HostMachine?) -> Void = { _ in }) {
        place = windowsHost
        self.suite = suite
        self.onHeard = onHeard
    }

    private var kept: UserDefaults { suite.flatMap { UserDefaults(suiteName: $0) } ?? .standard }

    public var heard: HostMachine? {
        guard let all = kept.dictionary(forKey: Self.key) as? [String: String] else { return nil }
        return all[place].flatMap { HostMachine($0) }
    }

    public func forget() {
        kept.removeObject(forKey: Self.key)
        onHeard(nil)
    }

    public func weAre(_ machine: HostMachine?) { ours.withLock { $0 = Elo.OfComputer(computer: machine?.text) } }

    func hear(_ said: Elo.OfComputer) -> Elo.OfComputer {
        let machine = said.computer.flatMap { HostMachine($0) }
        if said.isKnown, machine != heard {
            if let machine { kept.set([place: machine.text], forKey: Self.key) } else { kept.removeObject(forKey: Self.key) }
            onHeard(machine)
        }
        return ours.withLock { $0 }
    }
}
