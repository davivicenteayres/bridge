import Foundation
import KiwiBridgeGate
import Synchronization
import Testing
@testable import BuildGate
@testable import BuildGateCore

// MARK: - Fakes

final class FakeTransport: KiwiTransport {
    struct Reply: Equatable { let channel: String; let seq: Int; let text: String }
    private let state = Mutex<(messages: [String: [KiwiMessage]], replies: [Reply], fail: Bool)>(([:], [], false))

    func set(_ channel: String, _ messages: [KiwiMessage]) { state.withLock { $0.messages[channel] = messages } }
    func failReads(_ fail: Bool) { state.withLock { $0.fail = fail } }
    var replies: [Reply] { state.withLock { $0.replies } }

    func recent(_ channel: GateChannel) async -> Result<[KiwiMessage], KiwiError> {
        state.withLock { s in s.fail ? .failure(KiwiError("offline")) : .success(s.messages[channel.alias] ?? []) }
    }
    func waitForMessages(_ channel: GateChannel, timeout: Duration) async {}
    func reply(_ channel: GateChannel, to seq: Int, text: String) async -> Result<Void, KiwiError> {
        state.withLock { $0.replies.append(Reply(channel: channel.alias, seq: seq, text: text)) }
        return .success(())
    }
}

final class FakeFetcher: SourceFetching {
    let result: Result<SourceMirror.CommitInfo, SourceMirror.FetchError>
    private let calls = Mutex<[(String, String, String)]>([])
    init(_ result: Result<SourceMirror.CommitInfo, SourceMirror.FetchError>) { self.result = result }
    var count: Int { calls.withLock { $0.count } }
    var last: (String, String, String)? { calls.withLock { $0.last } }

    func fetch(repo: String, source: String, commit: String) async throws(SourceMirror.FetchError) -> SourceMirror.CommitInfo {
        calls.withLock { $0.append((repo, source, commit)) }
        return try result.get()
    }
}

final class FakeExecutor: BuildExecuting {
    let outcome: BuildOutcome
    private let jobs = Mutex<[BuildJob]>([])
    init(_ outcome: BuildOutcome) { self.outcome = outcome }
    var received: [BuildJob] { jobs.withLock { $0 } }

    func run(_ job: BuildJob, timeout: Duration, onLine: (@Sendable (String) -> Void)?) async -> BuildOutcome {
        jobs.withLock { $0.append(job) }
        onLine?("building…")
        return outcome
    }
}

/// Answers each Touch ID in turn and remembers what it was shown.
final class ScriptedAuthenticator: Authenticator {
    private let state: Mutex<(answers: [AuthResult], asked: [(String, AuthPolicy)])>
    init(_ answers: [AuthResult]) { state = Mutex((answers, [])) }
    var asked: [(reason: String, policy: AuthPolicy)] { state.withLock { $0.asked.map { ($0.0, $0.1) } } }

    func authenticate(reason: String, policy: AuthPolicy, timeout: Duration) async -> AuthResult {
        state.withLock { s in
            s.asked.append((reason, policy))
            return s.answers.isEmpty ? .denied(.other("sem resposta no teste")) : s.answers.removeFirst()
        }
    }
}

let channel = GateChannel(alias: "kiwinotes", handle: "gate", folder: "/tmp")
let agentKey = "vs3M3hLCmUGtxGx5Uzi2YjTuAg_49raqBS3EZ8Gs2Qw"
let now = Date(timeIntervalSince1970: 1_797_000_000)
let info = SourceMirror.CommitInfo(sha: sha, subject: "Fix sync\u{202E}evil", author: "Davi", date: "2026-12-11T19:00:00-03:00")
let requestBody = "kiwibuild v1\nrepo: kiwinotes\ncommit: \(sha)\ncomando: test\ntask: T12"

