import Foundation
import Testing

@Suite struct ChangelogScriptTests {
    static let script = ScratchRepo.script("changelog.sh")

    static let header = "# Changelog\n\nEscrito pelo `scripts/changelog.sh` a partir do título de cada PR que entrou no `main` por squash.\n"

    static let url = "https://github.com/example/bridge/pull/"

    static let hasJQ = FileManager.default.isExecutableFile(atPath: "/usr/bin/jq")

    final class FakeGH {
        let dir: String
        var json: String { dir + "/prs.json" }
        var args: String { dir + "/args" }

        init(_ prs: [PR]) throws {
            dir = NSTemporaryDirectory() + "kb-gh-\(UUID().uuidString)"
            try FileManager.default.createDirectory(atPath: dir, withIntermediateDirectories: true)
            try JSONEncoder().encode(prs).write(to: URL(fileURLWithPath: json))
            let gh = """
                #!/bin/sh
                printf '%s\\n' "$@" > "$FAKE_GH_ARGS"
                if [ -n "$FAKE_GH_FAIL" ]; then echo "gh: not logged in" >&2; exit 1; fi
                while [ $# -gt 0 ]; do
                    if [ "$1" = --jq ]; then exec jq -r "$2" "$FAKE_GH_JSON"; fi
                    shift
                done
                cat "$FAKE_GH_JSON"
                """
            try gh.write(toFile: dir + "/gh", atomically: true, encoding: .utf8)
            try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: dir + "/gh")
        }

        deinit { try? FileManager.default.removeItem(atPath: dir) }

