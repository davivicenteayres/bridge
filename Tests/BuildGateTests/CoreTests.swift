import Foundation
import Synchronization
import Testing
@testable import BuildGateCore

let sha = "3f2a9c1e0b4d5f6a7b8c9d0e1f2a3b4c5d6e7f80"

@Suite struct BuildRequestTests {
    @Test func plainRequest() {
        let body = "kiwibuild v1\nrepo: kiwinotes\ncommit: \(sha)\ncomando: test\ntask: T12\nbranch: t12-fix"
        #expect(BuildRequest.parse(body) == .request(BuildRequest(repo: "kiwinotes", commit: sha, command: "test", task: "T12", branch: "t12-fix")))
    }

    @Test func fencedWithAliasesAndUppercaseSha() {
        let body = "```text\nKiwibuild v1\n  repo: kiwi-channels \nsha: \(sha.uppercased())\ncommand: test\n```"
        #expect(BuildRequest.parse(body) == .request(BuildRequest(repo: "kiwi-channels", commit: sha, command: "test")))
    }

    @Test(arguments: ["oi, pode rodar o build?", "", "kiwibuild v2\nrepo: x"])
    func notARequest(body: String) {
        #expect(BuildRequest.parse(body) == .notARequest)
    }

    @Test(arguments: [
        "kiwibuild v1\nrepo: kiwinotes\ncommit: \(sha)",  // no command
        "kiwibuild v1\nrepo: kiwinotes\ncommit: 3f2a9c1\ncomando: test",  // short sha
        "kiwibuild v1\nrepo: ../etc\ncommit: \(sha)\ncomando: test",  // path
        "kiwibuild v1\nrepo: Kiwinotes\ncommit: \(sha)\ncomando: test",  // uppercase repo
        "kiwibuild v1\nrepo: kiwinotes\ncommit: \(sha)\ncomando: swift test",  // a command line
        "kiwibuild v1\nrepo: kiwinotes\ncommit: \(sha)\ncomando: test\nrun: rm -rf /",  // unknown key
        "kiwibuild v1\nrepo: kiwinotes\nrepo: other\ncommit: \(sha)\ncomando: test",  // twice
        "kiwibuild v1\nrepo: kiwinotes\ncommit: \(sha)\ncomando: test\ntask: 12",  // bad task
        "kiwibuild v1\nrepo: kiwinotes\ncommit: \(sha)\ncomando: test\nbranch: --upload-pack=x",
        "kiwibuild v1\nrepo kiwinotes",  // no colon
    ])
    func invalid(body: String) {
        guard case .invalid = BuildRequest.parse(body) else {
            Issue.record("esperava inválido: \(body)")
            return
        }
    }

    @Test func jobValidation() {
        #expect(BuildJob(repo: "kiwinotes", commit: sha, command: "test").isValid)
        #expect(!BuildJob(repo: "kiwinotes", commit: "HEAD", command: "test").isValid)
        #expect(!BuildJob(repo: "a..b", commit: sha, command: "test").isValid)
        #expect(!BuildJob(repo: "kiwinotes", commit: sha, command: "-x").isValid)
    }
}

func catalog(channel: String = "kiwinotes", commands: [String: [String]] = ["test": ["swift", "test"]], timeoutMinutes: Int? = nil) -> CommandCatalog {
    CommandCatalog(repos: ["kiwinotes": .init(channel: channel, source: "code/kiwinotes", timeoutMinutes: timeoutMinutes, commands: commands)])
}

@Suite struct CommandCatalogTests {
    @Test func lookup() {
        let c = catalog()
        #expect(c.lookup(repo: "kiwinotes", command: "test", channel: "kiwinotes") == .found(c.repos["kiwinotes"]!, argv: ["swift", "test"]))
        #expect(c.lookup(repo: "other", command: "test", channel: "kiwinotes") == .unknownRepo)
        #expect(c.lookup(repo: "kiwinotes", command: "test", channel: "sideproj") == .wrongChannel(expected: "kiwinotes"))
        #expect(c.lookup(repo: "kiwinotes", command: "build", channel: "kiwinotes") == .unknownCommand(available: ["test"]))
        // The runner doesn't know the channel and doesn't need to.
        #expect(c.lookup(repo: "kiwinotes", command: "test", channel: nil) == .found(c.repos["kiwinotes"]!, argv: ["swift", "test"]))
    }