func message(
    _ body: String = requestBody, seq: Int = 100, from: String = "merry-dolphin", to: [String]? = ["gate"],
    dm: Bool = true, age: TimeInterval = 60, trust: String = "verified", sigOk: Bool = true, pk: String = agentKey
) -> KiwiMessage {
    KiwiMessage(seq: seq, from: from, to: to, body: body, dm: dm, ts: (now.timeIntervalSince1970 - age) * 1000, pk: pk, sigOk: sigOk, trust: trust)
}

struct Harness {
    let transport = FakeTransport()
    let fetcher: FakeFetcher
    let executor: FakeExecutor
    let auth: ScriptedAuthenticator
    let allowlist: AgentAllowlist
    let dir: String
    let service: BuildGateService

    init(
        fingers: [AuthResult] = [.approved],
        fetch: Result<SourceMirror.CommitInfo, SourceMirror.FetchError> = .success(info),
        outcome: BuildOutcome = BuildOutcome(exitCode: 0, duration: .seconds(75), log: "Test Suite passed"),
        allowed: Bool = true,
        catalogResult: @escaping @Sendable () throws -> CommandCatalog = { catalog() }
    ) throws {
        dir = try tempDir()
        allowlist = AgentAllowlist(url: URL(fileURLWithPath: "\(dir)/agents.json"))
        if allowed { try allowlist.add(.init(channel: "kiwinotes", handle: "merry-dolphin", pk: agentKey)) }
        fetcher = FakeFetcher(fetch)
        executor = FakeExecutor(outcome)
        auth = ScriptedAuthenticator(fingers)
        service = BuildGateService(
            transport: transport, fetcher: fetcher, executor: executor, allowlist: allowlist, authenticator: auth,
            loadCatalog: catalogResult, now: { now })
    }

    func cleanup() { try? FileManager.default.removeItem(atPath: dir) }
}

// MARK: - Service

@Suite struct BuildGateServiceTests {
    @Test func happyPath() async throws {
        let h = try Harness()
        defer { h.cleanup() }
        let decision = await h.service.handle(message(), in: channel)

        #expect(decision == .built(passed: true))
        #expect(h.fetcher.last! == ("kiwinotes", "code/kiwinotes", sha))
        #expect(h.executor.received == [BuildJob(repo: "kiwinotes", commit: sha, command: "test")])

        // One finger, digital only, with what the gate checked, cleaned.
        #expect(h.auth.asked.count == 1)
        let reason = try #require(h.auth.asked.first)
        #expect(reason.policy == .biometricsOnly)
        #expect(reason.reason.contains("@merry-dolphin no canal kiwinotes"))
        #expect(reason.reason.contains("repo: kiwinotes · task: T12"))
        #expect(reason.reason.contains("commit: 3f2a9c1e0b Fix sync evil"))
        #expect(reason.reason.contains("roda: swift test"))
        #expect(!reason.reason.unicodeScalars.contains { $0.value == 0x202E })

        #expect(h.transport.replies.map(\.seq) == [100, 100])
        #expect(h.transport.replies[0].text.hasPrefix("Aprovado no Mac. Rodando `swift test`"))
        let result = h.transport.replies[1].text
        #expect(result.hasPrefix("✅ **passou** · `kiwinotes` `swift test` @ `3f2a9c1e0b` · 1m15s"))
        #expect(result.contains("```\nTest Suite passed\n```"))
    }

    @Test func notForTheGate() async throws {
        let h = try Harness()
        defer { h.cleanup() }
        #expect(await h.service.handle(message(to: ["merry-lynx"]), in: channel) == .ignored)
        #expect(await h.service.handle(message(to: ["gate", "merry-lynx"]), in: channel) == .ignored)
        #expect(await h.service.handle(message(to: nil), in: channel) == .ignored)
        #expect(await h.service.handle(message(from: "gate"), in: channel) == .ignored)
        var event = message()
        event.kind = "event"
        #expect(await h.service.handle(event, in: channel) == .ignored)
        // A reply in a thread that isn't a request: no answer, so no loop between gate and agent.
        #expect(await h.service.handle(message("valeu!", dm: false), in: channel) == .ignored)
        #expect(h.transport.replies.isEmpty)
    }

