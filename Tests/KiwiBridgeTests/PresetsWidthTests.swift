import AppKit
import BridgeCore
import SwiftUI
import Testing

@testable import KiwiBridge

@MainActor @Suite("Presets na janela mínima", .serialized)
struct PresetsWidthTests {
    nonisolated static let room = 836.0

    func laidOut(scale: Double, width: Double) async throws -> NSView {
        let model = AppModel(demo: true)
        let page = PresetsView(model: model)
            .environment(model)
            .environment(\.textScale, scale)
            .modifier(DefaultFont(scale: scale))
            .frame(width: width)
        let host = NSHostingView(rootView: page)
        host.frame = NSRect(x: 0, y: 0, width: width, height: 1800)
        host.layoutSubtreeIfNeeded()
        model.presetEditor.refresh(try model.service.presetStore.load())
        for _ in 0..<10 {
            try await Task.sleep(for: .milliseconds(20))
            host.layoutSubtreeIfNeeded()
        }
        return host
    }

    func controls(in view: NSView) -> [NSView] {
        view.subviews.flatMap { ($0 is NSControl ? [$0] : []) + controls(in: $0) }
    }

    @Test("nenhum controle sai da janela", arguments: [1, 1.5], [room, 960])
    func nothingLeavesTheWindow(scale: Double, width: Double) async throws {
        let page = try await laidOut(scale: scale, width: width)
        let found = controls(in: page)
        #expect(Self.room == KiwiBridgeApp.leastWidth - 64)
        #expect(found.count >= 8)
        for control in found {
            let frame = control.convert(control.bounds, to: page)
            #expect(frame.minX >= 0 && frame.maxX <= width, "\(type(of: control)) em \(frame)")
        }
    }
}
