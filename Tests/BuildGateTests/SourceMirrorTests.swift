import BridgeCore
import Foundation
import Synchronization
import Testing

@testable import BuildGate
@testable import BuildGateCore

func realGit(_ args: [String], in dir: String) async -> ProcessOutput {
    await SpawnSubprocess().run(
        ProcessSpec(
            "/usr/bin/git", ["-C", dir] + args,
            environment: [
                "PATH": "/usr/bin:/bin", "HOME": NSTemporaryDirectory(), "GIT_CONFIG_NOSYSTEM": "1",
                "GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@t", "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@t",
            ],
            timeout: .seconds(60)))
}

final class FakeWindowsSource: WindowsSource {
    let home: String
    let unreachable: Bool
    let extraLines: [String]
    private let state = Mutex<[String]>([])
    var log: [String] { state.withLock { $0 } }

    init(home: String, unreachable: Bool = false, extraLines: [String] = []) {
        self.home = home
        self.unreachable = unreachable
        self.extraLines = extraLines
    }

    func note(_ s: String) { state.withLock { $0.append(s) } }

    func mirrorBundle(source: String, haves: [String], to path: String) async -> CommandResult {
        note("mirror haves=\(haves.count)")
        if unreachable { return CommandResult(exitCode: 255, stderr: "ssh: connect to host windows port 22: Operation timed out") }
        let src = "\(home)/\(source)"
        guard FileManager.default.fileExists(atPath: src) else { return CommandResult(exitCode: 126, stderr: "a pasta do repo não existe no Windows") }
        let refs = await realGit(["for-each-ref", "--format=%(objectname) %(refname)", "refs/heads/"], in: src)
        guard refs.succeeded else { return CommandResult(exitCode: WindowsCommands.notARepo, stderr: refs.stderr) }
        let listed = refs.stdout.split(separator: "\n").map { "branch=\($0)" } + extraLines
        let out = listed.joined(separator: "\r\n") + "\r\n"
        var not: [String] = []
        for have in haves where await realGit(["cat-file", "-e", "\(have)^{commit}"], in: src).succeeded { not.append("^\(have)") }
        let count = await realGit(["rev-list", "--count", "--branches"] + not, in: src)
        guard count.succeeded else { return CommandResult(exitCode: 5, stdout: out, stderr: count.stderr) }
        if count.stdout.trimmingCharacters(in: .whitespacesAndNewlines) == "0" { return CommandResult(exitCode: WindowsCommands.nothingNew, stdout: out) }
        note("bundle excluded=\(not.count)")
        try? FileManager.default.createDirectory(atPath: ("\(home)/\(path)" as NSString).deletingLastPathComponent, withIntermediateDirectories: true)
        let made = await realGit(["bundle", "create", "\(home)/\(path)", "--branches"] + not, in: src)
        return made.succeeded ? CommandResult(exitCode: 0, stdout: out) : CommandResult(exitCode: 5, stdout: out, stderr: made.stderr)
    }

    func download(_ path: String, to local: String, replace: Bool) async -> Result<WindowsFiles.RemoteFile?, WindowsFiles.Problem> {
        note("download")
        let fm = FileManager.default
        guard let data = fm.contents(atPath: "\(home)/\(path)") else { return .success(nil) }
        if fm.fileExists(atPath: local), !replace { return .failure(.exists(local)) }
        try? fm.createDirectory(atPath: (local as NSString).deletingLastPathComponent, withIntermediateDirectories: true)
        guard fm.createFile(atPath: local, contents: data) else { return .failure(.failed("cópia")) }
        return .success(WindowsFiles.RemoteFile(sha256: "", size: data.count))
    }

    func remove(_ path: String) async -> WindowsFiles.Problem? {
        note("remove")
        try? FileManager.default.removeItem(atPath: "\(home)/\(path)")
        return nil
    }
}

struct MirrorWorld {
    let root: String
    let home: String
    var repo: String { "\(home)/code/side-project" }
    var mirror: String { "\(root)/mirrors/side-project.git" }

    init() async throws {
        root = try tempDir()
        home = "\(root)/windows"
        try FileManager.default.createDirectory(atPath: repo, withIntermediateDirectories: true)
        _ = await realGit(["init", "-q", "-b", "main"], in: repo)
        _ = try await commit("um")
    }

    func commit(_ message: String, on branch: String? = nil) async throws -> String {
        if let branch { _ = await realGit(["checkout", "-q", "-B", branch], in: repo) }
        try Data(message.utf8).write(to: URL(fileURLWithPath: "\(repo)/\(message).txt"))
        _ = await realGit(["add", "-A"], in: repo)
        _ = await realGit(["commit", "-qm", message], in: repo)
        return await realGit(["rev-parse", "HEAD"], in: repo).stdout.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    func gitWindows(_ args: [String]) async -> ProcessOutput { await realGit(args, in: repo) }

    func mirrorRefs() async -> [String: String] {
        let out = await realGit(["for-each-ref", "--format=%(refname) %(objectname)"], in: mirror).stdout
        var refs: [String: String] = [:]
        for line in out.split(separator: "\n") {
            let p = line.split(separator: " ")
            refs[String(p[0])] = String(p[1])
        }
        return refs
    }

    func source(_ windows: FakeWindowsSource) -> SourceMirror { SourceMirror(root: "\(root)/mirrors", windows: windows) }

    func leftovers() -> [String] {
        let fm = FileManager.default
        let incoming = (try? fm.contentsOfDirectory(atPath: "\(root)/mirrors/.incoming")) ?? []
        let remote = (try? fm.contentsOfDirectory(atPath: "\(home)/.kiwibridge")) ?? []
        return incoming + remote
    }
}

@Suite struct SourceMirrorTests {
    @Test func theFirstFetchBringsEveryBranchAndPinsTheCommit() async throws {
        let w = try await MirrorWorld()
        defer { try? FileManager.default.removeItem(atPath: w.root) }
        let main = await w.gitWindows(["rev-parse", "main"]).stdout.trimmingCharacters(in: .whitespacesAndNewlines)
        let fix = try await w.commit("conserto", on: "t12/fix")
        let windows = FakeWindowsSource(home: w.home)

        let info = try await w.source(windows).fetch(repo: "side-project", source: "code/side-project", commit: fix)
        #expect(info.sha == fix && info.subject == "conserto" && info.author == "t")
        #expect(await w.mirrorRefs() == ["refs/heads/main": main, "refs/heads/t12/fix": fix, "refs/kb/\(fix)": fix])
        #expect(windows.log == ["mirror haves=0", "bundle excluded=0", "download", "remove"])
        #expect(w.leftovers().isEmpty)
    }

