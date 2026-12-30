import Foundation
import LocalAuthentication

public struct HostChipKeys: HostKeys {
    private let orderKey: URL
    private let confirmKeys: URL
    private let reason: @Sendable (HostBox) async -> String?

    public init(
        orderKey: URL = OrderChipKey.defaultURL, confirmKeys: URL = ConfirmChipKey.defaultFolder,
        reason: @escaping @Sendable (HostBox) async -> String?
    ) {
        self.orderKey = orderKey
        self.confirmKeys = confirmKeys
        self.reason = reason
    }

    public func orderPoint() throws -> Data? {
        try unlessMissing { try OrderChipKey.open(at: orderKey).publicPoint }
    }

    public func makeOrderKey() throws -> Data {
        try OrderChipKey.create(at: orderKey).publicPoint
    }

    public func signOrder(_ text: String) throws -> Data? {
        try unlessMissing { try OrderChipKey.open(at: orderKey).sign(text) }
    }

    public func confirmPoint(of bridge: BridgeName) throws -> Data? {
        try unlessMissing { try ConfirmChipKey.open(for: bridge, in: confirmKeys).publicPoint }
    }

    public func deleteConfirmKey(of bridge: BridgeName) throws {
        try ConfirmChipKey.delete(for: bridge, in: confirmKeys)
    }

    public func confirm(_ box: HostBox) async -> Data? {
        guard let reason = await reason(box), !reason.isEmpty else { return nil }
        let touch = HostTouch()
        return await withTaskCancellationHandler {
            await touch.sign(box.text, with: box.bridge, in: confirmKeys, reason: reason)
        } onCancel: {
            Task { await touch.cancel() }
        }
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