    @Test func chatInDirectGetsTheFormat() async throws {
        let h = try Harness()
        defer { h.cleanup() }
        #expect(await h.service.handle(message("roda o build pra mim?"), in: channel) == .refused("format"))
        #expect(h.transport.replies.first?.text.contains("kiwibuild v1") == true)
    }

    @Test func refusalsNeverTouchTheMac() async throws {
        let cases: [(KiwiMessage, String)] = [
            (message("kiwibuild v1\nrepo: kiwinotes\ncommit: abc\ncomando: test"), "invalid"),
            (message(trust: "forged"), "unverified"),
            (message(sigOk: false), "unverified"),
            (message(pk: ""), "unverified"),
            (message(age: 31 * 60), "expired"),
            (message(age: -3600), "expired"),
            (message(requestBody.replacingOccurrences(of: "repo: kiwinotes", with: "repo: sideproj")), "unknownRepo"),
            (message(requestBody.replacingOccurrences(of: "comando: test", with: "comando: deploy")), "unknownCommand"),
        ]
        for (msg, code) in cases {
            let h = try Harness()
            defer { h.cleanup() }
            #expect(await h.service.handle(msg, in: channel) == .refused(code))
            #expect(h.fetcher.count == 0, "\(code)")
            #expect(h.auth.asked.isEmpty, "\(code)")
            #expect(h.executor.received.isEmpty, "\(code)")
            #expect(h.transport.replies.count == 1, "\(code)")
        }
    }

    @Test func repoFromAnotherChannel() async throws {
        let h = try Harness()
        defer { h.cleanup() }
        let other = GateChannel(alias: "side-project", handle: "gate", folder: "/tmp")
        #expect(await h.service.handle(message(), in: other) == .refused("wrongChannel"))
    }

    @Test func badCatalog() async throws {
        let h = try Harness(catalogResult: { throw CommandCatalog.LoadError.notRootOwned("/usr/local/etc/kiwibridge/commands.json") })
        defer { h.cleanup() }
        #expect(await h.service.handle(message(), in: channel) == .refused("catalog"))
        #expect(h.transport.replies.first?.text.contains("tem que ser do root") == true)
    }

    @Test func gameModeAnswersWithoutAFinger() async throws {
        let h = try Harness(fetch: .failure(.windowsInGameMode))
        defer { h.cleanup() }
        #expect(await h.service.handle(message(), in: channel) == .refused("gameMode"))
        #expect(h.auth.asked.isEmpty)
        #expect(h.transport.replies.first?.text.contains("modo jogo") == true)
    }

    @Test func commitNotOnWindows() async throws {
        let h = try Harness(fetch: .failure(.commitNotFound))
        defer { h.cleanup() }
        #expect(await h.service.handle(message(), in: channel) == .refused("fetch"))
        #expect(h.auth.asked.isEmpty)
    }

    @Test func fingerSaysNo() async throws {
        let h = try Harness(fingers: [.denied(.canceledByUser)])
        defer { h.cleanup() }
        #expect(await h.service.handle(message(), in: channel) == .refused("denied"))
        #expect(h.executor.received.isEmpty)
        #expect(h.transport.replies.first?.text == "Negado no Mac (cancelado por você). Nada foi rodado.")
    }

    @Test func newAgentNeedsItsOwnFingerFirst() async throws {
        let h = try Harness(fingers: [.approved, .approved], allowed: false)
        defer { h.cleanup() }
        #expect(await h.service.handle(message(), in: channel) == .built(passed: true))
        #expect(h.auth.asked.count == 2)
        #expect(h.auth.asked[0].reason == "autorizar @merry-dolphin (chave vs3M3hLC) a pedir builds pelo canal kiwinotes")
        #expect(h.auth.asked[0].policy == .biometricsOnly)
        #expect(h.allowlist.isAllowed(channel: "kiwinotes", pk: agentKey))
        // Allowed here only, and by key, not by name.
        #expect(!h.allowlist.isAllowed(channel: "side-project", pk: agentKey))
        #expect(!h.allowlist.isAllowed(channel: "kiwinotes", pk: "other-key"))
    }

