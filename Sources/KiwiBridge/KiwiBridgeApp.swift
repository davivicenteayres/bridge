import AppKit
import BridgeCore
import SwiftUI

@main
struct KiwiBridgeApp: App {
    @NSApplicationDelegateAdaptor(AppLifecycle.self) private var lifecycle
    @State private var model = AppModel(demo: Self.isDemo, builds: Self.builds)
    @State private var gate = GateModel(demo: Self.isDemo, builds: Self.builds)

    @State private var host = Self.isDemo ? nil : HostModel.here()

    static let builds = BuildApprovals()

    static let isDemo = CommandLine.arguments.contains("--demo") || ProcessInfo.processInfo.environment["KIWIBRIDGE_DEMO"] == "1"

    static let demoColors: ThemeChoice? = isDemo ? ThemeChoice.demo(CommandLine.arguments) : nil

    static let firstOpen = FirstOpenAsked.from(CommandLine.arguments, demo: isDemo)

    static let leastWidth = 900.0
    static let leastHeight = 480.0

    static let wantsLeast = isDemo && CommandLine.arguments.contains("--demo-narrow")

    static let demoText = TextChoice.demo(CommandLine.arguments, book: Themed.sizes)

    init() {
        UserDefaults.standard.register(defaults: ["NSTreatUnknownArgumentsAsOpen": "NO"])
        NSApplication.shared.setActivationPolicy(.regular)
        if let theme = DemoTheme.from(CommandLine.arguments, demo: Self.isDemo) {
            NSApplication.shared.appearance = NSAppearance(named: theme == .dark ? .darkAqua : .aqua)
        } else if !Self.isDemo {
            NSApplication.shared.appearance = Self.appearance(ThemeChoice.read().mode)
        }
    }

    var body: some Scene {
        Window("Bridge", id: "main") {
            RootView()
                .frame(minWidth: Self.leastWidth, minHeight: Self.leastHeight)
                .buttonBorderShape(.capsule)
                .environment(model)
                .environment(gate)
                .environment(host)
                .task {
                    model.startPolling()
                    gate.start()
                    host?.start()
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

        MenuBarExtra {
            MenuBarPanel()
                .themed(demo: Self.demoColors)
                .buttonBorderShape(.capsule)
                .environment(model)
                .environment(gate)
                .environment(host)
                .task { model.startPolling() }
        } label: {
            MenuBarLabel(gate: gate) {
                if let icon = Self.menuBarIcon {
                    Image(nsImage: icon)
                } else {
                    Image(systemName: menuBarSymbol)
                }
            }
            .task {
                host?.account?.tellsHere = { [model] in model.homeComputer?.weAre($0) }
                host?.account?.tellsGone = { [model] in model.homeIsGone($0, name: $1, by: $2) }
                host?.account?.tellsJoined = { [model] in model.homeJoined($0) }
                host?.account?.tellGone()
                if host?.account == nil { model.homeComputer?.weAre(nil) }
                host?.start()
            }
            .task { await model.followHome() }
            .accessibilityLabel("Bridge")
        }
        .menuBarExtraStyle(.window)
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

struct MenuBarLabel<Content: View>: View {
    let gate: GateModel
    @ViewBuilder var content: Content
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        content
            .overlay(alignment: .topTrailing) {
                if gate.current != nil {
                    Circle().fill(.pink).frame(width: 6, height: 6).offset(x: 2, y: -1)
                }
            }
            .task { gate.start() }
            .onChange(of: gate.attention) {
                openWindow(id: "main")
                NSApp.activate()
            }
    }
}
