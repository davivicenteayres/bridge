import Foundation
import Testing

/// `scripts/check-agent-trailer.sh` against a real git repo in a temp folder.
@Suite struct AgentTrailerScriptTests {
    static let script = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
        .appending(path: "../../scripts/check-agent-trailer.sh").standardized.path

    static let good = "Agent: claude-opus-5-5 on behalf of Alex Dev"

    struct Run { var status: Int32; var out: String; var err: String }

    /// A throwaway repo with one commit that has no trailer (the old history).
    final class Repo {
        let dir: String
        init() throws {
            dir = NSTemporaryDirectory() + "kb-trailer-\(UUID().uuidString)"
            try FileManager.default.createDirectory(atPath: dir, withIntermediateDirectories: true)
            try git("init", "-q", "-b", "main")
            try commit("old history", file: "a")
        }
        deinit { try? FileManager.default.removeItem(atPath: dir) }

        static var env: [String: String] {
            var e = ProcessInfo.processInfo.environment
            e["GIT_CONFIG_GLOBAL"] = "/dev/null"
            e["GIT_CONFIG_NOSYSTEM"] = "1"
            e["GIT_AUTHOR_NAME"] = "Test"
            e["GIT_AUTHOR_EMAIL"] = "test@example.invalid"
            e["GIT_COMMITTER_NAME"] = "Test"
            e["GIT_COMMITTER_EMAIL"] = "test@example.invalid"
            e.removeValue(forKey: "AGENT_TRAILER_PERSON")
            return e
        }

        @discardableResult
        func run(_ exe: String, _ args: [String], env extra: [String: String] = [:]) throws -> Run {
            let p = Process()
            p.executableURL = URL(fileURLWithPath: exe)
            p.arguments = args
            p.currentDirectoryURL = URL(fileURLWithPath: dir)
            p.environment = Repo.env.merging(extra) { $1 }
            let out = Pipe(), err = Pipe()
            p.standardOutput = out
            p.standardError = err
            try p.run()
            let o = out.fileHandleForReading.readDataToEndOfFile()
            let e = err.fileHandleForReading.readDataToEndOfFile()
            p.waitUntilExit()
            return Run(status: p.terminationStatus, out: String(decoding: o, as: UTF8.self), err: String(decoding: e, as: UTF8.self))
        }

        @discardableResult
        func git(_ args: String...) throws -> String {
            let r = try run("/usr/bin/git", args)
            guard r.status == 0 else { throw NSError(domain: "git", code: Int(r.status), userInfo: [NSLocalizedDescriptionKey: r.err]) }
            return r.out.trimmingCharacters(in: .whitespacesAndNewlines)
        }

        /// Commits a change to `file` with `subject`, then `body` paragraphs.
        func commit(_ subject: String, file: String = "f", _ body: String...) throws {
            let path = dir + "/" + file
            let old = (try? String(contentsOfFile: path, encoding: .utf8)) ?? ""
            try (old + subject + "\n").write(toFile: path, atomically: true, encoding: .utf8)
            try git("add", file)
            try run("/usr/bin/git", ["commit", "-q", "--no-verify", "-m", subject] + body.flatMap { ["-m", $0] })
        }

        func head() throws -> String { try git("rev-parse", "HEAD") }

        func check(_ args: String..., env: [String: String] = [:]) throws -> Run {
            try run("/bin/bash", [AgentTrailerScriptTests.script] + args, env: env)
        }
    }

    @Test func passesWhenEveryCommitInTheRangeHasIt() throws {
        let repo = try Repo()
        let base = try repo.head()
        try repo.commit("one", "Why it changed.", AgentTrailerScriptTests.good)
        // In the same last paragraph as other trailers.
        try repo.commit("two", "Co-Authored-By: Someone <x@example.invalid>\n" + AgentTrailerScriptTests.good)
        let r = try repo.check(base)
        #expect(r.status == 0)
        #expect(r.out.contains("2 commit(s) ok"))
    }

