import CoreGraphics
import CoreText
import Foundation
import ImageIO
import Testing
import UniformTypeIdentifiers

@Suite(.serialized) struct PublicGuardTests {
    static let script = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        .appendingPathComponent("scripts/check-public.sh")
    static let words = "segredo-falso|10\\.9\\.8\\.|empresa-x"

    struct Repo {
        let dir: URL

        init() throws {
            dir = FileManager.default.temporaryDirectory.appendingPathComponent("public-guard-\(UUID().uuidString)")
            try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
            try git("init", "-q", "-b", "main")
            try git("config", "user.name", "dev")
            try git("config", "user.email", "dev@example.com")
            try write("README.md", "Kiwi Bridge\n")
            try commit("começo")
        }

        @discardableResult
        func git(_ arguments: String...) throws -> String {
            try run("/usr/bin/git", arguments, env: [:]).output
        }

        func write(_ name: String, _ text: String) throws {
            let url = dir.appendingPathComponent(name)
            try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
            try text.write(to: url, atomically: true, encoding: .utf8)
        }

        func commit(_ message: String, author: String = "dev <dev@example.com>") throws {
            try git("add", "-A")
            try git("commit", "-q", "--author", author, "-m", message)
        }

        func head() throws -> String {
            try git("rev-parse", "HEAD").trimmingCharacters(in: .whitespacesAndNewlines)
        }

        func check(_ arguments: [String] = [], words: String? = PublicGuardTests.words) throws -> (status: Int32, output: String) {
            var env: [String: String] = [:]
            if let words { env["PUBLIC_GUARD_PATTERNS"] = words }
            return try run("/bin/bash", [PublicGuardTests.script.path] + arguments, env: env)
        }

        func run(_ tool: String, _ arguments: [String], env: [String: String]) throws -> (status: Int32, output: String) {
            let process = Process()
            process.executableURL = URL(fileURLWithPath: tool)
            process.arguments = arguments
            process.currentDirectoryURL = dir
            process.environment = ["PATH": "/usr/bin:/bin:/usr/sbin:/sbin", "HOME": dir.path, "TMPDIR": NSTemporaryDirectory()]
                .merging(env) { $1 }
            let pipe = Pipe()
            process.standardOutput = pipe
            process.standardError = pipe
            try process.run()
            let data = pipe.fileHandleForReading.readDataToEndOfFile()
            process.waitUntilExit()
            return (process.terminationStatus, String(decoding: data, as: UTF8.self))
        }
    }

    @Test func refusesWithoutTheList() throws {
        let repo = try Repo()
        let result = try repo.check(words: nil)
        #expect(result.status == 2)
        #expect(result.output.contains("Nada foi conferido"))
        #expect(try repo.check(words: "").status == 2)
        #expect(try repo.check(words: "x|").status == 2)
    }

    @Test func cleanRepoPasses() throws {
        let repo = try Repo()
        let result = try repo.check()
        #expect(result.status == 0)
        #expect(result.output.contains("limpo"))
    }

    @Test func findsAWordInAFileWithoutPrintingIt() throws {
        let repo = try Repo()
        try repo.write("docs/notas.md", "linha um\nfala da Empresa-X aqui\n")
        try repo.commit("notas")
        let result = try repo.check()
        #expect(result.status == 1)
        #expect(result.output.contains("docs/notas.md:2"))
        #expect(!result.output.lowercased().contains("empresa-x"))
    }

    @Test func findsMessagesAuthorsAndLinesThatLaterLeft() throws {
        let repo = try Repo()
        let base = try repo.head()
        try repo.write("a.txt", "ok\nservidor 10.9.8.7\n")
        try repo.commit("adiciona a")
        try repo.write("a.txt", "ok\n")
        try repo.commit("tira o segredo-falso")
        try repo.write("b.txt", "ok\n")
        try repo.commit("b", author: "empresa-x <dev@example.com>")
        let result = try repo.check([base, "HEAD"])
        #expect(result.status == 1)
        #expect(result.output.contains("a.txt:2"))
        #expect(result.output.contains("mensagem do commit"))
        #expect(result.output.contains("autor do commit"))
        #expect(!result.output.contains("10.9.8"))
        #expect(try repo.check().status == 0)
    }

    @Test func masksAFileName() throws {
        let repo = try Repo()
        try repo.write("segredo-falso/x.txt", "ok\n")
        try repo.commit("x")
        let result = try repo.check()
        #expect(result.status == 1)
        #expect(result.output.contains("nome de arquivo: *************/x.txt"))
    }

    @Test func readsTheTextInAnImage() throws {
        let repo = try Repo()
        try Self.png(text: "Windows 10.9.8.4", to: repo.dir.appendingPathComponent("docs/tela.png"))
        try Self.png(text: "Kiwi Bridge", to: repo.dir.appendingPathComponent("docs/limpa.png"))
        try repo.commit("prints")
        let result = try repo.check()
        #expect(result.status == 1)
        #expect(result.output.contains("docs/tela.png (no texto da imagem)"))
        #expect(!result.output.contains("docs/limpa.png"))
    }

