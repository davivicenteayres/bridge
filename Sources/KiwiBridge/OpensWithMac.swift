import AppKit
import BridgeCore
import ServiceManagement
import SwiftUI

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
final class DemoLoginItem: LoginItem {
    static var asked: DemoLoginItem? { CommandLine.arguments.contains("hubOpens") ? DemoLoginItem() : nil }

    private(set) var state = LoginItemState.off

    func register() { state = .on }

    func unregister() { state = .off }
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
    var mayAsk: Bool { item != nil }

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

    func turnOff() -> [String] {
        read()
        guard mayAsk, isOn else { return [] }
        set(false)
        return hasFailed ? [Words.EraseTold.stillOpens] : []
    }
}

enum OpenedBy {
    case thePerson, theMac

    static func reading(_ event: NSAppleEventDescriptor?) -> Self {
        let why = event?.paramDescriptor(forKeyword: AEKeyword(keyAEPropData))
        return why?.enumCodeValue == OSType(keyAELaunchedAsLogInItem) ? .theMac : .thePerson
    }
}

struct OpensTheWindow: ViewModifier {
    @Environment(\.openWindow) private var openWindow
    @State private var isDone = false

    func body(content: Content) -> some View {
        content.task {
            guard !isDone else { return }
            while AppLifecycle.openedBy == nil {
                guard (try? await Task.sleep(for: .milliseconds(20))) != nil else { return }
            }
            isDone = true
            guard AppLifecycle.openedBy == .thePerson else { return }
            openWindow(id: "main")
        }
    }
}
