import AppKit
import SwiftUI
import Testing

@testable import KiwiBridge

@MainActor struct GrowingButtonTests {
    private func size(_ scale: Double, _ button: some View) -> CGSize {
        NSHostingView(rootView: button.environment(\.textScale, scale)).fittingSize
    }

    @Test("os botões crescem com o tamanho do texto")
    func buttonsGrowWithTheText() {
        let button = GrowingButton("Trocar de conta") {}
        for (normal, largest) in [
            (size(1, button.buttonStyle(.bordered)), size(1.45, button.buttonStyle(.bordered))),
            (size(1, button.buttonStyle(.borderedProminent)), size(1.45, button.buttonStyle(.borderedProminent))),
            (size(1, button.buttonStyle(.glassProminent)), size(1.45, button.buttonStyle(.glassProminent))),
        ] {
            #expect(largest.width > normal.width * 1.2, "\(normal) \(largest)")
        }
    }
}
