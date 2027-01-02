import BridgeCore
import Foundation
import SwiftUI
import Testing

@testable import KiwiBridge

@MainActor @Suite("As letras dos botões coloridos leem-se")
struct FilledButtonTests {
    private func light(_ color: Color, _ scheme: ColorScheme) -> Double {
        var environment = EnvironmentValues()
        environment.colorScheme = scheme
        let parts = color.resolve(in: environment)
        func linear(_ part: Float) -> Double {
            part <= 0.04045 ? Double(part) / 12.92 : pow((Double(part) + 0.055) / 1.055, 2.4)
        }
        return 0.2126 * linear(parts.red) + 0.7152 * linear(parts.green) + 0.0722 * linear(parts.blue)
    }

    private func contrast(_ colors: FilledColors, _ scheme: ColorScheme) -> Double {
        let (one, other) = (light(colors.fill, scheme), light(colors.ink, scheme))
        return (max(one, other) + 0.05) / (min(one, other) + 0.05)
    }

    @Test("4,5:1 no visual da Bridge e em cada tema, no claro e no escuro")
    func everyButtonIsReadable() {
        let file = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .appending(path: "Resources/\(ThemeBook.fileName).json")
        let themes = ThemeBook.load(file).themes.compactMap(ThemeTones.init)
        #expect(themes.count > 3)
        for tone in FilledButton.Tone.allCases {
            for scheme in [ColorScheme.light, .dark] {
                #expect(contrast(FilledColors(tone, palette: Palette(), scheme: scheme), scheme) >= 4.5, "\(tone) \(scheme)")
            }
            for tones in themes {
                let scheme: ColorScheme = tones.side == .dark ? .dark : .light
                let found = contrast(FilledColors(tone, palette: Palette(tones: tones), scheme: scheme), scheme)
                #expect(found >= 4.5, "\(tone) \(tones.live) \(tones.alert) \(found)")
            }
        }
    }
}