    @Test func problems() {
        #expect(catalog().problem == nil)
        #expect(catalog(commands: [:]).problem != nil)
        #expect(catalog(commands: ["test": []]).problem != nil)
        #expect(catalog(commands: ["test": ["./run.sh"]]).problem != nil)  // relative path: the repo decides
        #expect(catalog(commands: ["test": ["/bin/sh", "-c", "x"]]).problem == nil)
        #expect(catalog(commands: ["Test": ["swift"]]).problem != nil)
        var bad = catalog()
        bad.repos["kiwinotes"]!.source = "../secrets"
        #expect(bad.problem != nil)
        bad.repos["kiwinotes"]!.source = "/home/dev/code"
        #expect(bad.problem != nil)
        #expect(CommandCatalog(version: 2, repos: [:]).problem != nil)
    }

    @Test func timeoutIsClamped() {
        #expect(catalog().repos["kiwinotes"]!.timeout == .seconds(20 * 60))
        #expect(catalog(timeoutMinutes: 0).repos["kiwinotes"]!.timeout == .seconds(60))
        #expect(catalog(timeoutMinutes: 999).repos["kiwinotes"]!.timeout == .seconds(120 * 60))
    }

    @Test func loadWithoutRootCheck() throws {
        let dir = try tempDir()
        defer { try? FileManager.default.removeItem(atPath: dir) }
        let path = "\(dir)/commands.json"
        try JSONEncoder().encode(catalog()).write(to: URL(fileURLWithPath: path))
        #expect(try CommandCatalog.load(path: path, requireRoot: false) == catalog())
    }

    /// The lists in scripts/ are what `install-build-gate.sh --commands` puts in place as root.
    @Test(arguments: ["commands.example.json", "commands.kb-smoke.json"])
    func shippedListsAreValid(file: String) throws {
        let scripts = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appending(path: "../../scripts").standardized
        let catalog = try CommandCatalog.load(path: scripts.appending(path: file).path, requireRoot: false)
        #expect(!catalog.repos.isEmpty)
    }

    @Test func kbSmokeOnlyFromThisChannel() throws {
        let scripts = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appending(path: "../../scripts").standardized
        let catalog = try CommandCatalog.load(path: scripts.appending(path: "commands.kb-smoke.json").path, requireRoot: false)
        #expect(catalog.lookup(repo: "kb-smoke", command: "test", channel: "mac-win-sync-code") == .found(catalog.repos["kb-smoke"]!, argv: ["swift", "test"]))
        #expect(catalog.lookup(repo: "kb-smoke", command: "test", channel: "kiwinotes") == .wrongChannel(expected: "mac-win-sync-code"))
    }

    @Test func fileOwnedByOwnerIsRefused() throws {
        let dir = try tempDir()
        defer { try? FileManager.default.removeItem(atPath: dir) }
        let path = "\(dir)/commands.json"
        try JSONEncoder().encode(catalog()).write(to: URL(fileURLWithPath: path))
        #expect(throws: CommandCatalog.LoadError.notRootOwned(path)) { try CommandCatalog.load(path: path) }
    }

    @Test func rootOwnedChainPassesTheOwnerCheck() {
        // /private/etc/hosts and every folder above it are root's and not group/other-writable,
        // so the only complaint left is that it isn't our JSON.
        #expect {
            try CommandCatalog.load(path: "/private/etc/hosts")
        } throws: { error in
            if case .invalid = error as? CommandCatalog.LoadError { return true }
            return false
        }
    }

    @Test func symlinkedFolderIsRefused() {
        // /etc is a symlink to /private/etc.
        #expect(throws: CommandCatalog.LoadError.notRootOwned("/etc")) { try CommandCatalog.load(path: "/etc/hosts") }
    }

    @Test func missing() {
        #expect(throws: CommandCatalog.LoadError.missing("/nonexistent/commands.json")) {
            try CommandCatalog.load(path: "/nonexistent/commands.json")
        }
    }
}

@Suite struct SpawnSubprocessTests {
    let spawn = SpawnSubprocess(killGrace: .seconds(1))

    @Test func stdinCwdAndEnvironment() async throws {
        let dir = try tempDir()
        defer { try? FileManager.default.removeItem(atPath: dir) }
        let result = await spawn.run(
            ProcessSpec(
                "/bin/sh", ["-c", "cat; pwd -P; echo \"$ONLY\"; echo \"${HOME:-none}\""],
                environment: ["ONLY": "this"], currentDirectory: dir, stdin: Data("from stdin\n".utf8), timeout: .seconds(10)))
        #expect(result.succeeded)
        let real = String(cString: realpath(dir, nil))
        #expect(result.stdout == "from stdin\n\(real)\nthis\nnone\n")
    }

