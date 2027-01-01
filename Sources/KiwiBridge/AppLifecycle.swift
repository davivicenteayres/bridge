import AppKit
import BridgeCore
import Darwin

@MainActor
final class AppLifecycle: NSObject, NSApplicationDelegate {
    static var begins: (() -> Void)?
    private static let waitsForTheWindow: Duration = .seconds(3)
    private var reason: String?
    private let marker = AppRunMarker()
    private var signalSources: [any DispatchSourceSignal] = []

    func applicationDidFinishLaunching(_ notification: Notification) {
        Self.begins?()
        if OpenedBy.reading(NSAppleEventManager.shared().currentAppleEvent) == .thePerson { Task { await Self.opensEvenWithoutTheIcon() } }
        guard !KiwiBridgeApp.isDemo else { return }
        BridgeLog.start(BridgeLog(file: LogFile()))
        let pid = ProcessInfo.processInfo.processIdentifier
        let version = BridgeVersion.ours
        BridgeLog.write(.info, .app, "a Bridge abriu (pid \(pid), versão \(version))")
        if let previous = marker.opened(pid: pid) {
            BridgeLog.write(.error, .app, previous)
        }
        NSWorkspace.shared.notificationCenter.addObserver(
            forName: NSWorkspace.willPowerOffNotification, object: nil, queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated { self?.reason = "o sistema (o Mac vai desligar, reiniciar ou encerrar a conta)" }
        }
        signalSources = ExitSignals.watch()
    }

    private static func opensEvenWithoutTheIcon() async {
        try? await Task.sleep(for: waitsForTheWindow)
        guard !NSApp.windows.contains(where: { $0.canBecomeMain && ($0.isVisible || $0.isMiniaturized) }) else { return }
        BridgeLog.write(.info, .app, "o ícone da barra não abriu a janela: a Bridge pede-a ao macOS")
        _ = try? await NSWorkspace.shared.openApplication(at: Bundle.main.bundleURL, configuration: .init())
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        if reason == nil { reason = Self.quitRequester() }
        return .terminateNow
    }

    func applicationWillTerminate(_ notification: Notification) {
        guard BridgeLog.current != nil else { return }
        BridgeLog.write(.info, .app, "a Bridge fechou: \(reason ?? "a pessoa saiu")")
        marker.closed()
    }

    private static func quitRequester() -> String {
        let own = ProcessInfo.processInfo.processIdentifier
        guard let event = NSAppleEventManager.shared().currentAppleEvent,
            let pid = event.attributeDescriptor(forKeyword: keySenderPIDAttr)?.int32Value, pid > 0, pid != own
        else { return "a pessoa saiu (menu da Bridge ou ⌘Q)" }
        let name = NSRunningApplication(processIdentifier: pid)?.localizedName ?? processName(pid) ?? "processo sem nome"
        return "um pedido de fechar (Apple Event) de \(name), pid \(pid)"
    }

    private static func processName(_ pid: Int32) -> String? {
        var buffer = [CChar](repeating: 0, count: 256)
        guard proc_name(pid, &buffer, UInt32(buffer.count)) > 0 else { return nil }
        return String(decoding: buffer.prefix { $0 != 0 }.map { UInt8(bitPattern: $0) }, as: UTF8.self)
    }
}
