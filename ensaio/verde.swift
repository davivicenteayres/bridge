import AppKit
import SwiftUI

func hex(_ h: Int) -> Color { Color(.sRGB, red: Double(h >> 16 & 255) / 255, green: Double(h >> 8 & 255) / 255, blue: Double(h & 255) / 255) }

struct Grid1: View {
    let tints: [(String, Color)] = [
        ("sistema", .green), ("1c8535", hex(0x1C8535)), ("canais 1f9a55", hex(0x1F9A55)), ("30d158", hex(0x30D158)), ("vermelho", .red),
        ("laranja", .orange),
    ]
    let inks: [(String, Color?)] = [("sem tinta", nil), ("branco", .white), ("escuro", hex(0x07140A))]
    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            ForEach(tints, id: \.0) { tint in
                HStack(spacing: 14) {
                    Text(tint.0).frame(width: 110, alignment: .leading)
                    ForEach(inks, id: \.0) { ink in
                        button(ink).buttonStyle(.glassProminent).tint(tint.1)
                    }
                    button(inks[1]).buttonStyle(.glassProminent).tint(tint.1).disabled(true)
                    button(inks[1]).buttonStyle(.glassProminent).tint(tint.1).controlSize(.extraLarge)
                }
            }
        }
        .padding(24).frame(width: 760, height: 380, alignment: .topLeading)
    }
    @ViewBuilder func button(_ ink: (String, Color?)) -> some View {
        Button {} label: { if let color = ink.1 { Text("Juntar " + ink.0).foregroundStyle(color) } else { Text("Juntar " + ink.0) } }
    }
}

@MainActor final class Keeper: NSObject, NSApplicationDelegate {
    var window: NSWindow?
    func applicationDidFinishLaunching(_: Notification) {
        let window = NSWindow(contentRect: NSRect(x: 40, y: 200, width: 760, height: 380), styleMask: [.titled], backing: .buffered, defer: false)
        window.contentView = NSHostingView(rootView: Grid1())
        window.appearance = NSAppearance(named: CommandLine.arguments.contains("escuro") ? .darkAqua : .aqua)
        window.makeKeyAndOrderFront(nil)
        NSApp.activate()
        self.window = window
    }
}
let keeper = MainActor.assumeIsolated { Keeper() }
NSApplication.shared.setActivationPolicy(.regular)
NSApplication.shared.delegate = keeper
NSApplication.shared.run()
