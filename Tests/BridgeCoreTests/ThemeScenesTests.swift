import Foundation
import Testing

@Suite struct ThemeScenesTests {
    static let app = URL(filePath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        .appending(path: "Sources/KiwiBridge")

    func source(_ name: String) throws -> String {
        try String(contentsOf: Self.app.appending(path: name), encoding: .utf8)
    }

    @Test func theWindowAndTheMenuBarTakeTheThemeThroughTheSameModifier() throws {
        let scenes = try source("KiwiBridgeApp.swift")
        let menu = try #require(scenes.range(of: "MenuBarPanel()"))
        let afterMenu = scenes[menu.upperBound...].prefix(200)
        #expect(afterMenu.contains(".themed(demo: Self.demoColors)"), "o menu da barra devia passar pelo .themed")
        let root = try source("RootView.swift")
        #expect(root.contains("page.themed(demo: KiwiBridgeApp.demoColors)"), "a janela devia passar pelo .themed no body do RootView")
    }

    @Test func noOtherViewPaintsTheThemeAtItsRoot() throws {
        let files = try FileManager.default.contentsOfDirectory(at: Self.app, includingPropertiesForKeys: nil)
            .filter { $0.pathExtension == "swift" }
        var places: [String] = []
        for file in files {
            let text = try String(contentsOf: file, encoding: .utf8)
            if text.contains(".themed(demo:") { places.append(file.lastPathComponent) }
        }
        #expect(places.sorted() == ["KiwiBridgeApp.swift", "RootView.swift"])
    }

    @Test func everyTextStyleGoesThroughTheTextScale() throws {
        let styles = ["largeTitle", "title", "title2", "title3", "headline", "subheadline", "body", "callout", "footnote", "caption", "caption2"]
        let files = try FileManager.default.contentsOfDirectory(at: Self.app, includingPropertiesForKeys: nil)
            .filter { $0.pathExtension == "swift" && $0.lastPathComponent != "ScaledFont.swift" }
        var loose: [String] = []
        for file in files {
            let text = try String(contentsOf: file, encoding: .utf8)
            for style in styles where text.contains(".font(.\(style)") || text.contains(".font(Font.\(style)") {
                loose.append("\(file.lastPathComponent): .font(.\(style)")
            }
        }
        #expect(loose.isEmpty, "um texto fora do .scaledFont não cresce com o Tamanho do texto: \(loose.sorted())")
    }

    @Test func theThemeSearchDoesNotTakeTheFirstFocusButTakesTyping() throws {
        let card = try source("AppearanceCard.swift")
        #expect(card.contains(".focused($searching)"), "a busca devia estar ligada ao foco do cartão")
        #expect(card.contains(".defaultFocus($searching, false)"), "ao abrir os Ajustes, a busca não devia começar com o foco")
        #expect(!card.contains(".focusable(false)"), "o .focusable(false) impede de digitar na busca")
    }

    @Test func everyAnimationStopsWithReducedMotion() throws {
        let files = try FileManager.default.contentsOfDirectory(at: Self.app, includingPropertiesForKeys: nil)
            .filter { $0.pathExtension == "swift" && $0.lastPathComponent != "StillMotion.swift" }
        var loose: [String] = []
        for file in files {
            let text = try String(contentsOf: file, encoding: .utf8)
            loose += Self.motionOutsideReducedMotion(in: text).map { "\(file.lastPathComponent):\($0)" }
        }
        #expect(loose.isEmpty, "um movimento que o Movimento Reduzido não para: \(loose.sorted())")
    }

    @Test func theMotionGuardReadsAModifierSplitAcrossLines() {
        let split = """
            Image(systemName: "dot")
                .symbolEffect(
                    .pulse,
                    options: .repeating)
                .contentTransition(
                    .symbolEffect(.replace))
            Image(systemName: "dot")
                .symbolEffect(.pulse, options: .repeating, isActive: !still)
            """
        #expect(Self.motionOutsideReducedMotion(in: split) == [2, 5])
    }

    static func motionOutsideReducedMotion(in text: String) -> [Int] {
        var lines: [Int] = []
        for match in text.matches(of: /\.(animation|contentTransition|symbolEffect)\s*\(/) {
            var depth = 1
            var end = match.range.upperBound
            while depth > 0, end < text.endIndex {
                if text[end] == "(" { depth += 1 } else if text[end] == ")" { depth -= 1 }
                end = text.index(after: end)
            }
            let arguments = text[match.range.upperBound..<end].split(whereSeparator: \.isWhitespace).joined(separator: " ")
            let free: Bool
            switch match.output.1 {
            case "animation": free = true
            case "contentTransition": free = arguments.hasPrefix(".symbolEffect")
            default: free = arguments.contains(".repeating") && !arguments.contains("!still")
            }
            if free { lines.append(text[..<match.range.lowerBound].count(where: \.isNewline) + 1) }
        }
        for (index, line) in text.components(separatedBy: .newlines).enumerated() where line.contains("repeatForever") {
            lines.append(index + 1)
        }
        return lines.sorted()
    }
}
