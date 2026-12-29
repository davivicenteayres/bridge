import Foundation
import Testing
@testable import BridgeCore

@Suite(.enabled(if: ProcessInfo.processInfo.environment["KIWIBRIDGE_LIVE"] == "1"), .serialized)
struct AutoAcceptLiveTests {
    let tag = String(UUID().uuidString.prefix(8)).lowercased()
    let settings = #"{"permissions":{"allow":["Bash(echo oi)"]}}"#

    func sessions(_ device: SessionDevice, trusting: Bool) -> BackgroundSessions {
        var config = BackgroundSessionsConfig()
        config.accepts = trusting ? [.trustFolder] : []
        return BackgroundSessions(device: device, config: config)
    }

    func request(_ folder: String) -> SessionStart {
        SessionStart(name: "kb-trust-\(tag)", folder: folder, prompt: "Responda só \"ok\".", options: ["--model", ModelList.inCode.argument(.haiku)])
    }

    func openTwice(on device: SessionDevice, folder: String, started: (String) -> Void) async throws {
        let refused = await sessions(device, trusting: false).start(request(folder))
        guard case .failure(let error) = refused else {
            if case .success(let opened) = refused { started(opened.shortID) }
            Issue.record("a pasta nova já era confiável")
            return
        }
        #expect(SessionLaunch.needsTrust(error))

        let opened = try await sessions(device, trusting: true).start(request(folder)).get()
        started(opened.shortID)
        #expect(opened.name == "kb-trust-\(tag)")
        #expect(await sessions(device, trusting: false).stop(opened.shortID) == nil)
    }

    @Test func macTrustsANewRepoThatBringsItsOwnPermissions() async throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: "kb-trust-\(tag)").resolvingSymlinksInPath()
        try FileManager.default.createDirectory(at: folder.appending(path: ".claude"), withIntermediateDirectories: true)
        try Data(settings.utf8).write(to: folder.appending(path: ".claude/settings.json"))
        #expect(try await TestProcess.run("/usr/bin/git", ["init", "-q", folder.path]).status == 0)
        var shortID = ""
        var failure: (any Error)?
        do { try await openTwice(on: .mac, folder: folder.path) { shortID = $0 } } catch { failure = error }
        let claude = BackgroundSessionsConfig.findClaude()
        if !shortID.isEmpty {
            for verb in ["stop", "rm"] {
                _ = await LimitedRunner().run("/bin/zsh", ["-l", "-c", "\"$0\" \(verb) \(shortID) >/dev/null 2>&1", claude], timeout: .seconds(30))
            }
        }
        _ = await LimitedRunner().run("/bin/zsh", ["-l", "-c", "\"$0\" purge -y \"$1\" >/dev/null 2>&1", claude, folder.path], timeout: .seconds(30))
        try? FileManager.default.removeItem(at: folder)
        if let failure { throw failure }
    }

    @Test func windowsTrustsANewRepoThatBringsItsOwnPermissions() async throws {
        let bridge = WindowsBridge()
        let make = """
            $d = Join-Path $env:USERPROFILE 'kb-trust-\(tag)'
            New-Item -ItemType Directory -Path (Join-Path $d '.claude') | Out-Null
            [IO.File]::WriteAllText((Join-Path $d '.claude\\settings.json'), '\(settings)')
            git -C $d init -q
            $d
            """
        let made = await bridge.ssh(bridge.config.windowsHost, PowerShell.commandLine(make), timeout: .seconds(30))
        let folder = try #require(PowerShell.lines(made.stdout).last)
        var shortID = ""
        var failure: (any Error)?
        do { try await openTwice(on: .windows, folder: folder) { shortID = $0 } } catch { failure = error }
        let cleanup = """
            if ('\(shortID)') { & claude.exe stop '\(shortID)' 2>$null | Out-Null; & claude.exe rm '\(shortID)' 2>$null | Out-Null }
            & claude.exe purge -y '\(folder)' 2>$null | Out-Null
            Remove-Item -LiteralPath '\(folder)' -Recurse -Force -ErrorAction SilentlyContinue
            "left=" + (Test-Path -LiteralPath '\(folder)')
            """
        let cleaned = await bridge.ssh(bridge.config.windowsHost, PowerShell.commandLine(cleanup), timeout: .seconds(60))
        #expect(PowerShell.keyValues(cleaned.stdout)["left"] == "False")
        if let failure { throw failure }
    }
}
