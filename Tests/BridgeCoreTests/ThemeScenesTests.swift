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

    @Test func everyAnimationStopsWithReducedMotion() throws {
        let files = try FileManager.default.contentsOfDirectory(at: Self.app, includingPropertiesForKeys: nil)
            .filter { $0.pathExtension == "swift" && $0.lastPathComponent != "StillMotion.swift" }
        var loose: [String] = []
        for file in files {
            let lines = try String(contentsOf: file, encoding: .utf8).components(separatedBy: .newlines)
            for (index, line) in lines.enumerated() {
                let free =
                    line.contains(".animation(") || line.contains(".contentTransition(.symbolEffect")
                    || line.contains("repeatForever")
                    || (line.contains(".symbolEffect(") && line.contains(".repeating") && !line.contains("!still"))
                if free { loose.append("\(file.lastPathComponent):\(index + 1)") }
            }
        }
        #expect(loose.isEmpty, "um movimento que o Movimento Reduzido não para: \(loose.sorted())")
    }
}
