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

    @Test func theNotesOfThisComputerNeverGoIn() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("private-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: root) }
        for folder in ["scripts", "Sources/X", "Tests/Y"] {
            try FileManager.default.createDirectory(at: root.appendingPathComponent(folder), withIntermediateDirectories: true)
        }
        let script = root.appendingPathComponent("scripts/check-forbidden.sh").path
        try FileManager.default.copyItem(atPath: Self.script.path, toPath: script)
        for path in ["AGENTS.local.md", "Sources/X/agents.LOCAL.md"] {
            try "notas\n".write(to: root.appendingPathComponent(path), atomically: true, encoding: .utf8)
        }
        _ = try await TestProcess.run("/usr/bin/git", ["init", "-q"], in: root.path)
        let onDisk = try await TestProcess.run("/bin/bash", [script], errorsIntoOut: true)
        #expect(onDisk.status == 0, "\(onDisk.out)")
        _ = try await TestProcess.run("/usr/bin/git", ["add", "-f", "-A"], in: root.path)
        let added = try await TestProcess.run("/bin/bash", [script], errorsIntoOut: true)
        #expect(added.status == 1)
        #expect(added.out.contains("- AGENTS.local.md: "))
        #expect(added.out.contains("- Sources/X/agents.LOCAL.md: "))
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

    @Test func clocksInTestsGoThroughWallClock() async throws {
        let clock = "let clock = Continuous" + "Clock()\n"
        let result = try await run(
            [
                "Sources/X/a.swift": clock,
                "Tests/TestSupport/WallClock.swift": clock,
                "Tests/Y/b.swift": "let x = 1\n" + clock,
            ], folders: ["Sources/X", "Tests/Y", "Tests/TestSupport"])
        #expect(result.status == 1)
        #expect(result.output.contains("b.swift:2: relógio no teste"))
        #expect(!result.output.contains("a.swift"))
        #expect(!result.output.contains("WallClock.swift"))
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

    static let appFolders = tauriFolders + ["tauri/src-tauri/src"]
    static let oneSetup =
        "fn main() {\n    tauri::Builder::default()\n        .setup(|app| {\n            app.manage(1);\n            Ok(())\n        })\n        .run(context);\n}\n"
    static let secondSetup = "        .setup(|app| {\n            app.manage(2);\n            Ok(())\n        })\n"

    @Test func oneSetupInTheAppIsFine() async throws {
        let result = try await run(["tauri/src-tauri/src/main.rs": Self.oneSetup], folders: Self.appFolders)
        #expect(result.status == 0, "\(result.output)")
    }

    @Test func aSecondSetupInTheAppIsRefusedBecauseOnlyTheLastOneRuns() async throws {
        let two = Self.oneSetup.replacingOccurrences(of: "        .run(context);\n", with: Self.secondSetup + "        .run(context);\n")
        let result = try await run(["tauri/src-tauri/src/main.rs": two], folders: Self.appFolders)
        #expect(result.status == 1)
        #expect(result.output.contains("tauri/src-tauri/src/main.rs:3: mais de um .setup("), "\(result.output)")
        #expect(result.output.contains("tauri/src-tauri/src/main.rs:7: mais de um .setup("), "\(result.output)")
        #expect(result.output.contains("num .setup só"))
        #expect(result.output.contains("2 uso(s)"))
    }

    @Test func aSecondSetupInAnotherFileOfTheAppOrOnTheSameLineIsRefusedToo() async throws {
        let split = try await run(
            [
                "tauri/src-tauri/src/main.rs": Self.oneSetup,
                "tauri/src-tauri/src/state.rs": "pub fn add(builder: B) -> B {\n    builder.setup(|_| Ok(()))\n}\n",
            ],
            folders: Self.appFolders)
        #expect(split.status == 1)
        #expect(split.output.contains("tauri/src-tauri/src/state.rs:2: mais de um .setup("), "\(split.output)")
        let sameLine = try await run(
            ["tauri/src-tauri/src/main.rs": "fn main() { builder.setup(a).setup(b).run(context); }\n"], folders: Self.appFolders)
        #expect(sameLine.status == 1)
        #expect(sameLine.output.contains("2 uso(s)"), "\(sameLine.output)")
    }

    @Test func setupWrittenInATextOrInACommentDoesNotCount() async throws {
        let talk =
            "fn hint() -> &'static str {\n    \"junte tudo num .setup(|app| …) só, veja https://example.invalid/.setup(\"\n}\n"
            + "fn other() {\n    // SAFETY: nada aqui chama .setup( de verdade\n}\n"
        let fine = try await run(
            ["tauri/src-tauri/src/main.rs": Self.oneSetup, "tauri/src-tauri/src/hint.rs": talk], folders: Self.appFolders)
        #expect(fine.status == 0, "\(fine.output)")
        let real = try await run(
            [
                "tauri/src-tauri/src/main.rs": Self.oneSetup,
                "tauri/src-tauri/src/hint.rs": talk + "fn add(b: B) -> B {\n    b.setup(|_| Ok(())) // de novo\n}\n",
            ], folders: Self.appFolders)
        #expect(real.status == 1)
        #expect(real.output.contains("tauri/src-tauri/src/hint.rs:8: mais de um .setup("), "\(real.output)")
        #expect(real.output.contains("2 uso(s)"), "\(real.output)")
    }

    @Test func setupOutsideTheAppDoesNotCount() async throws {
        let result = try await run(
            ["tauri/src-tauri/src/main.rs": Self.oneSetup, "tauri/core/src/a.rs": "fn x() { a.setup(1); b.setup(2); }\n"],
            folders: Self.appFolders)
        #expect(result.status == 0, "\(result.output)")
    }

    static let screenFolders = tauriFolders + ["tauri/src/elo", "tauri/src-tauri/capabilities"]
    static let listening = "import { listen } from \"@tauri-apps/api/event\";\nexport const a = listen;\n"
    static func capabilities(_ permissions: String) -> String {
        "{\n  \"identifier\": \"default\",\n  \"windows\": [\"main\"],\n  \"permissions\": [\(permissions)]\n}\n"
    }

    @Test func theScreenCannotListenToEventsTheWindowIsNotAllowedToHear() async throws {
        let result = try await run(
            [
                "tauri/src/elo/link.ts": Self.listening,
                "tauri/src-tauri/capabilities/default.json": Self.capabilities(""),
            ], folders: Self.screenFolders)
        #expect(result.status == 1)
        #expect(result.output.contains("tauri/src/elo/link.ts:1: @tauri-apps/api/event"), "\(result.output)")
        #expect(result.output.contains("Channel"), "\(result.output)")
    }

    @Test(arguments: ["\"core:event:default\"", "\"core:default\""])
    func withTheEventPermissionTheScreenMayListen(_ permission: String) async throws {
        let result = try await run(
            [
                "tauri/src/elo/link.ts": Self.listening,
                "tauri/src-tauri/capabilities/default.json": Self.capabilities(permission),
            ], folders: Self.screenFolders)
        #expect(result.status == 0, "\(result.output)")
    }

    @Test func aChannelFromTheCoreIsFine() async throws {
        let result = try await run(
            [
                "tauri/src/elo/link.ts": "import { Channel, invoke } from \"@tauri-apps/api/core\";\nexport const a = [Channel, invoke];\n",
                "tauri/src-tauri/capabilities/default.json": Self.capabilities(""),
            ], folders: Self.screenFolders)
        #expect(result.status == 0, "\(result.output)")
    }
}