    @Test func masksAPathThatHasTheWord() throws {
        let repo = try Repo()
        let base = try repo.head()
        try repo.write("docs/empresa-x-notas.md", "ok\nsegredo-falso aqui\n")
        try repo.commit("notas")
        let result = try repo.check([base, "HEAD"])
        #expect(result.status == 1)
        #expect(result.output.contains("docs/***************.**:2"))
        #expect(result.output.contains(": docs/***************.**:2"))
        #expect(!result.output.lowercased().contains("empresa-x"))
    }

    @Test func findsALineThatStartsWithPlusPlus() throws {
        let repo = try Repo()
        let base = try repo.head()
        try repo.write("a.txt", "ok\n++ segredo-falso\n")
        try repo.commit("a")
        try repo.write("a.txt", "ok\n")
        try repo.commit("a de novo")
        #expect(try repo.check().status == 0)
        let result = try repo.check([base, "HEAD"])
        #expect(result.status == 1)
        #expect(result.output.contains("a.txt:2"))
    }

    @Test func findsAnImageThatOnlyPassedThroughAMiddleCommit() throws {
        let repo = try Repo()
        let base = try repo.head()
        try Self.png(text: "Windows 10.9.8.4", to: repo.dir.appendingPathComponent("tela"))
        try repo.commit("print sem extensão")
        try repo.git("rm", "-q", "tela")
        try repo.commit("tira o print")
        #expect(try repo.check().status == 0)
        let result = try repo.check([base, "HEAD"])
        #expect(result.status == 1)
        #expect(result.output.contains("tela (no texto da imagem)"))
    }

    @Test func findsWhatOnlyTheMergeCommitWrote() throws {
        let repo = try Repo()
        let base = try repo.head()
        try repo.git("checkout", "-q", "-b", "side")
        try repo.write("s.txt", "lado\n")
        try repo.commit("lado")
        try repo.git("checkout", "-q", "main")
        try repo.write("m.txt", "main\n")
        try repo.commit("main")
        try repo.git("merge", "-q", "--no-commit", "side")
        try repo.write("evil.txt", "segredo-falso\n")
        try repo.commit("merge")
        try repo.git("rm", "-q", "evil.txt")
        try repo.commit("tira")
        #expect(try repo.check().status == 0)
        let result = try repo.check([base, "HEAD"])
        #expect(result.status == 1)
        #expect(result.output.contains("evil.txt:1"))
    }

    @Test func checksTheWholeRepoFromASubfolder() throws {
        let repo = try Repo()
        try repo.write("docs/a.md", "segredo-falso\n")
        try repo.write("src/b.swift", "let x = 1\n")
        try repo.commit("dois")
        let process = Process()
        process.executableURL = URL(fileURLWithPath: "/bin/bash")
        process.arguments = [Self.script.path]
        process.currentDirectoryURL = repo.dir.appendingPathComponent("src")
        process.environment = ["PATH": "/usr/bin:/bin:/usr/sbin:/sbin", "HOME": repo.dir.path, "PUBLIC_GUARD_PATTERNS": Self.words]
        let pipe = Pipe()
        process.standardOutput = pipe
        process.standardError = pipe
        try process.run()
        let output = String(decoding: pipe.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
        process.waitUntilExit()
        #expect(process.terminationStatus == 1)
        #expect(output.contains("docs/a.md:1"))
    }

    static func png(text: String, to url: URL) throws {
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        let width = 900
        let height = 160
        let context = try #require(
            CGContext(
                data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0,
                space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
        context.setFillColor(CGColor(red: 1, green: 1, blue: 1, alpha: 1))
        context.fill(CGRect(x: 0, y: 0, width: width, height: height))
        let string = try #require(CFAttributedStringCreateMutable(nil, 0))
        CFAttributedStringReplaceString(string, CFRange(location: 0, length: 0), text as CFString)
        let all = CFRange(location: 0, length: CFAttributedStringGetLength(string))
        CFAttributedStringSetAttribute(string, all, kCTFontAttributeName, CTFontCreateWithName("Helvetica" as CFString, 56, nil))
        CFAttributedStringSetAttribute(string, all, kCTForegroundColorAttributeName, CGColor(red: 0, green: 0, blue: 0, alpha: 1))
        let line = CTLineCreateWithAttributedString(string)
        context.textPosition = CGPoint(x: 30, y: 55)
        CTLineDraw(line, context)
        let image = try #require(context.makeImage())
        let destination = try #require(CGImageDestinationCreateWithURL(url as CFURL, UTType.png.identifier as CFString, 1, nil))
        CGImageDestinationAddImage(destination, image, nil)
        #expect(CGImageDestinationFinalize(destination))
    }
}