    @Test func exitCodeAndStderr() async {
        let result = await spawn.run(ProcessSpec("/bin/sh", ["-c", "echo oops >&2; exit 3"], timeout: .seconds(10)))
        #expect(result.exitCode == 3)
        #expect(result.stderr == "oops\n")
        #expect(!result.succeeded)
    }

    @Test func linesAsTheyCome() async {
        let lines = LineBox()
        _ = await spawn.run(ProcessSpec("/bin/sh", ["-c", "echo one; echo two >&2; printf three"], timeout: .seconds(10))) { lines.add($0) }
        #expect(Set(lines.all) == ["one", "two", "three"])
    }

    @Test func timeoutKillsTheWholeGroup() async {
        // The background child keeps stdout open: only killing the group lets this return early.
        let clock = ContinuousClock()
        let start = clock.now
        let result = await spawn.run(ProcessSpec("/bin/sh", ["-c", "sleep 30 & sleep 30"], timeout: .milliseconds(500)))
        #expect(result.timedOut)
        #expect(clock.now - start < .seconds(10))
    }

    @Test func cancelKills() async {
        let clock = ContinuousClock()
        let start = clock.now
        let task = Task { await spawn.run(ProcessSpec("/bin/sleep", ["30"], timeout: .seconds(60))) }
        try? await Task.sleep(for: .milliseconds(300))
        task.cancel()
        let result = await task.value
        #expect(result.exitCode == 128 + SIGTERM)
        #expect(clock.now - start < .seconds(10))
    }

    @Test func launchError() async {
        let result = await spawn.run(ProcessSpec("/nonexistent/tool", timeout: .seconds(5)))
        #expect(result.launchError != nil)
        #expect(!result.succeeded)
    }

    @Test func childThatIgnoresStdinDoesNotBreakUs() async {
        let big = Data(repeating: 65, count: 1 << 20)
        let result = await spawn.run(ProcessSpec("/usr/bin/true", stdin: big, timeout: .seconds(10)))
        #expect(result.succeeded)
    }

    @Test func outputIsCappedKeepingTheEnd() async {
        let small = SpawnSubprocess(maxOutputBytes: 1000)
        let result = await small.run(ProcessSpec("/bin/sh", ["-c", "seq 1 5000"], timeout: .seconds(10)))
        #expect(result.stdout.utf8.count <= 1000)
        #expect(result.stdout.hasSuffix("4999\n5000\n"))
    }
}

/// End to end with real git and the real spawner, as the current user.
@Suite struct BuildRunnerTests {
    struct Fixture {
        let root: String
        let mirrorRoot: String
        let workRoot: String
        let catalogPath: String
        let commit: String

        func runner() -> BuildRunner {
            BuildRunner(
                paths: .init(mirrorRoot: mirrorRoot, workRoot: workRoot, catalogPath: catalogPath, requireRootCatalog: false),
                home: root)
        }

        func job(_ command: String = "show", commit: String? = nil) -> Data {
            do {
                return try JSONEncoder().encode(BuildJob(repo: "kiwinotes", commit: commit ?? self.commit, command: command))
            } catch {
                Issue.record(error)
                return Data()
            }
        }
    }

