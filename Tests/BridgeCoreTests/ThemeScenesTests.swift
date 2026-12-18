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
}
