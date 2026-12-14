import Foundation
import Testing

@Suite struct MergeScriptTests {
    static let script = ScratchRepo.script("merge-pr.sh")
    static let sha = "c20474564b94986d1faf3abb27abb096402150de"
    static let agent = "Agent: claude-opus-5-5 on behalf of dev-handle"
    static let coauthor = "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"

    struct FakeGitHub {
        let dir: String
        var log: String { dir + "/merge-args" }

        init(head: String = MergeScriptTests.sha, subjects: [String], lastBody: String) throws {
            dir = NSTemporaryDirectory() + "kb-fake-gh-\(UUID().uuidString)"
            try FileManager.default.createDirectory(atPath: dir + "/bin", withIntermediateDirectories: true)
            try (subjects.joined(separator: "\n") + "\n").write(toFile: dir + "/subjects", atomically: true, encoding: .utf8)
            try (subjects.last.map { $0 + "\n\n" + lastBody } ?? lastBody).write(toFile: dir + "/last", atomically: true, encoding: .utf8)
            let gh = """
                #!/bin/sh
                if [ "$1 $2" = "pr merge" ]; then
                  for a in "$@"; do printf '%s\\0' "$a"; done > '\(dir)/merge-args'
                  exit 0
                fi
                case "$*" in
                  *"--jq .headRefOid"*) echo '\(head)' ;;
                  *"--jq .title"*) echo 'Roteiro do teste ao vivo (T1)' ;;
                  *"commits[-1]"*) cat '\(dir)/last' ;;
                  *"commits[].messageHeadline"*) cat '\(dir)/subjects' ;;
                  *) echo "gh falso: $*" >&2; exit 9 ;;
                esac
                """
            try gh.write(toFile: dir + "/bin/gh", atomically: true, encoding: .utf8)
            try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: dir + "/bin/gh")
        }

        func run(_ args: [String]) async throws -> Ran {
            var env = ScratchRepo.env
            env["PATH"] = dir + "/bin:/usr/bin:/bin"
            return try await TestProcess.run("/bin/bash", [MergeScriptTests.script] + args, in: dir, environment: env)
        }

        func mergeArgs() -> [String]? {
            guard let data = FileManager.default.contents(atPath: log) else { return nil }
            return String(decoding: data, as: UTF8.self).split(separator: "\0", omittingEmptySubsequences: false).dropLast().map(String.init)
        }

        func remove() { try? FileManager.default.removeItem(atPath: dir) }
    }

    static func trailers(_ message: String) async throws -> [String] {
        let file = NSTemporaryDirectory() + "kb-msg-\(UUID().uuidString)"
        try message.write(toFile: file, atomically: true, encoding: .utf8)
        defer { try? FileManager.default.removeItem(atPath: file) }
        let r = try await TestProcess.run("/bin/sh", ["-c", "git interpret-trailers --parse < \"$0\"", file], environment: ScratchRepo.env)
        return r.out.split(whereSeparator: \.isNewline).map(String.init)
    }

    @Test func theSquashCarriesTheSummaryAndBothTrailersInTheLastParagraph() async throws {
        let gh = try FakeGitHub(
            subjects: ["Roteiro novo (T1)", "Merge do main no T1 (#18)", "Roteiro: passos mais claros (T1)"],
            lastBody: "Revisão do #2.\n\n\(Self.agent)\n\(Self.coauthor)")
        defer { gh.remove() }
        let r = try await gh.run(["12", Self.sha])
        #expect(r.status == 0, "\(r.err)")

        let args = try #require(gh.mergeArgs())
        #expect(Array(args.prefix(6)) == ["pr", "merge", "12", "--squash", "--auto", "--match-head-commit"])
        #expect(args[6] == Self.sha)
        let subject = try #require(args.firstIndex(of: "--subject").map { args[$0 + 1] })
        let body = try #require(args.firstIndex(of: "--body").map { args[$0 + 1] })
        #expect(subject == "Roteiro do teste ao vivo (T1) (#12)")
        #expect(body == "- Roteiro novo (T1)\n- Roteiro: passos mais claros (T1)\n\n\(Self.coauthor)\n\(Self.agent)")
        #expect(try await Self.trailers(subject + "\n\n" + body) == [Self.coauthor, Self.agent])
    }

    @Test func whatGitHubWouldDoWithoutTheBodyLosesTheTrailer() async throws {
        let github = "T (#12)\n\n* one\n\n\(Self.agent)\n\(Self.coauthor)\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>"
        #expect(try await !Self.trailers(github).contains(Self.agent))
    }

    @Test func aHeadThatMovedAfterTheReviewIsRefused() async throws {
        let gh = try FakeGitHub(head: String(repeating: "a", count: 40), subjects: ["x"], lastBody: Self.agent)
        defer { gh.remove() }
        let r = try await gh.run(["12", Self.sha])
        #expect(r.status == 1)
        #expect(r.err.contains("não é o que entraria"))
        #expect(gh.mergeArgs() == nil)
    }

    @Test(arguments: [
        "Sem trailer nenhum.",
        "Agent: claude-opus-5-5 on behalf of dev-handle\n\nMais texto depois.",
        "Agent: claude opus on behalf of dev-handle",
        "Agent: claude-opus-5-5 for dev-handle",
    ])
    func aHeadCommitWithoutTheAgentTrailerIsRefused(lastBody: String) async throws {
        let gh = try FakeGitHub(subjects: ["x"], lastBody: lastBody)
        defer { gh.remove() }
        let r = try await gh.run(["12", Self.sha])
        #expect(r.status == 1, "\(r.out)")
        #expect(r.err.contains("Agent: <modelo> on behalf of <pessoa>"))
        #expect(gh.mergeArgs() == nil)
    }

    @Test func dryRunPrintsAndMergesNothing() async throws {
        let gh = try FakeGitHub(subjects: ["um (T1)"], lastBody: Self.agent)
        defer { gh.remove() }
        let r = try await gh.run(["--dry-run", "12", Self.sha])
        #expect(r.status == 0, "\(r.err)")
        #expect(r.out == "Roteiro do teste ao vivo (T1) (#12)\n\n- um (T1)\n\n\(Self.agent)\n")
        #expect(gh.mergeArgs() == nil)
    }

    @Test(arguments: [[], ["12"], ["12", "c204745"], ["doze", sha], ["0", sha], ["12", sha.uppercased()], ["--now", "12", sha], ["12", sha, "x"]])
    func badArgumentsNeverReachGitHub(args: [String]) async throws {
        let gh = try FakeGitHub(subjects: ["x"], lastBody: Self.agent)
        defer { gh.remove() }
        let r = try await gh.run(args)
        #expect(r.status == 2, "\(args)")
        #expect(gh.mergeArgs() == nil)
    }
}
