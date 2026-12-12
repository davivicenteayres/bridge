import AppKit
import SwiftUI

@main
struct KiwiBridgeApp: App {
    /// `--demo` (or KIWIBRIDGE_DEMO=1) shows fake data and never touches the Windows.
    @State private var model = AppModel(demo: Self.isDemo)
    /// Build requests (T356): live, the app is the gate; in the demo, fake requests.
    @State private var gate = GateModel(demo: Self.isDemo)

    static let isDemo = CommandLine.arguments.contains("--demo") || ProcessInfo.processInfo.environment["KIWIBRIDGE_DEMO"] == "1"

    init() {
        // AppKit takes a bare word on the command line (the `history` of `--section history`) for a
        // file to open, and then the window never shows.
        UserDefaults.standard.register(defaults: ["NSTreatUnknownArgumentsAsOpen": "NO"])
        // Run from `swift run` or a bare binary, the app would start as a background process.
        NSApplication.shared.setActivationPolicy(.regular)
    }

    var body: some Scene {
        Window("Kiwi Bridge", id: "main") {
            RootView()
                .environment(model)
                .environment(gate)
                .task {
                    model.startPolling()
                    gate.start()
                    // Demo only: `--demo-switch` plays a game mode switch on launch, to show the steps.
                    if model.isDemo, CommandLine.arguments.contains("--demo-switch") {
                        try? await Task.sleep(for: .seconds(1))
                        model.switchMode(to: .game(now: false))
                    }
                    // Demo only: `--demo-bring` clicks "Trazer pra cá" once the plan is on screen.
                    if model.isDemo, CommandLine.arguments.contains("--demo-bring") {
                        for _ in 0..<40 where model.plan.coming.isEmpty { try? await Task.sleep(for: .milliseconds(150)) }
                        model.bringHere()
                        // `--demo-send` then clicks "Mandar pro Windows" once everybody is here.
                        if CommandLine.arguments.contains("--demo-send") {
                            for _ in 0..<200 where model.crossing?.isRunning != false || model.isSwitching || model.mode != .game {
                                try? await Task.sleep(for: .milliseconds(150))
                            }
                            model.dismissCrossing()
                            model.sendToWindows()
                        }
                        // `--demo-cancel` presses "Cancelar" while the third one is on the bridge.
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
                .environment(model)
                .environment(gate)
                .task { model.startPolling() }
        } label: {
            MenuBarLabel(gate: gate) {
                if let icon = Self.menuBarIcon {
                    Image(nsImage: icon)
                } else {
                    Image(systemName: menuBarSymbol)
                }
            }
            .accessibilityLabel("Kiwi Bridge")
        }
        .menuBarExtraStyle(.window)
    }

    /// The bridge of the app icon (AD4, #495), as a template so it follows the menu bar's color.
    /// Only inside the .app (scripts/build-app.sh); `swift run` falls back to the SF Symbol.
    static let menuBarIcon: NSImage? = {
        guard let image = Bundle.main.image(forResource: "menubar") else { return nil }
        image.isTemplate = true
        image.size = NSSize(width: 18, height: 18)
        return image
    }()

    /// Without the bundled icon: the mode at a glance.
    private var menuBarSymbol: String {
        switch model.mode {
        case .code: "point.3.filled.connected.trianglepath.dotted"
        case .game: "gamecontroller"
        case .offline, .unknown, nil: "point.3.connected.trianglepath.dotted"
        }
    }
}

/// The menu bar icon. It lives as long as the app, even with the window closed, so it's the one that
/// starts the gate and brings the window back when a request comes in.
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