        func env(failing: Bool = false) -> [String: String] {
            var e = [
                "PATH": dir + ":" + (ProcessInfo.processInfo.environment["PATH"] ?? "/usr/bin:/bin"),
                "FAKE_GH_JSON": json,
                "FAKE_GH_ARGS": args,
            ]
            if failing { e["FAKE_GH_FAIL"] = "1" }
            return e
        }
    }

    struct PR: Encodable {
        struct Commit: Encodable { let oid: String }
        let number: Int
        let title: String
        let mergedAt: String
        let url: String
        let mergeCommit: Commit
    }

    static func pr(_ number: Int, _ title: String, merged: String, oid: String) -> PR {
        PR(number: number, title: title, mergedAt: merged, url: url + "\(number)", mergeCommit: PR.Commit(oid: oid))
    }

    static func changelog(_ repo: ScratchRepo, _ gh: FakeGH, _ args: String..., failing: Bool = false) async throws -> Ran {
        try await repo.run("/bin/bash", [script] + args, env: gh.env(failing: failing))
    }

    @Test(.enabled(if: hasJQ))
    func zeroPRsIsJustTheHeader() async throws {
        let repo = try await ScratchRepo()
        let gh = try FakeGH([])
        let printed = try await Self.changelog(repo, gh)
        #expect(printed.status == 0)
        #expect(printed.out == Self.header)

        let written = try await Self.changelog(repo, gh, "--write")
        #expect(written.status == 0)
        #expect(try String(contentsOfFile: repo.dir + "/CHANGELOG.md", encoding: .utf8) == Self.header)
    }

    @Test(.enabled(if: hasJQ))
    func asksForThePRsMergedIntoMain() async throws {
        let repo = try await ScratchRepo()
        let gh = try FakeGH([])
        _ = try await Self.changelog(repo, gh)
        let args = try String(contentsOfFile: gh.args, encoding: .utf8).split(separator: "\n").map(String.init)
        #expect(Array(args.prefix(2)) == ["pr", "list"])
        #expect(args.contains { $0 == "--state" } && args[args.firstIndex(of: "--state")! + 1] == "merged")
        #expect(args.contains { $0 == "--base" } && args[args.firstIndex(of: "--base")! + 1] == "main")
    }

    @Test(.enabled(if: hasJQ))
    func groupsByDayNewestFirstWithLinks() async throws {
        let repo = try await ScratchRepo()
        try await repo.commit("Presets: duplicar (#1)")
        let one = try await repo.head()
        try await repo.commit("Ponte: aviso da tampa (#2)")
        let two = try await repo.head()
        try await repo.commit("CI: 100% verde & rápido (#3)")
        let three = try await repo.head()

        let gh = try FakeGH([
            Self.pr(3, "CI: 100% verde & rápido", merged: "2026-12-13T09:00:00Z", oid: three),
            Self.pr(2, "Ponte: aviso da tampa", merged: "2026-12-12T18:30:00Z", oid: two),
            Self.pr(1, "Presets: duplicar", merged: "2026-12-12T10:00:00Z", oid: one),
        ])
        let r = try await Self.changelog(repo, gh)
        #expect(r.status == 0)
        #expect(
            r.out == Self.header + """

                ## 2026-12-13

                - **CI: 100% verde & rápido** ([#3](\(Self.url)3))

                ## 2026-12-12

                - **Presets: duplicar** ([#1](\(Self.url)1))
                - **Ponte: aviso da tampa** ([#2](\(Self.url)2))

                """)
    }

    @Test(.enabled(if: hasJQ))
    func onlyPRsThatAreInHead() async throws {
        let repo = try await ScratchRepo()
        try await repo.commit("Aqui (#1)")
        let here = try await repo.head()
        try await repo.git("checkout", "-q", "-b", "other")
        try await repo.commit("Em outro branch (#2)", file: "o")
        let elsewhere = try await repo.head()
        try await repo.git("checkout", "-q", "main")

        let gh = try FakeGH([
            Self.pr(1, "Aqui", merged: "2026-12-12T10:00:00Z", oid: here),
            Self.pr(2, "Em outro branch", merged: "2026-12-12T11:00:00Z", oid: elsewhere),
            Self.pr(3, "Commit que não existe aqui", merged: "2026-12-12T12:00:00Z", oid: String(repeating: "a", count: 40)),
        ])
        let r = try await Self.changelog(repo, gh)
        #expect(r.status == 0)
        #expect(r.out.contains("**Aqui**"))
        #expect(!r.out.contains("outro branch"))
        #expect(!r.out.contains("não existe"))
    }

    @Test(.enabled(if: hasJQ))
    func ghFailingLeavesTheFileAlone() async throws {
        let repo = try await ScratchRepo()
        let gh = try FakeGH([])
        let path = repo.dir + "/CHANGELOG.md"
        try "o que já estava\n".write(toFile: path, atomically: true, encoding: .utf8)
        let r = try await Self.changelog(repo, gh, "--write", failing: true)
        #expect(r.status == 1)
        #expect(r.err.contains("not touched"))
        #expect(try String(contentsOfFile: path, encoding: .utf8) == "o que já estava\n")
    }

    @Test(.enabled(if: hasJQ)) func writesAtTheRootFromASubfolder() async throws {
        let repo = try await ScratchRepo()
        let gh = try FakeGH([])
        try FileManager.default.createDirectory(atPath: repo.dir + "/docs", withIntermediateDirectories: true)
        let r = try await TestProcess.run(
            "/bin/bash", [Self.script, "--write"], in: repo.dir + "/docs",
            environment: ScratchRepo.env.merging(gh.env()) { $1 })
        #expect(r.status == 0)
        #expect(FileManager.default.fileExists(atPath: repo.dir + "/CHANGELOG.md"))
        #expect(!FileManager.default.fileExists(atPath: repo.dir + "/docs/CHANGELOG.md"))
    }

    @Test func usage() async throws {
        let repo = try await ScratchRepo()
        let gh = try FakeGH([])
        let help = try await Self.changelog(repo, gh, "-h")
        #expect(help.status == 0)
        #expect(help.out.contains("usage: changelog.sh"))
        #expect(try await Self.changelog(repo, gh, "--bogus").status == 2)
        #expect(try await Self.changelog(repo, gh, "--write", "extra").status == 2)
        #expect(!FileManager.default.fileExists(atPath: gh.args))
    }
}
