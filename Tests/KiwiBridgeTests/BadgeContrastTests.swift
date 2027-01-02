import AppKit
import BridgeCore
import SwiftUI
import Testing

@testable import KiwiBridge

@MainActor @Suite("O texto de cada selo lê-se, em todos os temas")
struct BadgeContrastTests {
    private static let least = 4.5
    private static let book = ThemeBook.load(
        URL(filePath: #filePath).deletingLastPathComponent().appending(path: "../../Resources/themes.json").standardizedFileURL)

    private struct Look {
        let name: String
        let palette: Palette
        let scheme: ColorScheme
        let card: Color
    }

    private static var looks: [Look] {
        let themed = book.themes.compactMap { theme in
            ThemeTones(theme).map {
                Look(name: theme.id, palette: Palette(tones: $0), scheme: theme.appearance == .dark ? .dark : .light, card: Color($0.card))
            }
        }
        return themed + [
            Look(name: "claro", palette: Palette(), scheme: .light, card: .white),
            Look(name: "escuro", palette: Palette(), scheme: .dark, card: Color(white: 0.1)),
        ]
    }

    private static func light(_ color: NSColor) -> Double {
        let parts = [color.redComponent, color.greenComponent, color.blueComponent].map {
            $0 <= 0.04045 ? $0 / 12.92 : pow(($0 + 0.055) / 1.055, 2.4)
        }
        return 0.2126 * parts[0] + 0.7152 * parts[1] + 0.0722 * parts[2]
    }

    private static func contrast(_ badge: some View, _ look: Look) throws -> Double {
        let renderer = ImageRenderer(
            content: badge.modifier(DefaultFont(scale: 1)).environment(\.palette, look.palette).environment(\.colorScheme, look.scheme)
                .background(look.card))
        renderer.scale = 2
        let image = NSBitmapImageRep(cgImage: try #require(renderer.cgImage))
        let middle = image.pixelsHigh / 2
        let rows = (middle - middle / 2)..<(middle + middle / 2)
        var seen: [Double: Int] = [:]
        for y in rows {
            for x in image.pixelsHigh / 2..<image.pixelsWide - image.pixelsHigh / 2 {
                let color = try #require(image.colorAt(x: x, y: y))
                seen[light(color), default: 0] += 1
            }
        }
        let ground = try #require(seen.max { $0.value < $1.value }?.key)
        let ratios = seen.filter { $0.value > 8 }.keys.map { (max($0, ground) + 0.05) / (min($0, ground) + 0.05) }
        return try #require(ratios.max())
    }

    @Test("o estado de um agente")
    func everyState() throws {
        let all: [BackgroundSession.Shown] = [.ready, .working, .waiting, .needsYou, .leftWaiting, .asleep, .stopped, .failed, .unknown]
        #expect(Self.looks.count > 10)
        for look in Self.looks {
            for shown in all {
                let ratio = try Self.contrast(SessionStateBadge(shown: shown), look)
                #expect(ratio >= Self.least, "\(shown) em \(look.name): \(ratio)")
            }
        }
    }

    @Test("quem está num terminal, e o que um preset liga ou desliga")
    func terminalAndPresets() throws {
        for look in Self.looks {
            let ratios = [
                try Self.contrast(InTerminalBadge(), look), try Self.contrast(PresetChip(text: "Skills", on: true), look),
                try Self.contrast(PresetChip(text: "Skills", on: false), look),
            ]
            #expect(ratios.allSatisfy { $0 >= Self.least }, "\(look.name): \(ratios)")
        }
    }
}