    @Test func newAgentRefused() async throws {
        let h = try Harness(fingers: [.denied(.timedOut)], allowed: false)
        defer { h.cleanup() }
        #expect(await h.service.handle(message(), in: channel) == .refused("agentDenied"))
        #expect(h.fetcher.count == 0)
        #expect(!h.allowlist.isAllowed(channel: "kiwinotes", pk: agentKey))
    }

    @Test func sameNameNewKeyAsksAgain() async throws {
        let h = try Harness(fingers: [.denied(.canceledByUser)])
        defer { h.cleanup() }
        #expect(await h.service.handle(message(pk: "a-different-key-same-handle"), in: channel) == .refused("agentDenied"))
    }

    @Test func failedBuild() async throws {
        let log = (1...100).map { "line \($0)" }.joined(separator: "\n") + "\n```oops```"
        let h = try Harness(outcome: BuildOutcome(exitCode: 1, duration: .seconds(5), log: log))
        defer { h.cleanup() }
        #expect(await h.service.handle(message(), in: channel) == .built(passed: false))
        let text = try #require(h.transport.replies.last?.text)
        #expect(text.hasPrefix("❌ **falhou** (saída 1)"))
        #expect(text.contains("line 62"))
        #expect(!text.contains("line 61\n"))
        #expect(text.contains("'''oops'''"))
        #expect(text.components(separatedBy: "```").count == 3)  // one block, closed
    }

    @Test func runnerCodesAreExplained() {
        let request = BuildRequest(repo: "kiwinotes", commit: sha, command: "test")
        let checkout = BuildGateService.resultText(
            request: request, argv: ["swift", "test"], outcome: BuildOutcome(exitCode: 66, duration: .seconds(1), log: ""))
        #expect(checkout.hasPrefix("❌ **não rodou** (checkout falhou)"))
        let cut = BuildGateService.resultText(
            request: request, argv: ["swift", "test"], outcome: BuildOutcome(exitCode: 143, timedOut: true, duration: .seconds(1), log: ""))
        #expect(cut.hasPrefix("❌ **cortado por tempo**"))
    }
}

// MARK: - Watcher

@Suite struct GateWatcherTests {
    @Test func startsFromNowThenHandlesOnlyNew() async throws {
        let h = try Harness()
        defer { h.cleanup() }
        let cursors = GateCursorStore(url: URL(fileURLWithPath: "\(h.dir)/cursors.json"))
        h.transport.set("kiwinotes", [message(seq: 90), message(seq: 95)])
        let watcher = GateWatcher(service: h.service, transport: h.transport, channels: [channel], cursorStore: cursors)

        #expect(await watcher.poll(channel))
        #expect(h.executor.received.isEmpty)  // the backlog is never run
        #expect(cursors.load() == ["kiwinotes": 95])

        h.transport.set("kiwinotes", [message(seq: 95), message(seq: 96), message("oi", seq: 97, dm: false)])
        #expect(await watcher.poll(channel))
        #expect(h.executor.received.count == 1)
        #expect(cursors.load() == ["kiwinotes": 97])

        // A restart reads the saved cursor and doesn't run #96 again.
        let again = GateWatcher(service: h.service, transport: h.transport, channels: [channel], cursorStore: cursors)
        #expect(await again.poll(channel))
        #expect(h.executor.received.count == 1)
    }

    @Test func kiwiDown() async throws {
        let h = try Harness()
        defer { h.cleanup() }
        h.transport.failReads(true)
        let problems = LineBox()
        let watcher = GateWatcher(
            service: h.service, transport: h.transport, channels: [channel],
            cursorStore: GateCursorStore(url: URL(fileURLWithPath: "\(h.dir)/c.json")), onProblem: { problems.add($0) })
        #expect(await watcher.poll(channel) == false)
        #expect(problems.all == ["offline"])
    }
}

