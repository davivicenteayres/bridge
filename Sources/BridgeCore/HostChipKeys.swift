import Foundation
import LocalAuthentication
import Synchronization

public struct HostChipKeys: HostKeys {
    private let orderKeys: URL
    private let confirmKeys: URL
    private let reason: @Sendable (HostBox) async -> String?
    private let made = MadeKey()

    public init(
        orderKeys: URL = OrderChipKey.defaultFolder, confirmKeys: URL = ConfirmChipKey.defaultFolder,
        reason: @escaping @Sendable (HostBox) async -> String?
    ) {
        self.orderKeys = orderKeys
        self.confirmKeys = confirmKeys
        self.reason = reason
    }

    public func orderPoint(of machine: HostMachine) throws -> Data? {
        try unlessMissing { try OrderChipKey.open(at: place(of: machine)).publicPoint }
    }

    public func makeOrderKey(of machine: HostMachine) throws -> Data {
        try OrderChipKey.create(at: place(of: machine)).publicPoint
    }

    public func deleteOrderKey(of machine: HostMachine) throws {
        try OrderChipKey.delete(at: place(of: machine))
    }

    public func signOrder(_ text: String, by machine: HostMachine) throws -> Data? {
        try unlessMissing { try OrderChipKey.open(at: place(of: machine)).sign(text) }
    }

    public func confirmPoint(of bridge: BridgeName) throws -> Data? {
        try unlessMissing { try ConfirmChipKey.open(for: bridge, in: confirmKeys).publicPoint }
    }

    public func makeConfirmKey(for bridge: BridgeName) throws -> Data {
        let key = try ConfirmChipKey.make()
        made.set(key, for: bridge)
        return key.publicPoint
    }

    public func keepConfirmKey(of bridge: BridgeName) throws {
        guard let key = made.key(for: bridge) else { throw OrderChipError.noKey }
        try key.keep(for: bridge, in: confirmKeys)
        made.drop(bridge)
    }

    public func deleteConfirmKey(of bridge: BridgeName) throws {
        made.drop(bridge)
        try ConfirmChipKey.delete(for: bridge, in: confirmKeys)
    }

    public func confirm(_ box: HostBox) async -> Data? {
        guard let reason = await reason(box), !reason.isEmpty else { return nil }
        let isJoin = box.request == .join
        let found = isJoin ? made.key(for: box.bridge) : try? ConfirmChipKey.open(for: box.bridge, in: confirmKeys)
        guard let key = found else { return nil }
        let touch = HostTouch()
        return await withTaskCancellationHandler {
            await touch.sign(box.text, with: key, reason: reason)
        } onCancel: {
            Task { await touch.cancel() }
        }
    }

    private func place(of machine: HostMachine) -> URL {
        orderKeys.appending(path: machine.text)
    }

    private func unlessMissing(_ read: () throws -> Data) throws -> Data? {
        do {
            return try read()
        } catch OrderChipError.noKey {
            return nil
        }
    }
}

private final class MadeKey: Sendable {
    private let last = Mutex<(bridge: BridgeName, key: ConfirmChipKey)?>(nil)

    func set(_ key: ConfirmChipKey, for bridge: BridgeName) { last.withLock { $0 = (bridge, key) } }

    func key(for bridge: BridgeName) -> ConfirmChipKey? { last.withLock { $0?.bridge == bridge ? $0?.key : nil } }

    func drop(_ bridge: BridgeName) { last.withLock { if $0?.bridge == bridge { $0 = nil } } }
}

private actor HostTouch {
    private let context = LAContext()
    private var isCancelled = false

    func sign(_ text: String, with key: ConfirmChipKey, reason: String) async -> Data? {
        guard !isCancelled, await isThere(reason), !isCancelled else { return nil }
        return try? key.sign(text, asking: context)
    }

    func cancel() {
        isCancelled = true
        context.invalidate()
    }

    private func isThere(_ reason: String) async -> Bool {
        guard let control = try? ConfirmChipKey.askingThePerson() else { return false }
        return await withCheckedContinuation { answer in
            context.evaluateAccessControl(control, operation: .useKeySign, localizedReason: reason) { isThere, _ in
                answer.resume(returning: isThere)
            }
        }
    }
}
