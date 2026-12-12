import AppKit
import SwiftUI

@main
struct KiwiBridgeApp: App {
    /// `--demo` (or KIWIBRIDGE_DEMO=1) shows fake data and never touches the Windows.
    @State private var model = AppModel(
        demo: CommandLine.arguments.contains("--demo") || ProcessInfo.processInfo.environment["KIWIBRIDGE_DEMO"] == "1")

    init() {
        // Run from `swift run` or a bare binary, the app would start as a background process.
        NSApplication.shared.setActivationPolicy(.regular)
    }

    var body: some Scene {
        Window("Kiwi Bridge", id: "main") {
            RootView()
                .environment(model)
                .task {
                    model.startPolling()
                    // Demo only: `--demo-switch` plays a game mode switch on launch, to show the steps.
                    if model.isDemo, CommandLine.arguments.contains("--demo-switch") {
                        try? await Task.sleep(for: .seconds(1))
                        model.switchMode(to: .game(now: false))
                    }
                }
        }
        .defaultSize(width: 1120, height: 720)
        .windowToolbarStyle(.unified)

        MenuBarExtra {
            MenuBarPanel()
                .environment(model)
                .task { model.startPolling() }
        } label: {
            Group {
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
