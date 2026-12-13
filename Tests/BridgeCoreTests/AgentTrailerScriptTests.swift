import Foundation
import Testing

@Suite struct AgentTrailerScriptTests {
    static let script = ScratchRepo.script("check-agent-trailer.sh")

    static let good = "Agent: claude-opus-5-5 on behalf of Alex Dev"

    @Test func passesWhenEveryCommitInTheRangeHasIt() async throws {
        let repo = try await ScratchRepo()
        let base = try await repo.head()
        try await repo.commit("one", "Why it changed.", AgentTrailerScriptTests.good)
        try await repo.commit("two", "Co-Authored-By: Someone <x@example.invalid>\n" + AgentTrailerScriptTests.good)
        let r = try await repo.checkTrailer(base)
        #expect(r.status == 0)
        #expect(r.out.contains("2 commit(s) ok"))
    }

    @Test func oldHistoryBeforeBaseIsNotChecked() async throws {
        let repo = try await ScratchRepo()
        try await repo.commit("also old", "No line here.")
        let base = try await repo.head()
        try await repo.commit("new", AgentTrailerScriptTests.good)
        #expect(try await repo.checkTrailer(base).status == 0)
        let root = try await repo.git("rev-list", "--max-parents=0", "HEAD")
        let r = try await repo.checkTrailer(root)
        #expect(r.status == 1)
        #expect(r.err.contains("also old"))
        #expect(!r.err.contains(" new"))
    }

    @Test func namesEachCommitWithoutIt() async throws {
        let repo = try await ScratchRepo()
        let base = try await repo.head()
        try await repo.commit("first good", AgentTrailerScriptTests.good)
        try await repo.commit("forgot it", "Body only.")
        try await repo.commit("last good", AgentTrailerScriptTests.good)
        let bad = try await repo.git("rev-parse", "--short", "HEAD~1")
        let r = try await repo.checkTrailer(base)
        #expect(r.status == 1)
        #expect(r.err.contains("commit \(bad) forgot it"))
        #expect(!r.err.contains("first good"))
        #expect(!r.err.contains("last good"))
        #expect(r.err.contains("1 of 3"))
    }

    @Test(arguments: [
        ["Agent: claude-opus-5-5 on behalf of Alex Dev", "More text after it."],
        ["Agent: claude-opus-5-5 on behalf of "],
        ["Agent: on behalf of Alex Dev"],
        ["Agent: claude-opus-5-5 for Alex Dev"],
        ["Agent: claude opus on behalf of Alex Dev"],
        ["Agents: claude-opus-5-5 on behalf of Alex Dev"],
    ])
    func refusesALineThatIsNotTheTrailer(body: [String]) async throws {
        let repo = try await ScratchRepo()
        let base = try await repo.head()
        try await repo.run("/bin/sh", ["-c", "echo x >> f && git add f"])
        try await repo.run("/usr/bin/git", ["commit", "-q", "-m", "subject"] + body.flatMap { ["-m", $0] })
        #expect(try await repo.checkTrailer(base).status == 1)
    }

    @Test func mergeCommitsNeedItToo() async throws {
        let repo = try await ScratchRepo()
        let base = try await repo.head()
        try await repo.git("checkout", "-q", "-b", "side")
        try await repo.commit("side work", file: "s", AgentTrailerScriptTests.good)
        try await repo.git("checkout", "-q", "main")
        try await repo.commit("main work", file: "m", AgentTrailerScriptTests.good)
        try await repo.git("merge", "-q", "--no-ff", "--no-edit", "side")
        var r = try await repo.checkTrailer(base)
        #expect(r.status == 1)
        #expect(r.err.contains("Merge branch"))

        try await repo.git("reset", "-q", "--hard", "HEAD~1")
        try await repo.git("merge", "-q", "--no-ff", "-m", "Merge side", "-m", AgentTrailerScriptTests.good, "side")
        r = try await repo.checkTrailer(base)
        #expect(r.status == 0)
        #expect(r.out.contains("3 commit(s) ok"))
    }

    @Test func personIsOptionalAndCanBeRequired() async throws {
        let repo = try await ScratchRepo()
        let base = try await repo.head()
        try await repo.commit("one", "Agent: claude-opus-5-5 on behalf of someone-else")
        #expect(try await repo.checkTrailer(base).status == 0)

        let flag = try await repo.checkTrailer("--person", "Alex Dev", base)
        #expect(flag.status == 1)
        #expect(flag.err.contains("on behalf of Alex Dev"))
        #expect(try await repo.checkTrailer(base, env: ["AGENT_TRAILER_PERSON": "Alex Dev"]).status == 1)
        #expect(try await repo.checkTrailer("--person", "someone-else", base).status == 0)
    }

    @Test func explicitHeadAndBadUsage() async throws {
        let repo = try await ScratchRepo()
        let base = try await repo.head()
        try await repo.commit("good", AgentTrailerScriptTests.good)
        let goodHead = try await repo.head()
        try await repo.commit("bad")
        #expect(try await repo.checkTrailer(base, goodHead).status == 0)
        #expect(try await repo.checkTrailer(base).status == 1)
        #expect(try await repo.checkTrailer(base, base).status == 0)

        #expect(try await repo.checkTrailer().status == 2)
        #expect(try await repo.checkTrailer("not-a-commit").status == 2)
        #expect(try await repo.checkTrailer(base, "not-a-commit").status == 2)
        #expect(try await repo.checkTrailer("--bogus", base).status == 2)
        #expect(try await repo.checkTrailer("--person").status == 2)

        let help = try await repo.checkTrailer("-h")
        #expect(help.status == 0)
        #expect(help.out.contains("Agent: <model> on behalf of <person>"))
    }
}

extension ScratchRepo {
    func checkTrailer(_ args: String..., env: [String: String] = [:]) async throws -> Ran {
        try await run("/bin/bash", [AgentTrailerScriptTests.script] + args, env: env)
    }
}
