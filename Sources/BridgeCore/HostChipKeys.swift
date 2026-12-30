import Foundation
import LocalAuthentication
import Synchronization

public struct HostChipKeys: HostKeys {
    private let orderKeys: URL
    private let confirmKeys: URL
    private let reason: @Sendable (HostBox) async -> String?
    private let says: @Sendable (String) -> Void
    private let touch: (@Sendable (HostBox, String) async -> HostConfirmed)?
    private let made = MadeKey()

    public init(
        orderKeys: URL = OrderChipKey.defaultFolder, confirmKeys: URL = ConfirmChipKey.defaultFolder,
        says: @escaping @Sendable (String) -> Void = { _ in }, touch: (@Sendable (HostBox, String) async -> HostConfirmed)? = nil,
        reason: @escaping @Sendable (HostBox) async -> String?
    ) {
        self.orderKeys = orderKeys
        self.confirmKeys = confirmKeys
        self.reason = reason
        self.says = says
        self.touch = touch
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

    public func confirm(_ box: HostBox) async -> HostConfirmed {
        guard let reason = await reason(box), !reason.isEmpty else { return failed("o pedido não tem frase") }
        if let touch { return await touch(box, reason) }
        let isJoin = box.request == .join
        let found = isJoin ? made.key(for: box.bridge) : try? ConfirmChipKey.open(for: box.bridge, in: confirmKeys)
        guard let key = found else { return failed("falta a chave desta ponte") }
        let touch = HostTouch()
        let confirmed = await withTaskCancellationHandler {
            await touch.sign(box.text, with: key, reason: reason)
        } onCancel: {
            Task { await touch.cancel() }
        }
        return confirmed == .failed ? failed("o macOS não a abriu, ou não assinou") : confirmed
    }

    private func failed(_ why: String) -> HostConfirmed {
        says("a caixa do Touch ID falhou: \(why).")
        return .failed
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

    func sign(_ text: String, with key: ConfirmChipKey, reason: String) async -> HostConfirmed {
        guard !isCancelled else { return .refused }
        let asked = await ask(reason)
        guard !isCancelled else { return .refused }
        guard asked == nil else { return asked ?? .failed }
        return (try? key.sign(text, asking: context)).map(HostConfirmed.signed) ?? .failed
    }

    func cancel() {
        isCancelled = true
        context.invalidate()
    }

    private func ask(_ reason: String) async -> HostConfirmed? {
        guard let control = try? ConfirmChipKey.askingThePerson() else { return .failed }
        return await withCheckedContinuation { answer in
            context.evaluateAccessControl(control, operation: .useKeySign, localizedReason: reason) { isThere, error in
                answer.resume(returning: isThere ? nil : HostConfirmed(notThere: error))
            }
        }
    }
}

extension HostConfirmed {
    init(notThere error: (any Error)?) {
        switch (error as? LAError)?.code {
        case .userCancel, .systemCancel, .appCancel, .userFallback, .authenticationFailed: self = .refused
        default: self = .failed
        }
    }
}
