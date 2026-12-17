import Foundation
import Testing

struct ConflictMarkersCheckTests {
    static let script = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        .appendingPathComponent("scripts/check-conflict-markers.sh")

    static let open = String(repeating: "<", count: 7)
    static let close = String(repeating: ">", count: 7)

    func run(_ files: [String: String], repo: Bool = true) async throws -> (status: Int32, output: String) {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("conflict-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: root) }
        let scripts = root.appendingPathComponent("scripts")
        try FileManager.default.createDirectory(at: scripts, withIntermediateDirectories: true)
        try FileManager.default.copyItem(at: Self.script, to: scripts.appendingPathComponent("check-conflict-markers.sh"))
        for (path, text) in files {
            let file = root.appendingPathComponent(path)
            try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
            try text.write(to: file, atomically: true, encoding: .utf8)
        }
        if repo {
            _ = try await TestProcess.run("/usr/bin/git", ["init", "-q"], in: root.path)
            _ = try await TestProcess.run("/usr/bin/git", ["add", "-A"], in: root.path)
        }
        let r = try await TestProcess.run(
            "/bin/bash", [scripts.appendingPathComponent("check-conflict-markers.sh").path], errorsIntoOut: true)
        return (r.status, r.out)
    }

    @Test func aLeftoverMergeIsRefusedWithWhereItIs() async throws {
        let doc = "# Mapa\n\(Self.open) HEAD\n- roles.rs\n=======\n\(Self.close) origin/main\n- sessions/\n"
        let result = try await run(["docs/codigo.md": doc, "tauri/core/src/lib.rs": "mod roles;\n"])
        #expect(result.status == 1)
        #expect(result.output.contains("docs/codigo.md:2:\(Self.open) HEAD"))
        #expect(result.output.contains("docs/codigo.md:5:\(Self.close) origin/main"))
        #expect(!result.output.contains("lib.rs"))
    }

    @Test func oneMarkerAloneIsEnough() async throws {
        #expect(try await run(["a.swift": "let a = 1\n\(Self.close) theirs\n"]).status == 1)
    }

    @Test func aCleanRepoPasses() async throws {
        let result = try await run(["a.swift": "let a = 1\n"])
        #expect(result.status == 0)
    }

    @Test func aGitErrorIsNotAPass() async throws {
        let result = try await run(["a.swift": "let a = 1\n"], repo: false)
        #expect(result.status == 2)
        #expect(result.output.contains("o git grep falhou"))
    }

    @Test func aBinaryFileIsSkipped() async throws {
        let result = try await run(["image.png": "\u{0}\u{1}PNG\n\(Self.open) HEAD\n\u{0}"])
        #expect(result.status == 0)
    }

    @Test func markdownUnderlinesAndQuotedMarkersPass() async throws {
        let doc = "Título\n=======\n\nO texto cita `\(Self.open) HEAD` e > uma citação.\n  \(Self.close) recuado não é marca\n"
        let result = try await run(["README.md": doc])
        #expect(result.status == 0)
        #expect(result.output.contains("nenhuma marca de conflito"))
    }
}
