import Foundation
import Synchronization

public final class HomeComputer: Sendable {
    private static let key = "homeComputer"

    private let ours = Mutex<HostMachine?>(nil)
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

    public func weAre(_ machine: HostMachine?) { ours.withLock { $0 = machine } }

    func hear(_ said: String?) -> String? {
        let machine = said.flatMap { HostMachine($0) }
        if machine != heard {
            if let machine { kept.set([place: machine.text], forKey: Self.key) } else { kept.removeObject(forKey: Self.key) }
            onHeard(machine)
        }
        return ours.withLock { $0?.text }
    }
}
