import Foundation
import LocalAuthentication

public struct HostChipKeys: HostKeys {
    private let orderKeys: URL
    private let confirmKeys: URL
    private let reason: @Sendable (HostBox) -> String

    public init(
        orderKeys: URL = OrderChipKey.defaultFolder, confirmKeys: URL = ConfirmChipKey.defaultFolder,
        reason: @escaping @Sendable (HostBox) -> String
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

    public func deleteConfirmKey(of bridge: BridgeName) throws {
        try ConfirmChipKey.delete(for: bridge, in: confirmKeys)
    }

    public func confirm(_ box: HostBox) async -> Data? {
        let touch = HostTouch()
        return await withTaskCancellationHandler {
            await touch.sign(box.text, with: box.bridge, in: confirmKeys, reason: reason(box))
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

private actor HostTouch {
    private let context = LAContext()
    private var isCancelled = false

    func sign(_ text: String, with bridge: BridgeName, in folder: URL, reason: String) async -> Data? {
        guard !isCancelled, let key = try? ConfirmChipKey.open(for: bridge, in: folder), await isThere(reason), !isCancelled else {
            return nil
        }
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
