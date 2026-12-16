import AppKit
import BridgeCore
import Darwin

@MainActor
final class AppLifecycle: NSObject, NSApplicationDelegate {
    private var reason: String?
    private let marker = AppRunMarker()
    private var signalSources: [any DispatchSourceSignal] = []

    func applicationDidFinishLaunching(_ notification: Notification) {
        guard !KiwiBridgeApp.isDemo else { return }
        BridgeLog.start(BridgeLog(file: LogFile()))
        let pid = ProcessInfo.processInfo.processIdentifier
        let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "dev"
        BridgeLog.write(.info, .app, "a Bridge abriu (pid \(pid), versão \(version))")
        if let previous = marker.opened(pid: pid) {
            BridgeLog.write(.error, .app, previous)
        }
        NSWorkspace.shared.notificationCenter.addObserver(
            forName: NSWorkspace.willPowerOffNotification, object: nil, queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated { self?.reason = "o sistema (o Mac vai desligar, reiniciar ou sair da sessão)" }
        }
        watchSignals()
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

    private func watchSignals() {
        for number in [SIGTERM, SIGINT, SIGHUP] {
            signal(number, SIG_IGN)
            let source = DispatchSource.makeSignalSource(signal: number, queue: .global())
            source.setEventHandler { Self.caught(number) }
            source.resume()
            signalSources.append(source)
        }
    }

    nonisolated private static func caught(_ number: Int32) {
        let name =
            switch number {
            case SIGTERM: "SIGTERM"
            case SIGINT: "SIGINT"
            case SIGHUP: "SIGHUP"
            default: "sinal \(number)"
            }
        BridgeLog.write(.error, .app, "a Bridge recebeu \(name) e fecha agora")
        AppRunMarker().closing("sinal \(name), vindo de fora (um kill, por exemplo)")
        signal(number, SIG_DFL)
        raise(number)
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
