import AppKit
import BridgeCore

@MainActor final class UseNotice {
    static let shared = UseNotice()
    nonisolated static let id = "used-from-"
    private var telling: Set<HostMachine> = []
    private let openedAt = Date.now
    var opens: (@MainActor (HostMachine) -> Void)?

    nonisolated static func machine(of identifier: String) -> HostMachine? {
        identifier.hasPrefix(id) ? HostMachine(String(identifier.dropFirst(id.count))) : nil
    }

    func tell(_ used: HostUsed, _ name: String, told: @escaping () -> Void) {
        guard used.tells(isInFront: NSApp.isActive, openedAt: openedAt), telling.insert(used.machine).inserted else { return }
        Task {
            defer { telling.remove(used.machine) }
            guard await WaitingNotice.shared.isAllowed() else { return }
            if await WaitingNotice.shared.show(Self.id + used.machine.text, Words.UseNotice.title(name: name), Words.UseNotice.body) { told() }
        }
    }
}