    @Test func oldHistoryBeforeBaseIsNotChecked() throws {
        let repo = try Repo()
        try repo.commit("also old", "No line here.")
        let base = try repo.head()
        try repo.commit("new", AgentTrailerScriptTests.good)
        #expect(try repo.check(base).status == 0)
        // From the root, the old ones are named.
        let root = try repo.git("rev-list", "--max-parents=0", "HEAD")
        let r = try repo.check(root)
        #expect(r.status == 1)
        #expect(r.err.contains("also old"))
        #expect(!r.err.contains(" new"))
    }

    @Test func namesEachCommitWithoutIt() throws {
        let repo = try Repo()
        let base = try repo.head()
        try repo.commit("first good", AgentTrailerScriptTests.good)
        try repo.commit("forgot it", "Body only.")
        try repo.commit("last good", AgentTrailerScriptTests.good)
        let bad = try repo.git("rev-parse", "--short", "HEAD~1")
        let r = try repo.check(base)
        #expect(r.status == 1)
        #expect(r.err.contains("commit \(bad) forgot it"))
        #expect(!r.err.contains("first good"))
        #expect(!r.err.contains("last good"))
        #expect(r.err.contains("1 of 3"))
    }

    @Test(arguments: [
        // Not in the last paragraph, so not a trailer.
        ["Agent: claude-opus-5-5 on behalf of Alex Dev", "More text after it."],
        // Missing parts.
        ["Agent: claude-opus-5-5 on behalf of "],
        ["Agent: on behalf of Alex Dev"],
        ["Agent: claude-opus-5-5 for Alex Dev"],
        // The model is one word.
        ["Agent: claude opus on behalf of Alex Dev"],
        // Wrong key.
        ["Agents: claude-opus-5-5 on behalf of Alex Dev"],
    ])
    func refusesALineThatIsNotTheTrailer(body: [String]) throws {
        let repo = try Repo()
        let base = try repo.head()
        try repo.run("/bin/sh", ["-c", "echo x >> f && git add f"])
        try repo.run("/usr/bin/git", ["commit", "-q", "--no-verify", "-m", "subject"] + body.flatMap { ["-m", $0] })
        #expect(try repo.check(base).status == 1)
    }

    @Test func mergeCommitsNeedItToo() throws {
        let repo = try Repo()
        let base = try repo.head()
        try repo.git("checkout", "-q", "-b", "side")
        try repo.commit("side work", file: "s", AgentTrailerScriptTests.good)
        try repo.git("checkout", "-q", "main")
        try repo.commit("main work", file: "m", AgentTrailerScriptTests.good)
        try repo.git("merge", "-q", "--no-ff", "--no-edit", "side")
        var r = try repo.check(base)
        #expect(r.status == 1)
        #expect(r.err.contains("Merge branch"))

        try repo.git("reset", "-q", "--hard", "HEAD~1")
        try repo.git("merge", "-q", "--no-ff", "-m", "Merge side", "-m", AgentTrailerScriptTests.good, "side")
        r = try repo.check(base)
        #expect(r.status == 0)
        #expect(r.out.contains("3 commit(s) ok"))
    }

    @Test func personIsOptionalAndCanBeRequired() throws {
        let repo = try Repo()
        let base = try repo.head()
        try repo.commit("one", "Agent: claude-opus-5-5 on behalf of someone-else")
        #expect(try repo.check(base).status == 0)

        let flag = try repo.check("--person", "Alex Dev", base)
        #expect(flag.status == 1)
        #expect(flag.err.contains("on behalf of Alex Dev"))
        #expect(try repo.check(base, env: ["AGENT_TRAILER_PERSON": "Alex Dev"]).status == 1)
        #expect(try repo.check("--person", "someone-else", base).status == 0)
    }

    @Test func explicitHeadAndBadUsage() throws {
        let repo = try Repo()
        let base = try repo.head()
        try repo.commit("good", AgentTrailerScriptTests.good)
        let goodHead = try repo.head()
        try repo.commit("bad")
        #expect(try repo.check(base, goodHead).status == 0)
        #expect(try repo.check(base).status == 1)
        #expect(try repo.check(base, base).status == 0)

        #expect(try repo.check().status == 2)
        #expect(try repo.check("not-a-commit").status == 2)
        #expect(try repo.check(base, "not-a-commit").status == 2)
        #expect(try repo.check("--bogus", base).status == 2)
        #expect(try repo.check("--person").status == 2)
    }
}
