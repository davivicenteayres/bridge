import BridgeCore
import ServiceManagement

enum LoginItemState: Equatable { case off, on, waitsForThePerson }

@MainActor
protocol LoginItem {
    var state: LoginItemState { get }
    func register() throws
    func unregister() throws
}

struct SystemLoginItem: LoginItem {
    var state: LoginItemState {
        switch SMAppService.mainApp.status {
        case .enabled: .on
        case .requiresApproval: .waitsForThePerson
        case .notRegistered, .notFound: .off
        @unknown default: .off
        }
    }

    func register() throws { try SMAppService.mainApp.register() }

    func unregister() throws { try SMAppService.mainApp.unregister() }
}

@MainActor
@Observable
final class OpensWithMac {
    private(set) var state: LoginItemState
    private(set) var hasFailed = false
    private let item: (any LoginItem)?

    init(_ item: (any LoginItem)?) {
        self.item = item
        state = item?.state ?? .off
    }

    var isOn: Bool { state != .off }

    func read() {
        guard let item else { return }
        state = item.state
    }

    func set(_ on: Bool) {
        guard let item else { return state = on ? .on : .off }
        do {
            if on { try item.register() } else { try item.unregister() }
        } catch {
            BridgeLog.write(.error, .app, "abrir com o Mac: não deu para \(on ? "ligar" : "desligar"): \(error.localizedDescription)")
        }
        read()
        hasFailed = isOn != on
    }
}
