import Foundation
import Testing

@testable import BridgeCore
@testable import BuildGate

@Suite(.enabled(if: ProcessInfo.processInfo.environment["KIWIBRIDGE_LIVE"] == "1"), .serialized)
struct SourceMirrorLiveTests {
    let tag = String(UUID().uuidString.prefix(8)).lowercased()

    @Test func theGateMirrorsATestRepoFromTheWindowsWithoutWSL() async throws {
        let bridge = WindowsBridge()
        let commands = WindowsCommands(bridge: bridge)
        let files = WindowsFiles(bridge: bridge)
        let source = ".kiwibridge/live-\(tag)/repo"
        let root = try tempDir()
        defer { try? FileManager.default.removeItem(atPath: root) }
        let gate = SourceMirror(root: root, windows: LiveWindowsSource(bridge: bridge))
        let identity = ["-c", "user.name=dev", "-c", "user.email=dev@example.invalid", "-c", "commit.gpgsign=false"]
        func git(_ args: [String]) async -> String {
            await commands.run(.git, ["-C", source] + args, in: nil).stdout.trimmingCharacters(in: .whitespacesAndNewlines)
        }
        func mirrorRef(_ ref: String) async -> String {
            await realGit(["rev-parse", "-q", "--verify", ref], in: "\(root)/side-project.git").stdout.trimmingCharacters(in: .whitespacesAndNewlines)
        }
        var failure: (any Error)?
        do {
            #expect(await commands.run(.git, ["init", "-q", "-b", "main", source], in: nil).succeeded)
            _ = await git(identity + ["commit", "-q", "--allow-empty", "-m", "base"])
            _ = await git(["checkout", "-q", "-b", "t1-fix"])
            _ = await git(identity + ["commit", "-q", "--allow-empty", "-m", "conserto"])
            let fix = await git(["rev-parse", "HEAD"])

            let info = try await gate.fetch(repo: "side-project", source: source, commit: fix)
            #expect(info.sha == fix && info.subject == "conserto")
            #expect(await mirrorRef("refs/heads/t1-fix") == fix)
            #expect(try await gate.fetch(repo: "side-project", source: source, commit: fix).sha == fix)

            _ = await git(["checkout", "-q", "main"])
            _ = await git(["branch", "-q", "-D", "t1-fix"])
            _ = await git(identity + ["commit", "-q", "--allow-empty", "-m", "depois"])
            let main = await git(["rev-parse", "HEAD"])
            #expect(try await gate.fetch(repo: "side-project", source: source, commit: main).sha == main)
            #expect(await mirrorRef("refs/heads/t1-fix").isEmpty)
            #expect(await mirrorRef("refs/kb/\(fix)") == fix)
            await #expect(throws: SourceMirror.FetchError.commitNotFound) { try await gate.fetch(repo: "side-project", source: source, commit: fix) }
            await #expect(throws: SourceMirror.FetchError.fetchFailed("a pasta do repo não existe no Windows")) {
                try await gate.fetch(repo: "side-project", source: ".kiwibridge/live-\(tag)/none", commit: main)
            }
        } catch {
            failure = error
        }
        #expect(await files.removeFolder(".kiwibridge/live-\(tag)") == nil)
        let left = await bridge.ssh(
            bridge.config.windowsHost,
            PowerShell.commandLine(
                "$k = Join-Path $env:USERPROFILE '.kiwibridge'; if ((Test-Path $k) -and -not (Get-ChildItem -Force $k)) { Remove-Item $k }; 'left=' + (Test-Path $k)"
            ),
            timeout: .seconds(30))
        #expect(PowerShell.keyValues(left.stdout)["left"] == "False")
        if let failure { throw failure }
    }
}
