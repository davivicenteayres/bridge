import Foundation
import Testing

struct ForbiddenCheckTests {
    static let script = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        .appendingPathComponent("scripts/check-forbidden.sh")

    func run(_ files: [String: String], folders: [String] = ["Sources/X", "Tests/Y"]) async throws -> (status: Int32, output: String) {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("forbidden-\(UUID().uuidString)")
        let scripts = root.appendingPathComponent("scripts")
        try FileManager.default.createDirectory(at: scripts, withIntermediateDirectories: true)
        try FileManager.default.copyItem(at: Self.script, to: scripts.appendingPathComponent("check-forbidden.sh"))
        for folder in folders {
            try FileManager.default.createDirectory(at: root.appendingPathComponent(folder), withIntermediateDirectories: true)
        }
        for (path, text) in files {
            try text.write(to: root.appendingPathComponent(path), atomically: true, encoding: .utf8)
        }
        let r = try await TestProcess.run(
            "/bin/bash", [scripts.appendingPathComponent("check-forbidden.sh").path], errorsIntoOut: true)
        return (r.status, r.out)
    }

    @Test func passesCleanCode() async throws {
        let result = try await run(["Sources/X/a.swift": "let c = AnyHashable(1)\nlet d: any Error = CancellationError()\n"])
        #expect(result.status == 0)
    }

    @Test func aBangAfterANameIsntForbidden() async throws {
        let bang = "!"
        let code = "let a = entry\(bang)\nretry\(bang)()\nlet s = canvas\(bang).size\n"
        let result = try await run(["Sources/X/a.swift": code])
        #expect(result.status == 0)
    }

    @Test func processWaitsInTestsGoThroughTestProcess() async throws {
        let wait = "p.wait" + "UntilExit()\n"
        let result = try await run([
            "Sources/X/a.swift": wait,
            "Tests/Y/TestProcess.swift": wait,
            "Tests/Y/b.swift": "let x = 1\n" + wait,
        ])
        #expect(result.status == 1)
        #expect(result.output.contains("b.swift:2: wait" + "UntilExit no teste"))
        #expect(!result.output.contains("a.swift"))
        #expect(!result.output.contains("TestProcess.swift"))
        #expect(result.output.contains("1 uso(s)"))
    }

    @Test func refusesWithoutTheFolders() async throws {
        let result = try await run([:], folders: ["Sources/X"])
        #expect(result.status == 2)
    }

    @Test func namesEachForbiddenUse() async throws {
        let bang = "!"
        let tokens = ["try" + bang, "[String: " + "A" + "ny]", "as" + bang, "@unchecked " + "Sendable", "nonisolated" + "(unsafe)", "@pre" + "concurrency"]
        let result = try await run([
            "Sources/X/a.swift": "let a = \(tokens[0]) x()\nlet b: \(tokens[1]) = [:]\nlet e = y \(tokens[2]) Int\n",
            "Tests/Y/b.swift": "final class F: \(tokens[3]) {}\n\(tokens[4]) var g = 1\n\(tokens[5]) import Z\n",
        ])
        #expect(result.status == 1)
        let spots = [
            "a.swift:1: " + tokens[0], "a.swift:2: " + "A" + "ny", "a.swift:3: " + tokens[2],
            "b.swift:1: " + tokens[3], "b.swift:2: " + tokens[4], "b.swift:3: " + tokens[5],
        ]
        for spot in spots {
            #expect(result.output.contains(spot))
        }
        #expect(result.output.contains("6 uso(s)"))
    }
}
