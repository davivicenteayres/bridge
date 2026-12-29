import Foundation
import Testing

@Suite struct ScreenWordsTests {
    @Test func noScreenSaysSessionOrGame() throws {
        let root = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        var read = 0
        var said: [String] = []
        for folder in ["Sources", "Resources"] {
            let files = try #require(FileManager.default.enumerator(at: root.appending(path: folder), includingPropertiesForKeys: nil))
            for case let file as URL in files where ["swift", "json", "plist", "strings"].contains(file.pathExtension) {
                read += 1
                let text = try String(contentsOf: file, encoding: .utf8)
                let wrong = "sess(ão|ões)|nenhumo|agentes? inválidas?|modo (jogo|código)|\\bjog(o|os|a|ar|ando)\\b|gamecontroller"
                if text.range(of: wrong, options: [.regularExpression, .caseInsensitive]) != nil { said.append(file.lastPathComponent) }
            }
        }
        #expect(read > 80)
        #expect(said.isEmpty, "\(said)")
    }
}