    func git(_ args: [String], in dir: String? = nil) async throws -> String {
        let result = await SpawnSubprocess().run(
            ProcessSpec(
                "/usr/bin/git", args,
                environment: [
                    "PATH": "/usr/bin:/bin", "HOME": NSTemporaryDirectory(),
                    "GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@t", "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@t",
                ], currentDirectory: dir, timeout: .seconds(30)))
        guard result.succeeded else { throw KiwiTestError(result.stderr) }
        return result.stdout.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    func fixture(pin: Bool = true) async throws -> Fixture {
        let root = try tempDir()
        let source = "\(root)/source"
        try FileManager.default.createDirectory(atPath: source, withIntermediateDirectories: true)
        _ = try await git(["init", "-q", "-b", "main"], in: source)
        try Data("first\n".utf8).write(to: URL(fileURLWithPath: "\(source)/file.txt"))
        _ = try await git(["add", "."], in: source)
        _ = try await git(["commit", "-q", "-m", "first"], in: source)
        let commit = try await git(["rev-parse", "HEAD"], in: source)
        try Data("second\n".utf8).write(to: URL(fileURLWithPath: "\(source)/file.txt"))
        _ = try await git(["commit", "-q", "-am", "second"], in: source)

        let mirrorRoot = "\(root)/mirrors"
        _ = try await git(["clone", "-q", "--bare", source, "\(mirrorRoot)/kiwinotes.git"])
        if pin { _ = try await git(["-C", "\(mirrorRoot)/kiwinotes.git", "update-ref", "refs/kb/\(commit)", commit]) }

        let catalogPath = "\(root)/commands.json"
        let c = catalog(commands: [
            "show": ["/bin/sh", "-c", "cat file.txt; echo \"home=$HOME\"; test ! -e leftover && echo clean"],
            "fail": ["/bin/sh", "-c", "echo bad; exit 7"],
            "missing": ["no-such-program-kb"],
        ])
        try JSONEncoder().encode(c).write(to: URL(fileURLWithPath: catalogPath))
        return Fixture(root: root, mirrorRoot: mirrorRoot, workRoot: "\(root)/work", catalogPath: catalogPath, commit: commit)
    }

    @Test func runsTheExactCommitInAFreshClone() async throws {
        let f = try await fixture()
        defer { try? FileManager.default.removeItem(atPath: f.root) }
        // Left by an earlier build: must be gone.
        try FileManager.default.createDirectory(atPath: "\(f.workRoot)/kiwinotes", withIntermediateDirectories: true)
        try Data().write(to: URL(fileURLWithPath: "\(f.workRoot)/kiwinotes/leftover"))

        let lines = LineBox()
        let code = await f.runner().run(stdin: f.job()) { lines.add($0) }
        #expect(code == 0, "\(lines.all)")
        #expect(lines.all.contains("first"))  // the requested commit, not the newer "second"
        #expect(lines.all.contains("home=\(f.root)"))
        #expect(lines.all.contains("clean"))
    }

    @Test func commandExitCodeComesBack() async throws {
        let f = try await fixture()
        defer { try? FileManager.default.removeItem(atPath: f.root) }
        #expect(await f.runner().run(stdin: f.job("fail")) { _ in } == 7)
    }

    @Test func unpinnedCommitIsNotCheckedOut() async throws {
        let f = try await fixture(pin: false)
        defer { try? FileManager.default.removeItem(atPath: f.root) }
        #expect(await f.runner().run(stdin: f.job()) { _ in } == BuildRunner.Code.checkoutFailed.rawValue)
    }

    @Test func refusesWhatIsNotOnTheList() async throws {
        let f = try await fixture()
        defer { try? FileManager.default.removeItem(atPath: f.root) }
        let runner = f.runner()
        #expect(await runner.run(stdin: f.job("build")) { _ in } == BuildRunner.Code.badJob.rawValue)
        #expect(await runner.run(stdin: Data("not json".utf8)) { _ in } == BuildRunner.Code.badJob.rawValue)
        #expect(await runner.run(stdin: f.job(commit: "HEAD")) { _ in } == BuildRunner.Code.badJob.rawValue)
        #expect(await runner.run(stdin: Data(repeating: 32, count: 5000)) { _ in } == BuildRunner.Code.badJob.rawValue)
        #expect(await runner.run(stdin: f.job("missing")) { _ in } == BuildRunner.Code.commandNotFound.rawValue)
    }

    @Test func catalogMustBeRootsForReal() async throws {
        let f = try await fixture()
        defer { try? FileManager.default.removeItem(atPath: f.root) }
        let strict = BuildRunner(paths: .init(mirrorRoot: f.mirrorRoot, workRoot: f.workRoot, catalogPath: f.catalogPath), home: f.root)
        #expect(await strict.run(stdin: f.job()) { _ in } == BuildRunner.Code.badCatalog.rawValue)
    }

    @Test func resolveUsesFixedPath() {
        #expect(BuildRunner.resolve("sh") == "/bin/sh")
        #expect(BuildRunner.resolve("/bin/sh") == "/bin/sh")
        #expect(BuildRunner.resolve("/nonexistent/x") == nil)
        #expect(BuildRunner.resolve("sh", path: "/nonexistent") == nil)
    }
}

// MARK: - Helpers

struct KiwiTestError: Error, CustomStringConvertible {
    let description: String
    init(_ description: String) { self.description = description }
}

final class LineBox: Sendable {
    private let lines = Mutex<[String]>([])
    func add(_ line: String) { lines.withLock { $0.append(line) } }
    var all: [String] { lines.withLock { $0 } }
}

func tempDir() throws -> String {
    let dir = FileManager.default.temporaryDirectory.appending(path: "kb-gate-\(UUID().uuidString)").path
    try FileManager.default.createDirectory(atPath: dir, withIntermediateDirectories: true)
    return dir
}
