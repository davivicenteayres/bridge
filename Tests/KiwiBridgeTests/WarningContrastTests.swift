import BridgeCore
import Foundation
import SwiftUI
import Testing

@testable import KiwiBridge

@MainActor @Suite("O texto de aviso lê-se")
struct WarningContrastTests {
    private func light(_ red: Double, _ green: Double, _ blue: Double) -> Double {
        func linear(_ part: Double) -> Double { part <= 0.04045 ? part / 12.92 : pow((part + 0.055) / 1.055, 2.4) }
        return 0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
    }

    private func light(_ color: ThemeRGBA, tinted tint: ThemeRGBA, _ share: Double) -> Double {
        light(
            tint.red * share + color.red * (1 - share), tint.green * share + color.green * (1 - share),
            tint.blue * share + color.blue * (1 - share))
    }

    private func contrast(_ one: Double, _ other: Double) -> Double { (max(one, other) + 0.05) / (min(one, other) + 0.05) }

    private func warning(_ palette: Palette, _ scheme: ColorScheme) -> Double {
        var environment = EnvironmentValues()
        environment.colorScheme = scheme
        environment.palette = palette
        let color = Tone(name: .decideText).resolve(in: environment).resolve(in: environment)
        return light(Double(color.red), Double(color.green), Double(color.blue))
    }

    private func seen(_ name: Tone.Name, _ palette: Palette, _ scheme: ColorScheme) -> ThemeRGBA {
        var environment = EnvironmentValues()
        environment.colorScheme = scheme
        environment.palette = palette
        let color = Tone(name: name).resolve(in: environment).resolve(in: environment)
        return ThemeRGBA(red: Double(color.red), green: Double(color.green), blue: Double(color.blue), alpha: 1)
    }

    @Test("Os selos verdes, laranjas e vermelhos: 4,5:1 no visual da Bridge e em cada tema")
    func everyBadgeIsReadable() {
        let file = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .appending(path: "Resources/\(ThemeBook.fileName).json")
        let pairs: [(Tone.Name, Tone.Name)] = [(.liveText, .live), (.decideText, .decide), (.alertText, .alert)]
        let plain = [(ColorScheme.light, 1.0), (.dark, 0.165)].map { (Palette(), $0.0, ThemeRGBA(red: $0.1, green: $0.1, blue: $0.1, alpha: 1)) }
        let themed = ThemeBook.load(file).themes.compactMap(ThemeTones.init)
            .map { (Palette(tones: $0), $0.side == .dark ? ColorScheme.dark : .light, $0.card) }
        #expect(themed.count > 3)
        for (palette, scheme, card) in plain + themed {
            for (text, tint) in pairs {
                let word = seen(text, palette, scheme)
                let found = contrast(light(word.red, word.green, word.blue), light(card, tinted: seen(tint, palette, scheme), 0.15))
                #expect((found * 100).rounded() >= 450, "\(text) \(scheme) \(card) \(found)")
            }
        }
    }

    @Test("4,5:1 no fundo de cada tema e nas folhas do sistema")
    func everyThemeIsReadable() {
        let file = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .appending(path: "Resources/\(ThemeBook.fileName).json")
        let themes = ThemeBook.load(file).themes.compactMap(ThemeTones.init)
        #expect(themes.count > 3)
        let sheets: [(ThemeSide, [Double])] = [
            (.light, [light(1, 1, 1), light(0.925, 0.925, 0.925)]), (.dark, [light(0.12, 0.12, 0.12), light(0.2, 0.2, 0.2)]),
        ]
        for (side, behind) in sheets {
            let scheme: ColorScheme = side == .dark ? .dark : .light
            for back in behind { #expect(contrast(warning(Palette(), scheme), back) >= 4.5) }
            for tones in themes where tones.side == side {
                let text = warning(Palette(tones: tones), scheme)
                for back in behind + [tones.bg, tones.card].map({ light($0.red, $0.green, $0.blue) }) {
                    #expect(contrast(text, back) >= 4.5, "\(side) \(tones.decideText) \(contrast(text, back))")
                }
                for back in [tones.bg, tones.card] {
                    let pill = light(back, tinted: tones.decide, 0.15)
                    #expect(contrast(text, pill) >= 4.5, "\(side) \(tones.decideText) \(contrast(text, pill))")
                }
            }
        }
    }
}
