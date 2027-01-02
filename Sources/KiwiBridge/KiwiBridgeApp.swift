import AppKit
import BridgeCore
import SwiftUI

@main
struct KiwiBridgeApp: App {
    @NSApplicationDelegateAdaptor(AppLifecycle.self) private var lifecycle
    @State private var model: AppModel

    @State private var host: HostModel?
    @State private var opensWithMac = OpensWithMac(Self.isDemo ? DemoLoginItem.asked : SystemLoginItem())

    static let isDemo = CommandLine.arguments.contains("--demo") || ProcessInfo.processInfo.environment["KIWIBRIDGE_DEMO"] == "1"

    static let demoColors: ThemeChoice? = isDemo ? ThemeChoice.demo(CommandLine.arguments) : nil

    static let firstOpen = FirstOpenAsked.from(CommandLine.arguments, demo: isDemo)

    static let leastWidth = 900.0
    static let leastHeight = 480.0

    @Environment(\.openWindow) private var openWindow

    static let wantsLeast = isDemo && CommandLine.arguments.contains("--demo-narrow")

    static let demoText = TextChoice.demo(CommandLine.arguments, book: Themed.sizes)

    private static func speaks() -> Language {
        if isDemo { return LanguageChoice.demo(CommandLine.arguments) }
        if let told = ProcessInfo.processInfo.environment[LanguageChoice.toldIn].flatMap(Language.init(rawValue:)) { return told }
        return LanguageChoice.atOpening(.standard, folder: LanguageChoice.folder).speaks()
    }

    init() {
        Language.speak(Self.speaks())
        Language.now.speaksForTheMac()
        let (model, host) = (AppModel(demo: Self.isDemo), Self.isDemo ? nil : HostModel.here())
        _model = State(initialValue: model)
        _host = State(initialValue: host)
        AppLifecycle.begins = { Self.begin(model, host) }
        if !Self.isDemo {
            AppLifecycle.goesOn = { (model.crossing?.isRunning == true || host?.isMoving == true, host?.answersOthers == true) }
        }
        UserDefaults.standard.register(defaults: ["NSTreatUnknownArgumentsAsOpen": "NO"])
        NSApplication.shared.setActivationPolicy(.regular)
        if !Self.isDemo { OldGate.clear() }
        if let theme = DemoTheme.from(CommandLine.arguments, demo: Self.isDemo) {
            NSApplication.shared.appearance = NSAppearance(named: theme == .dark ? .darkAqua : .aqua)
        } else if !Self.isDemo {
            NSApplication.shared.appearance = Self.appearance(ThemeChoice.read().mode)
        }
    }

    var body: some Scene {
        let _ = (AppLifecycle.opensTheWindow = { openWindow(id: "main") })
        Window("Bridge", id: "main") {
            RootView()
                .frame(minWidth: Self.leastWidth, minHeight: Self.leastHeight)
                .buttonBorderShape(.capsule)
                .environment(model)
                .environment(host)
                .environment(opensWithMac)
                .task {
                    if Self.wantsLeast, let window = NSApp.windows.first(where: { $0.title == "Bridge" }) {
                        window.setFrame(NSRect(origin: window.frame.origin, size: NSSize(width: Self.leastWidth, height: window.frame.height)), display: true)
                    }
                    if model.isDemo, CommandLine.arguments.contains("--demo-switch") {
                        try? await Task.sleep(for: .seconds(1))
                        model.switchMode(to: .game(now: false))
                    }
                    if model.isDemo, CommandLine.arguments.contains("--demo-bring") {
                        for _ in 0..<40 where model.plan.coming.isEmpty { try? await Task.sleep(for: .milliseconds(150)) }
                        for _ in 0..<40 where model.bringAsk == nil && model.crossing == nil {
                            model.bringHere()
                            try? await Task.sleep(for: .milliseconds(150))
                        }
                        if CommandLine.arguments.contains("--demo-send") {
                            for _ in 0..<200 where model.crossing?.isRunning != false || !model.busy.canSwitchMode || model.mode != .game {
                                try? await Task.sleep(for: .milliseconds(150))
                            }
                            model.dismissCrossing()
                            model.sendToWindows()
                        }
                        if CommandLine.arguments.contains("--demo-cancel") {
                            try? await Task.sleep(for: .seconds(9))
                            model.cancelCrossing()
                        }
                    }
                }
        }
        .defaultSize(width: 1120, height: 720)
        .windowToolbarStyle(.unified)
        .defaultLaunchBehavior(.suppressed)
        .restorationBehavior(.disabled)

        MenuBarExtra {
            MenuBarPanel()
                .modifier(Respoken())
                .themed(demo: Self.demoColors)
                .buttonBorderShape(.capsule)
                .environment(model)
                .environment(host)
        } label: {
            Group {
                if let icon = Self.menuBarIcon {
                    Image(nsImage: icon)
                } else {
                    Image(systemName: menuBarSymbol)
                }
            }
            .modifier(OpensTheWindow())
            .accessibilityLabel("Bridge")
        }
        .menuBarExtraStyle(.window)
    }

    private static func begin(_ model: AppModel, _ host: HostModel?) {
        model.startPolling()
        host?.account?.tellsHere = { model.homeComputer?.weAre($0) }
        host?.account?.tellsGone = { model.homeIsGone($0, name: $1, by: $2) }
        host?.account?.tellsJoined = { model.homeJoined($0) }
        if let account = host?.account, !isDemo {
            WaitingNotice.shared.begin()
            account.tellsWaiting = { WaitingNotice.shared.tell($0) }
            UseNotice.shared.opens = { host?.showsUse(of: $0) }
            host?.tellsUse = { UseNotice.shared.tell($0, $1, told: $2) }
        }
        host?.account?.tellGone()
        if host?.account == nil { model.homeComputer?.weAre(nil) }
        host?.start()
        Task { await model.followHome() }
    }

    static func appearance(_ mode: ThemeMode) -> NSAppearance? {
        switch mode {
        case .system: nil
        case .dark: NSAppearance(named: .darkAqua)
        case .light: NSAppearance(named: .aqua)
        }
    }

    static let menuBarIcon: NSImage? = {
        guard let image = Bundle.main.image(forResource: "menubar") else { return nil }
        image.isTemplate = true
        image.size = NSSize(width: 18, height: 18)
        return image
    }()

    private var menuBarSymbol: String {
        switch model.mode {
        case .code: "point.3.filled.connected.trianglepath.dotted"
        case .game: "pause.circle"
        case .offline, .unknown, nil: "point.3.connected.trianglepath.dotted"
        }
    }
}
