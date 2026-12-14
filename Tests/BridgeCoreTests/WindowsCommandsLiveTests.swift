import Foundation
import Testing

@testable import BridgeCore

@Suite(.enabled(if: ProcessInfo.processInfo.environment["KIWIBRIDGE_LIVE"] == "1"), .serialized)
struct WindowsCommandsLiveTests {
    let tag = String(UUID().uuidString.prefix(8)).lowercased()

    @Test func gitRunsNativeAndTheBundleCarriesOnlyWhatIsMissing() async throws {
        let bridge = WindowsBridge()
        let commands = WindowsCommands(bridge: bridge)
        let files = WindowsFiles(bridge: bridge)
        let folder = ".kiwibridge/live-\(tag)"
        let mac = NSTemporaryDirectory() + "kb-wincmd-live-\(tag)"
        try FileManager.default.createDirectory(atPath: mac, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(atPath: mac) }
        let big = WindowsFilesTests.bytes(3 << 20)
        #expect(FileManager.default.createFile(atPath: "\(mac)/big.bin", contents: big))
        #expect(FileManager.default.createFile(atPath: "\(mac)/small.txt", contents: Data("pequena\r\n".utf8)))
        let identity = ["-c", "user.name=dev", "-c", "user.email=dev@example.invalid", "-c", "commit.gpgsign=false"]
        var failure: (any Error)?
        do {
            #expect(await commands.run(.git, ["init", "-q", "-b", "main", "\(folder)/repo"], in: nil).succeeded)
            let top = await commands.run(.git, ["-C", "\(folder)/repo", "rev-parse", "--show-toplevel"], in: nil)
            let repo = top.stdout.trimmingCharacters(in: .whitespacesAndNewlines).replacingOccurrences(of: "/", with: "\\")
            #expect(WindowsCommands.folderProblem(repo) == nil, "\(repo)")

            #expect(await files.upload("\(mac)/big.bin", to: "\(folder)/repo/big.bin", replace: false) == nil)
            #expect(await commands.run(.git, ["add", "-A"], in: repo).succeeded)
            #expect(await commands.run(.git, identity + ["commit", "-q", "-m", "base"], in: repo).succeeded)
            let base = await commands.run(.git, ["rev-parse", "HEAD"], in: repo).stdout.trimmingCharacters(in: .whitespacesAndNewlines)
            #expect(await commands.run(.git, ["checkout", "-q", "-b", "t1-fix"], in: repo).succeeded)
            #expect(await files.upload("\(mac)/small.txt", to: "\(folder)/repo/small.txt", replace: false) == nil)
            #expect(await commands.run(.git, ["add", "-A"], in: repo).succeeded)
            #expect(await commands.run(.git, identity + ["commit", "-q", "-m", "a pequena"], in: repo).succeeded)
            let tip = await commands.run(.git, ["rev-parse", "HEAD"], in: repo).stdout.trimmingCharacters(in: .whitespacesAndNewlines)

            let empty = await commands.run(.git, ["hash-object", "--stdin"], in: repo)
            #expect(empty.stdout.trimmingCharacters(in: .whitespacesAndNewlines) == "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391")
            #expect(await commands.run(.git, ["merge-base", "--is-ancestor", tip, base], in: repo).exitCode == 1)
            #expect(await commands.run(.git, ["status"], in: repo + "\\none").exitCode == WindowsCommands.folderMissing)
            let kiwi = await commands.run(.kiwi, ["--version"], in: nil)
            #expect(kiwi.succeeded || kiwi.exitCode == WindowsCommands.programMissing, "\(kiwi.exitCode)")

            let full = await commands.bundle(folder: repo, branch: "t1-fix", haves: [], to: "\(folder)/full.bundle")
            #expect(LiveCrossingOps.fields(full.stdout)["tip"] == [tip], "\(full.stderr)")
            let part = await commands.bundle(folder: repo, branch: "t1-fix", haves: [base, String(repeating: "0", count: 40)], to: "\(folder)/part.bundle")
            #expect(LiveCrossingOps.fields(part.stdout)["excluded"] == ["1"], "\(part.stderr)")
            let fullSize = try #require(try await files.info("\(folder)/full.bundle").get()).size
            let partSize = try #require(try await files.info("\(folder)/part.bundle").get()).size
            #expect(partSize * 10 < fullSize, "\(partSize) \(fullSize)")

            #expect(try await files.download("\(folder)/full.bundle", to: "\(mac)/full.bundle", replace: false).get() != nil)
            let cloned = try await TestProcess.run("/usr/bin/git", ["clone", "-q", "-b", "t1-fix", "\(mac)/full.bundle", "\(mac)/clone"], errorsIntoOut: true)
            #expect(cloned.status == 0, "\(cloned.out)")
            #expect(FileManager.default.contents(atPath: "\(mac)/clone/big.bin") == big)

            let clone = "\(mac)/clone"
            let env = [
                "GIT_CONFIG_GLOBAL": "/dev/null", "GIT_AUTHOR_NAME": "dev", "GIT_AUTHOR_EMAIL": "dev@example.invalid",
                "GIT_COMMITTER_NAME": "dev", "GIT_COMMITTER_EMAIL": "dev@example.invalid",
            ]
            let back = try await TestProcess.run(
                "/bin/sh",
                [
                    "-c",
                    "echo volta > v.txt && git add v.txt && git commit -qm volta && git bundle create ../volta.bundle refs/heads/t1-fix ^\(tip) && git rev-parse HEAD",
                ],
                in: clone, environment: env, errorsIntoOut: true)
            #expect(back.status == 0, "\(back.out)")
            let newTip = String(back.out.split(whereSeparator: \.isNewline).last ?? "")
            #expect(await files.upload("\(mac)/volta.bundle", to: "\(folder)/volta.bundle", replace: false) == nil)
            let ref = "refs/kiwibridge/chegada/live-\(tag)"
            let fetched = await commands.fetchBundle(folder: repo, bundle: "\(folder)/volta.bundle", branch: "t1-fix", into: ref)
            #expect(fetched.succeeded, "\(fetched.stderr)")
            #expect(await commands.run(.git, ["rev-parse", ref], in: repo).stdout.trimmingCharacters(in: .whitespacesAndNewlines) == newTip)

            #expect(await commands.isRunning(pid: 4) == true)
            #expect(await commands.isRunning(pid: 2_147_483_644) == false)
        } catch {
            failure = error
        }
        #expect(await files.removeFolder(folder) == nil)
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