    @Test func laterFetchesCarryOnlyWhatIsMissingOrNothing() async throws {
        let w = try await MirrorWorld()
        defer { try? FileManager.default.removeItem(atPath: w.root) }
        let one = await w.gitWindows(["rev-parse", "main"]).stdout.trimmingCharacters(in: .whitespacesAndNewlines)
        let windows = FakeWindowsSource(home: w.home)
        _ = try await w.source(windows).fetch(repo: "side-project", source: "code/side-project", commit: one)
        let two = try await w.commit("dois")

        let again = FakeWindowsSource(home: w.home)
        #expect(try await w.source(again).fetch(repo: "side-project", source: "code/side-project", commit: two).sha == two)
        #expect(again.log == ["mirror haves=1", "bundle excluded=1", "download", "remove"])
        #expect(await w.mirrorRefs()["refs/heads/main"] == two)

        let idle = FakeWindowsSource(home: w.home)
        #expect(try await w.source(idle).fetch(repo: "side-project", source: "code/side-project", commit: two).sha == two)
        #expect(idle.log == ["mirror haves=1"])
        #expect(w.leftovers().isEmpty)
    }

    @Test func aBranchGoneFromTheWindowsLeavesTheMirrorButKeepsTheBuildPin() async throws {
        let w = try await MirrorWorld()
        defer { try? FileManager.default.removeItem(atPath: w.root) }
        let fix = try await w.commit("conserto", on: "t12/fix")
        _ = try await w.source(FakeWindowsSource(home: w.home)).fetch(repo: "side-project", source: "code/side-project", commit: fix)
        _ = await w.gitWindows(["checkout", "-q", "main"])
        _ = await w.gitWindows(["branch", "-qD", "t12/fix"])
        let main = try await w.commit("outro")

        _ = try await w.source(FakeWindowsSource(home: w.home)).fetch(repo: "side-project", source: "code/side-project", commit: main)
        let refs = await w.mirrorRefs()
        #expect(refs["refs/heads/t12/fix"] == nil)
        #expect(refs["refs/kb/\(fix)"] == fix)
        #expect(!refs.keys.contains { $0.hasPrefix("refs/kb-incoming/") })

        await #expect(throws: SourceMirror.FetchError.commitNotFound) {
            try await w.source(FakeWindowsSource(home: w.home)).fetch(repo: "side-project", source: "code/side-project", commit: fix)
        }
    }

    @Test func dirtyBranchLinesFromTheWindowsNeverBecomeRefs() async throws {
        let w = try await MirrorWorld()
        defer { try? FileManager.default.removeItem(atPath: w.root) }
        let main = await w.gitWindows(["rev-parse", "main"]).stdout.trimmingCharacters(in: .whitespacesAndNewlines)
        let windows = FakeWindowsSource(
            home: w.home,
            extraLines: ["branch=\(main) refs/heads/../../config", "branch=\(main) refs/kb/\(main)", "branch=\(main) refs/heads/-x", "branch=xyz refs/heads/y"])
        _ = try await w.source(windows).fetch(repo: "side-project", source: "code/side-project", commit: main)
        #expect(await w.mirrorRefs() == ["refs/heads/main": main, "refs/kb/\(main)": main])
    }

    @Test func aCommitOffEveryBranchIsNotFoundAndNothingIsPinned() async throws {
        let w = try await MirrorWorld()
        defer { try? FileManager.default.removeItem(atPath: w.root) }
        let loose = try await w.commit("solto")
        _ = await w.gitWindows(["reset", "-q", "--hard", "HEAD~1"])
        await #expect(throws: SourceMirror.FetchError.commitNotFound) {
            try await w.source(FakeWindowsSource(home: w.home)).fetch(repo: "side-project", source: "code/side-project", commit: loose)
        }
        #expect(await w.mirrorRefs()["refs/kb/\(loose)"] == nil)
    }

    @Test func theWindowsOutOfReachAndAMissingFolderAreSaidPlainly() async throws {
        let w = try await MirrorWorld()
        defer { try? FileManager.default.removeItem(atPath: w.root) }
        await #expect(throws: SourceMirror.FetchError.windowsUnreachable) {
            try await w.source(FakeWindowsSource(home: w.home, unreachable: true)).fetch(repo: "side-project", source: "code/side-project", commit: sha)
        }
        await #expect(throws: SourceMirror.FetchError.fetchFailed("a pasta do repo não existe no Windows")) {
            try await w.source(FakeWindowsSource(home: w.home)).fetch(repo: "side-project", source: "code/outro", commit: sha)
        }
        let windows = FakeWindowsSource(home: w.home)
        await #expect(throws: SourceMirror.FetchError.commitNotFound) {
            try await w.source(windows).fetch(repo: "side-project", source: "code/side-project", commit: "HEAD")
        }
        #expect(windows.log.isEmpty)
    }
}