// MARK: - Process-level pieces with a scripted subprocess

/// Answers by the first argument that matches, and records every spec.
final class ScriptedSubprocess: Subprocess {
    let answers: [(match: String, output: ProcessOutput)]
    private let specs = Mutex<[ProcessSpec]>([])
    init(_ answers: [(String, ProcessOutput)]) { self.answers = answers.map { (match: $0.0, output: $0.1) } }
    var seen: [ProcessSpec] { specs.withLock { $0 } }

    func run(_ spec: ProcessSpec, onLine: (@Sendable (String) -> Void)?) async -> ProcessOutput {
        specs.withLock { $0.append(spec) }
        let all = ([spec.executable] + spec.arguments).joined(separator: " ")
        let output = answers.first { all.contains($0.match) }?.output ?? ProcessOutput(exitCode: 0)
        for line in output.stdout.split(separator: "\n") { onLine?(String(line)) }
        return output
    }
}

@Suite struct SourceMirrorTests {
    func mirror(_ answers: [(String, ProcessOutput)]) throws -> (SourceMirror, ScriptedSubprocess, String) {
        let dir = try tempDir()
        let sub = ScriptedSubprocess(answers)
        return (SourceMirror(root: dir, subprocess: sub), sub, dir)
    }

    @Test func gameModeWhenSshWinFails() async throws {
        let (m, sub, dir) = try mirror([("win true", ProcessOutput(exitCode: 255, stderr: "Connection refused"))])
        defer { try? FileManager.default.removeItem(atPath: dir) }
        await #expect(throws: SourceMirror.FetchError.windowsInGameMode) {
            try await m.fetch(repo: "kiwinotes", source: "code/kiwinotes", commit: sha)
        }
        #expect(sub.seen.count == 1)
    }

    @Test func fetchesPinsAndDescribes() async throws {
        let (m, sub, dir) = try mirror([
            ("log -1", ProcessOutput(exitCode: 0, stdout: "\(sha)\u{0}Fix sync\u{0}Davi\u{0}2026-12-11T19:00:00-03:00\n"))
        ])
        defer { try? FileManager.default.removeItem(atPath: dir) }
        let got = try await m.fetch(repo: "kiwinotes", source: "code/kiwinotes", commit: sha)
        #expect(got == SourceMirror.CommitInfo(sha: sha, subject: "Fix sync", author: "Davi", date: "2026-12-11T19:00:00-03:00"))

        let commands = sub.seen.map { ([$0.executable] + $0.arguments).joined(separator: " ") }
        #expect(commands[0] == "/usr/bin/ssh -o BatchMode=yes -o ConnectTimeout=5 win true")
        #expect(commands[1] == "/usr/bin/git init --quiet --bare \(dir)/kiwinotes.git")
        #expect(commands[2].contains("fetch --quiet --no-tags --prune --force win:code/kiwinotes +refs/heads/*:refs/heads/* +HEAD:refs/kb/windows-head"))
        #expect(commands[2].contains("-c core.hooksPath=/dev/null -c transfer.fsckObjects=true"))
        #expect(sub.seen[2].environment?["GIT_SSH_COMMAND"] == "/usr/bin/ssh -o BatchMode=yes -o ConnectTimeout=5")
        #expect(commands[3].hasSuffix("cat-file -e \(sha)^{commit}"))
        #expect(commands.last!.hasSuffix("update-ref refs/kb/\(sha) \(sha)"))
    }

    @Test func commitMissing() async throws {
        let (m, _, dir) = try mirror([("cat-file", ProcessOutput(exitCode: 128, stderr: "fatal: Not a valid object name"))])
        defer { try? FileManager.default.removeItem(atPath: dir) }
        await #expect(throws: SourceMirror.FetchError.commitNotFound) {
            try await m.fetch(repo: "kiwinotes", source: "code/kiwinotes", commit: sha)
        }
    }

    @Test func fetchFails() async throws {
        let (m, _, dir) = try mirror([(" fetch ", ProcessOutput(exitCode: 128, stderr: "fatal: 'code/x' does not appear to be a git repository\n"))])
        defer { try? FileManager.default.removeItem(atPath: dir) }
        await #expect(throws: SourceMirror.FetchError.fetchFailed("fatal: 'code/x' does not appear to be a git repository")) {
            try await m.fetch(repo: "kiwinotes", source: "code/x", commit: sha)
        }
    }
}

