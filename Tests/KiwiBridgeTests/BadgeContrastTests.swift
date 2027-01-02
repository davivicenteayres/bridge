import AppKit
import BridgeCore
import SwiftUI
import Testing

@testable import KiwiBridge

@MainActor @Suite("O texto lê-se em todos os temas: selos, texto secundário e botões")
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

    private static func light(_ pixel: UInt32) -> Double {
        let parts = [pixel & 255, pixel >> 8 & 255, pixel >> 16 & 255].map {
            let part = Double($0) / 255
            return part <= 0.04045 ? part / 12.92 : pow((part + 0.055) / 1.055, 2.4)
        }
        return 0.2126 * parts[0] + 0.7152 * parts[1] + 0.0722 * parts[2]
    }

    private static func contrast(_ badge: some View, _ look: Look) throws -> Double {
        let renderer = ImageRenderer(
            content: badge.modifier(DefaultFont(scale: 1)).environment(\.palette, look.palette).environment(\.colorScheme, look.scheme)
                .background(look.card))
        renderer.scale = 2
        let image = try #require(renderer.cgImage)
        let (wide, high) = (image.width, image.height)
        var pixels = [UInt32](repeating: 0, count: wide * high)
        try pixels.withUnsafeMutableBytes { bytes in
            let canvas = CGContext(
                data: bytes.baseAddress, width: wide, height: high, bitsPerComponent: 8, bytesPerRow: wide * 4,
                space: try #require(CGColorSpace(name: CGColorSpace.sRGB)), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
            try #require(canvas).draw(image, in: CGRect(x: 0, y: 0, width: wide, height: high))
        }
        var seen: [UInt32: Int] = [:]
        for y in high / 4..<high * 3 / 4 {
            for x in high / 2..<wide - high / 2 { seen[pixels[y * wide + x], default: 0] += 1 }
        }
        let ground = light(try #require(seen.max { $0.value < $1.value }?.key))
        let ratios = seen.filter { $0.value > 8 }.keys.map { (max(light($0), ground) + 0.05) / (min(light($0), ground) + 0.05) }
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

    @Test("o texto secundário, no cartão e no fundo da página, e ainda mais claro do que o principal")
    func secondary() throws {
        for look in Self.looks {
            let words = Text(verbatim: "Explorer").scaledFont(.callout).padding(20)
            let (quiet, main) = (try Self.contrast(words.foregroundStyle(.quietText), look), try Self.contrast(words.foregroundStyle(.primary), look))
            let page = try Self.contrast(words.foregroundStyle(.pageText), look)
            let direct = try Self.contrast(Text(verbatim: "Explorer").foregroundStyle(.quietText).padding(20), look)
            #expect(min(quiet, page, direct) >= Self.least && quiet < main, "\(look.name): \(quiet), \(page), \(direct), \(main)")
        }
    }

    @Test("os botões de cada cor")
    func filledButtons() throws {
        for look in Self.looks {
            for tone in FilledButton.Tone.allCases {
                let ratio = try Self.contrast(Button("Continuar") {}.buttonStyle(.filled(tone)), look)
                #expect(ratio >= Self.least, "\(tone) em \(look.name): \(ratio)")
            }
        }
    }

    @Test("nenhum texto do app usa os cinzentos do sistema, que não chegam ao mínimo")
    func noSystemGrey() throws {
        let sources = URL(filePath: #filePath).deletingLastPathComponent().appending(path: "../../Sources/KiwiBridge").standardizedFileURL
        let files = try FileManager.default.contentsOfDirectory(at: sources, includingPropertiesForKeys: nil).filter { $0.pathExtension == "swift" }
        #expect(files.count > 40)
        for file in files {
            for line in try String(contentsOf: file, encoding: .utf8).split(separator: "\n") where !line.contains(#"systemName: "circle""#) {
                let usesIt = line.contains(#/foregroundStyle\(\.(secondary|tertiary)|AnyShapeStyle\(\.(secondary|tertiary)\)|buttonStyle\(\.glassProminent/#)
                #expect(!usesIt, "\(file.lastPathComponent): \(line)")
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
