import AppKit
import BridgeCore
import Darwin

@MainActor
final class AppLifecycle: NSObject, NSApplicationDelegate {
    private(set) static var openedBy: OpenedBy?
    static var begins: (() -> Void)?
    static var opensTheWindow: (() -> Void)?
    static var goesOn: (() -> (isMoving: Bool, answersOthers: Bool))?
    private static let toldTheOthers = "toldLeavingStopsAnswering"
    private static let waitsForTheWindow: Duration = .seconds(3)
    private var leaving = WhyItLeaves()
    private let marker = AppRunMarker()
    private var signalSources: [any DispatchSourceSignal] = []

    func applicationDidFinishLaunching(_ notification: Notification) {
        guard KiwiBridgeApp.isDemo || !AppPlace.goesAway(Bundle.main.bundleURL) else { return Self.asksToBeMoved() }
        let openedBy = OpenedBy.reading(NSAppleEventManager.shared().currentAppleEvent)
        Self.openedBy = openedBy
        if !KiwiBridgeApp.isDemo { BridgeLog.start(BridgeLog(file: LogFile())) }
        Self.begins?()
        if openedBy == .thePerson { Task { await Self.opensEvenWithoutTheIcon() } }
        guard !KiwiBridgeApp.isDemo else { return }
        let pid = ProcessInfo.processInfo.processIdentifier
        let version = BridgeVersion.ours
        BridgeLog.write(.info, .app, "a Bridge abriu (pid \(pid), versão \(version))\(openedBy == .theMac ? ", com o Mac e sem janela" : "")")
        if let previous = marker.opened(pid: pid) {
            BridgeLog.write(.error, .app, previous)
        }
        NSWorkspace.shared.notificationCenter.addObserver(
            forName: NSWorkspace.willPowerOffNotification, object: nil, queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated { self?.leaving.theSystemTurnsOff() }
        }
        signalSources = ExitSignals.watch()
    }

    private static func asksToBeMoved() {
        let alert = NSAlert()
        alert.messageText = "Arraste a Bridge para Aplicativos"
        alert.informativeText =
            "Aberta daqui, ela não consegue se atualizar nem abrir com o Mac. Arraste o ícone para a pasta Aplicativos e abra a Bridge de lá."
        alert.addButton(withTitle: "Fechar")
        NSApp.activate()
        alert.runModal()
        NSApp.terminate(nil)
    }

    private static func opensEvenWithoutTheIcon() async {
        try? await Task.sleep(for: waitsForTheWindow)
        guard !hasAWindow else { return }
        BridgeLog.write(.info, .app, "o ícone da barra não abriu a janela: a Bridge abre-a")
        opensTheWindow?()
    }

    private static var hasAWindow: Bool { NSApp.windows.contains { $0.canBecomeMain && ($0.isVisible || $0.isMiniaturized) } }

    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows: Bool) -> Bool {
        guard !Self.hasAWindow, let opens = Self.opensTheWindow else { return true }
        opens()
        sender.activate()
        return false
    }

    func applicationDidBecomeActive(_ notification: Notification) { leaving.goesOn() }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        let asker = Self.quitAsker()
        let isTheSystem = Self.isTheSystem(NSAppleEventManager.shared().currentAppleEvent)
        if isTheSystem { leaving.theSystemTurnsOff() }
        let byThePerson = !isTheSystem && asker.map(Self.isThePerson) != false
        let now = Self.goesOn?()
        let asks = Leaving.of(
            byThePerson: byThePerson, isMoving: now?.isMoving == true, answersOthers: now?.answersOthers == true,
            wasTold: UserDefaults.standard.bool(forKey: Self.toldTheOthers))
        guard Self.mayLeave(asks) else { return .terminateCancel }
        leaving.leaves(asker.map(Self.named) ?? "a pessoa saiu (menu da Bridge ou ⌘Q)", byThePerson: byThePerson)
        return .terminateNow
    }

    private static func mayLeave(_ leaving: Leaving) -> Bool {
        let alert = NSAlert()
        switch leaving {
        case .atOnce: return true
        case .asksAboutTheMove:
            alert.messageText = "Um agente está mudando de computador"
            alert.informativeText = "Se você sair agora, a mudança para no meio, e a Bridge só a resolve quando abrir de novo."
            alert.addButton(withTitle: "Esperar")
            alert.addButton(withTitle: "Sair mesmo assim")
            NSApp.activate()
            return alert.runModal() == .alertSecondButtonReturn
        case .tellsTheOthers:
            alert.messageText = "Os seus outros computadores deixam de ver este"
            alert.informativeText = "Eles voltam a vê-lo quando a Bridge abrir. Para continuar à vista, feche só a janela: a Bridge fica na barra de menus."
            alert.addButton(withTitle: "Sair")
            alert.addButton(withTitle: "Cancelar")
            NSApp.activate()
            guard alert.runModal() == .alertFirstButtonReturn else { return false }
            UserDefaults.standard.set(true, forKey: toldTheOthers)
            return true
        }
    }

    func applicationWillTerminate(_ notification: Notification) {
        guard BridgeLog.current != nil else { return }
        BridgeLog.write(.info, .app, "a Bridge fechou: \(leaving.why ?? "a pessoa saiu")")
        marker.closed()
    }

    static func isTheSystem(_ event: NSAppleEventDescriptor?) -> Bool {
        let why = event?.attributeDescriptor(forKeyword: AEKeyword(kAEQuitReason)) ?? event?.paramDescriptor(forKeyword: AEKeyword(kAEQuitReason))
        return [kAEShutDown, kAERestart, kAEReallyLogOut].map { OSType($0) }.contains(why?.enumCodeValue ?? 0)
    }

    private static func isThePerson(_ pid: Int32) -> Bool {
        NSRunningApplication(processIdentifier: pid)?.bundleIdentifier == "com.apple.dock"
    }

    private static func quitAsker() -> Int32? {
        let own = ProcessInfo.processInfo.processIdentifier
        guard let event = NSAppleEventManager.shared().currentAppleEvent,
            let pid = event.attributeDescriptor(forKeyword: keySenderPIDAttr)?.int32Value, pid > 0, pid != own
        else { return nil }
        return pid
    }

    private static func named(_ pid: Int32) -> String {
        let name = NSRunningApplication(processIdentifier: pid)?.localizedName ?? processName(pid) ?? "processo sem nome"
        return "um pedido de fechar (Apple Event) de \(name), pid \(pid)"
    }

    private static func processName(_ pid: Int32) -> String? {
        var buffer = [CChar](repeating: 0, count: 256)
        guard proc_name(pid, &buffer, UInt32(buffer.count)) > 0 else { return nil }
        return String(decoding: buffer.prefix { $0 != 0 }.map { UInt8(bitPattern: $0) }, as: UTF8.self)
    }
}