@Suite struct KiwiAndSudoTests {
    @Test func kiwiRunsInTheSeatFolderAsTheGate() async {
        let line =
            #"{"v":1,"from":"merry-dolphin","to":["gate"],"kind":"msg","body":"x","dm":true,"ts":1797033101587,"pk":"abc","sig":"s","seq":532,"sigOk":true,"trust":"verified"}"#
        let sub = ScriptedSubprocess([("log -n 100", ProcessOutput(exitCode: 0, stdout: "\(line)\nnot json\n"))])
        let kiwi = KiwiCLI(kiwiPath: "/k/kiwi", subprocess: sub)
        let seat = GateChannel(alias: "kiwinotes", handle: "gate", folder: "/seats/kiwinotes")

        let messages = try? await kiwi.recent(seat).get()
        #expect(messages?.count == 1)
        #expect(messages?.first?.isVerified == true)
        #expect(messages?.first?.keyPrefix == "abc")
        #expect(sub.seen[0].arguments == ["log", "-n", "100", "--json", "-c", "kiwinotes", "--as", "gate"])
        #expect(sub.seen[0].currentDirectory == "/seats/kiwinotes")

        _ = await kiwi.reply(seat, to: 532, text: "`texto` com $HOME")
        // An argument, never a shell string: backticks and $ go as they are.
        #expect(sub.seen[1].arguments == ["reply", "532", "`texto` com $HOME", "-c", "kiwinotes", "--as", "gate"])
    }

    @Test func parseLogSortsAndSkipsJunk() {
        let a = #"{"from":"a","kind":"msg","ts":1,"seq":5}"#
        let b = #"{"from":"b","kind":"event","ts":2,"seq":3}"#
        #expect(KiwiCLI.parseLog("\(a)\n{broken\n\(b)\n").map(\.seq) == [3, 5])
    }

    @Test func sudoRunsOnlyTheRunnerWithTheJobOnStdin() async throws {
        let sub = ScriptedSubprocess([("kb-run-build", ProcessOutput(exitCode: 0, stdout: "▸ checkout\nok\n"))])
        let lines = LineBox()
        let job = BuildJob(repo: "kiwinotes", commit: sha, command: "test")
        let outcome = await SudoBuildExecutor(subprocess: sub).run(job, timeout: .seconds(60)) { lines.add($0) }

        let spec = try #require(sub.seen.first)
        #expect(spec.executable == "/usr/bin/sudo")
        #expect(spec.arguments == ["-n", "-u", "kiwibuild", "/usr/local/libexec/kiwibridge/kb-run-build"])
        #expect(spec.environment == ["PATH": "/usr/bin:/bin"])
        #expect(try JSONDecoder().decode(BuildJob.self, from: spec.stdin ?? Data()) == job)
        #expect(outcome.passed)
        #expect(lines.all == ["▸ checkout", "ok"])
    }

    @Test func allowlistFileIsPrivate() throws {
        let dir = try tempDir()
        defer { try? FileManager.default.removeItem(atPath: dir) }
        let list = AgentAllowlist(url: URL(fileURLWithPath: "\(dir)/a/agents.json"))
        try list.add(.init(channel: "c", handle: "h", pk: "k"))
        try list.add(.init(channel: "c", handle: "h2", pk: "k"))  // same key: replaced, not doubled
        #expect(list.load().count == 1)
        let mode = try FileManager.default.attributesOfItem(atPath: list.url.path)[.posixPermissions] as? Int
        #expect(mode == 0o600)
    }
}
