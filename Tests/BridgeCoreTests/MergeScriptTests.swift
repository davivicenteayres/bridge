import Foundation
import Testing

@Suite struct MergeScriptTests {
    static let script = ScratchRepo.script("merge-pr.sh")
    static let sha = "c20474564b94986d1faf3abb27abb096402150de"
    static let agent = "Agent: claude-opus-5-5 on behalf of dev-handle"
    static let coauthor = "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
    static let other = String(repeating: "a", count: 40)
    static let armed = "OPEN\tCLEAN\t\(sha)\ttrue"
    static let openClean = "OPEN\tCLEAN\t\(sha)\tfalse"
    static let unknown = "OPEN\tUNKNOWN\t\(sha)\tfalse"
    static let merged = "MERGED\tUNKNOWN\t\(sha)\tfalse"

    struct Settle: Sendable, CustomTestStringConvertible {
        let what: String
        let states: [String]
        let merges: [Int]
        let status: Int32
        let calls: Int
        let says: String
        var disableExit = 0
        var disabled: [String] = []
        var testDescription: String { what }
    }

    static let settles: [Settle] = [
        Settle(what: "armado de primeira", states: [openClean, armed], merges: [0], status: 0, calls: 1, says: "quando o ci-ok ficar verde"),
        Settle(what: "o gh fez o merge na hora", states: [openClean, merged], merges: [0], status: 0, calls: 1, says: "entrou em"),
        Settle(
            what: "espera o UNKNOWN passar antes do merge", states: [unknown, unknown, openClean, armed], merges: [0], status: 0, calls: 1,
            says: "quando o ci-ok ficar verde"),
        Settle(what: "o gh disse que falhou, mas o PR entrou", states: [unknown, merged], merges: [1], status: 0, calls: 1, says: "entrou em"),
        Settle(
            what: "falhou com o PR aberto e deu certo na segunda", states: [openClean, openClean, openClean, armed], merges: [1, 0], status: 0, calls: 2,
            says: "tento de novo"),
        Settle(what: "falhou duas vezes", states: [openClean], merges: [1, 1], status: 1, calls: 2, says: "falhou duas vezes"),
        Settle(what: "entrou com outro head", states: [openClean, "MERGED\tCLEAN\t\(other)\tfalse"], merges: [1], status: 1, calls: 1, says: "com o head"),
        Settle(
            what: "armado antes num head velho, e o gh falhou depois de um push", states: [openClean, "OPEN\tCLEAN\t\(other)\ttrue"], merges: [1],
            status: 1, calls: 1, says: "desarmei", disabled: ["12"]),
        Settle(
            what: "armado num head velho e o desarme falhou", states: [openClean, "OPEN\tCLEAN\t\(other)\ttrue"], merges: [1],
            status: 1, calls: 1, says: "desarme à mão", disableExit: 1, disabled: ["12"]),
        Settle(what: "o gh disse ok, mas nada mudou", states: [openClean], merges: [0], status: 1, calls: 1, says: "não entrou nem ficou armado"),
        Settle(what: "o UNKNOWN nunca passa", states: [unknown], merges: [0], status: 1, calls: 0, says: "mergeStateStatus UNKNOWN"),
    ]

    struct FakeGitHub {
        let dir: String
        var log: String { dir + "/merge-args" }

        init(
            head: String = MergeScriptTests.sha,
            subjects: [String],
            lastBody: String,
            states: [String] = [MergeScriptTests.armed],
            merges: [Int] = [0],
            disableExit: Int = 0
        ) throws {
            dir = NSTemporaryDirectory() + "kb-fake-gh-\(UUID().uuidString)"
            try FileManager.default.createDirectory(atPath: dir + "/bin", withIntermediateDirectories: true)
            try (subjects.joined(separator: "\n") + "\n").write(toFile: dir + "/subjects", atomically: true, encoding: .utf8)
            try (subjects.last.map { $0 + "\n\n" + lastBody } ?? lastBody).write(toFile: dir + "/last", atomically: true, encoding: .utf8)
            try (states.joined(separator: "\n") + "\n").write(toFile: dir + "/states", atomically: true, encoding: .utf8)
            try (merges.map(String.init).joined(separator: "\n") + "\n").write(toFile: dir + "/merges", atomically: true, encoding: .utf8)
            try "\(disableExit)\n".write(toFile: dir + "/disable-exit", atomically: true, encoding: .utf8)
            let gh = """
                #!/bin/sh
                next() {
                  n=$(cat '\(dir)/'"$1"'.n' 2>/dev/null || echo 0); n=$((n + 1)); echo "$n" > '\(dir)/'"$1"'.n'
                  line=$(sed -n "${n}p" '\(dir)/'"$1")
                  [ -n "$line" ] || line=$(tail -n 1 '\(dir)/'"$1")
                  printf '%s\\n' "$line"
                }
                if [ "$1 $2" = "pr merge" ] && [ "$4" = "--disable-auto" ]; then
                  echo "$3" >> '\(dir)/disabled'
                  exit "$(cat '\(dir)/disable-exit')"
                fi
                if [ "$1 $2" = "pr merge" ]; then
                  for a in "$@"; do printf '%s\\0' "$a"; done > '\(dir)/merge-args'
                  exit "$(next merges)"
                fi
                case "$*" in
                  *"--json state,mergeStateStatus,headRefOid,autoMergeRequest"*) next states ;;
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
            env["MERGE_PR_POLL"] = "0"
            env["MERGE_PR_TRIES"] = "3"
            return try await TestProcess.run("/bin/bash", [MergeScriptTests.script] + args, in: dir, environment: env)
        }

        func mergeArgs() -> [String]? {
            guard let data = FileManager.default.contents(atPath: log) else { return nil }
            return String(decoding: data, as: UTF8.self).split(separator: "\0", omittingEmptySubsequences: false).dropLast().map(String.init)
        }

        func merges() -> Int {
            guard let data = FileManager.default.contents(atPath: dir + "/merges.n") else { return 0 }
            return Int(String(decoding: data, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines)) ?? -1
        }

        func disabled() -> [String] {
            guard let data = FileManager.default.contents(atPath: dir + "/disabled") else { return [] }
            return String(decoding: data, as: UTF8.self).split(whereSeparator: \.isNewline).map(String.init)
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

    @Test(arguments: settles)
    func theAnswerIsWhatThePullRequestSaysNotWhatGhSaid(settle: Settle) async throws {
        let gh = try FakeGitHub(
            subjects: ["x"], lastBody: Self.agent, states: settle.states, merges: settle.merges, disableExit: settle.disableExit)
        defer { gh.remove() }
        let r = try await gh.run(["12", Self.sha])
        #expect(r.status == settle.status, "\(r.out)\(r.err)")
        #expect(gh.merges() == settle.calls)
        #expect((r.out + r.err).contains(settle.says), "\(r.out)\(r.err)")
        #expect(gh.disabled() == settle.disabled)
    }
}
