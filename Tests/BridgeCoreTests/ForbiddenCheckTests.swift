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

    static let tauriFolders = ["Sources/X", "Tests/Y", "tauri/core/src", "tauri/src", "tauri/target/debug", "tauri/node_modules/pkg"]

    @Test func passesCleanTauriCode() async throws {
        let result = try await run(
            [
                "tauri/core/src/a.rs": "#![cfg_attr(not(debug_assertions), windows_subsystem = \"windows\")]\nlet unsafe_code = value.expect(\"x\");\n",
                "tauri/src/a.tsx": "export const a: unknown = 1;\n",
            ], folders: Self.tauriFolders)
        #expect(result.status == 0)
        #expect(result.output.contains("Sources, Tests e tauri"))
    }

    @Test func namesEachForbiddenUseInTauri() async throws {
        let silencers = ["#[al" + "low(dead_code)]", "#![ex" + "pect(clippy::unwrap_used)]", "#[cfg_attr(test, al" + "low(unused))]"]
        let rust = silencers.joined(separator: "\n") + "\nfn a() { un" + "safe {} }\n#[rustfmt::" + "skip]\n"
        let screen = "// @ts-" + "ignore\n// @ts-" + "expect-error x\n// @ts-" + "nocheck\n// oxlint-" + "disable-next-line\n// eslint-" + "disable\n"
        let result = try await run(
            [
                "tauri/core/src/a.rs": rust,
                "tauri/src/b.tsx": screen,
                "tauri/target/debug/c.rs": rust,
                "tauri/node_modules/pkg/d.ts": screen,
            ], folders: Self.tauriFolders)
        #expect(result.status == 1)
        for line in 1...3 {
            #expect(result.output.contains("a.rs:\(line): atributo que cala"))
        }
        #expect(result.output.contains("a.rs:4: un" + "safe"))
        #expect(result.output.contains("a.rs:5: rustfmt::" + "skip"))
        for line in 1...5 {
            #expect(result.output.contains("b.tsx:\(line): "))
        }
        #expect(!result.output.contains("c.rs"))
        #expect(!result.output.contains("d.ts"))
        #expect(result.output.contains("10 uso(s)"))
    }

    static let winSysFolders = tauriFolders + ["tauri/win-sys/src"]
    static let winSysLints = [
        #"undocumented_unsafe_blocks = "deny""#, #"multiple_unsafe_ops_per_block = "deny""#, #"unsafe_op_in_unsafe_fn = "deny""#,
    ]
    static let unsafeBlock = "fn a() {\n    // SAFETY: x\n    un" + "safe { b() };\n}\n"

    static func winSysManifest(_ lints: [String], workspace: Bool = false) -> String {
        "[package]\nname = \"bridge-win-sys\"\n\n[lints\(workspace ? "" : ".clippy")]\n" + (workspace ? "workspace = true\n" : "")
            + lints.joined(separator: "\n") + "\n"
    }

    @Test func onlyWinSysMayUseUnsafe() async throws {
        let allowed = try await run(
            ["tauri/win-sys/src/x.rs": Self.unsafeBlock, "tauri/win-sys/Cargo.toml": Self.winSysManifest(Self.winSysLints)],
            folders: Self.winSysFolders)
        #expect(allowed.status == 0, "\(allowed.output)")
        let refused = try await run(
            [
                "tauri/win-sys/src/x.rs": Self.unsafeBlock, "tauri/win-sys/Cargo.toml": Self.winSysManifest(Self.winSysLints),
                "tauri/core/src/x.rs": Self.unsafeBlock,
            ], folders: Self.winSysFolders)
        #expect(refused.status == 1)
        #expect(refused.output.contains("tauri/core/src/x.rs:3: un" + "safe"))
        #expect(!refused.output.contains("win-sys/src/x.rs"))
        #expect(refused.output.contains("1 uso(s)"))
    }

    @Test(arguments: winSysLints)
    func winSysWithoutOneOfItsLintsIsRefused(_ missing: String) async throws {
        let result = try await run(
            [
                "tauri/win-sys/src/x.rs": Self.unsafeBlock,
                "tauri/win-sys/Cargo.toml": Self.winSysManifest(Self.winSysLints.filter { $0 != missing }),
            ], folders: Self.winSysFolders)
        #expect(result.status == 1)
        #expect(result.output.contains("perdeu o lint \(missing)"), "\(result.output)")
    }

    @Test func winSysTakingTheWorkspaceLintsIsRefused() async throws {
        let result = try await run(
            [
                "tauri/win-sys/src/x.rs": Self.unsafeBlock,
                "tauri/win-sys/Cargo.toml": Self.winSysManifest(Self.winSysLints, workspace: true),
            ], folders: Self.winSysFolders)
        #expect(result.status == 1)
        #expect(result.output.contains("herda os lints do workspace"), "\(result.output)")
    }
}
