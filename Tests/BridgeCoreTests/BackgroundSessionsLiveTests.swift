import Foundation
import TestSupport
import Testing
@testable import BridgeCore

@Suite(.enabled(if: ProcessInfo.processInfo.environment["KIWIBRIDGE_LIVE"] == "1"), .serialized)
struct BackgroundSessionsLiveTests {
    let tag = String(UUID().uuidString.prefix(8)).lowercased()

    @Test func windowsStartListStopResume() async throws {
        let bridge = WindowsBridge()
        let made = await bridge.ssh(
            bridge.config.windowsHost,
            PowerShell.commandLine("$d = Join-Path $env:TEMP 'kb-bg-\(tag)'; New-Item -ItemType Directory -Path $d | Out-Null; $d"),
            timeout: .seconds(30))
        let folder = try #require(PowerShell.lines(made.stdout).last)
        var shortID = ""
        var failure: (any Error)?
        let transcript: @Sendable (String) async -> String? = { sessionID in
            let script = """
                $f = Get-ChildItem (Join-Path $env:USERPROFILE '.claude\\projects') -Directory -Filter '*kb-bg-\(tag)*' | ForEach-Object { Join-Path $_.FullName '\(sessionID).jsonl' } | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
                foreach ($line in [IO.File]::ReadAllLines($f, [Text.Encoding]::UTF8)) {
                  $o = $line | ConvertFrom-Json
                  if ($o.type -eq 'user') {
                    $c = $o.message.content
                    if ($c -isnot [string]) { $c = ($c | Where-Object { $_.type -eq 'text' } | Select-Object -First 1).text }
                    [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($c)); break
                  }
                }
                """
            let result = await bridge.ssh(bridge.config.windowsHost, PowerShell.commandLine(script), timeout: .seconds(30))
            return PowerShell.lines(result.stdout).last.flatMap { Data(base64Encoded: $0) }.map { String(decoding: $0, as: UTF8.self) }
        }
        do { try await roundTrip(BackgroundSessions(device: .windows), folder: folder, transcript: transcript) { shortID = $0 } } catch {
            failure = error
        }
        let cleanup = """
            if ('\(shortID)') { & claude.exe stop '\(shortID)' 2>$null | Out-Null; & claude.exe rm '\(shortID)' 2>$null | Out-Null }
            Remove-Item -LiteralPath '\(folder)' -Recurse -Force -ErrorAction SilentlyContinue
            Get-ChildItem (Join-Path $env:USERPROFILE '.claude\\projects') -Directory -Filter '*kb-bg-\(tag)*' | Remove-Item -Recurse -Force
            "left=" + (Test-Path -LiteralPath '\(folder)')
            """
        let cleaned = await bridge.ssh(bridge.config.windowsHost, PowerShell.commandLine(cleanup), timeout: .seconds(60))
        #expect(PowerShell.keyValues(cleaned.stdout)["left"] == "False")
        if let failure { throw failure }
    }

    @Test func macStartListStopResume() async throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: "kb-bg-\(tag)").resolvingSymlinksInPath()
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        var shortID = ""
        var failure: (any Error)?
        let transcript: @Sendable (String) async -> String? = { sessionID in
            let projects = FileManager.default.homeDirectoryForCurrentUser.appending(path: ".claude/projects")
            let dirs = (try? FileManager.default.contentsOfDirectory(atPath: projects.path)) ?? []
            guard let dir = dirs.first(where: { $0.contains("kb-bg-\(tag)") }),
                let text = try? String(contentsOf: projects.appending(path: "\(dir)/\(sessionID).jsonl"), encoding: .utf8)
            else { return nil }
            for line in text.split(separator: "\n") {
                if let entry = try? JSONDecoder().decode(TranscriptLine.self, from: Data(line.utf8)), entry.type == "user" { return entry.message?.text }
            }
            return nil
        }
        do { try await roundTrip(BackgroundSessions(device: .mac), folder: folder.path, transcript: transcript) { shortID = $0 } } catch {
            failure = error
        }
        if !shortID.isEmpty {
            for verb in ["stop", "rm"] {
                _ = await LimitedRunner().run(
                    "/bin/zsh", ["-l", "-c", "\"$0\" \(verb) \(shortID) >/dev/null 2>&1", BackgroundSessionsConfig.findClaude()], timeout: .seconds(30))
            }
        }
        try? FileManager.default.removeItem(at: folder)
        let projects = FileManager.default.homeDirectoryForCurrentUser.appending(path: ".claude/projects")
        for dir in (try? FileManager.default.contentsOfDirectory(atPath: projects.path)) ?? [] where dir.hasSuffix("kb-bg-\(tag)") {
            try? FileManager.default.removeItem(at: projects.appending(path: dir))
        }
        if let failure { throw failure }
    }

    func roundTrip(
        _ bg: BackgroundSessions, folder: String, transcript: (String) async -> String?, started: (String) -> Void
    ) async throws {
        let name = "kb-live-\(tag)"
        let filler = String(repeating: "ação ünïcode \"aspas\" $HOME `crase` \\barra\\ ", count: 70)
        let prompt = "Responda só \"ok\". O resto é enchimento do teste da Bridge: \(filler)"
        #expect(prompt.count > 3000)
        let (opened, took) = try await WallClock.time {
            try await bg.start(
                SessionStart(name: name, folder: folder, prompt: prompt, options: ["--model", ModelList.inCode.argument(.haiku)])
            ).get()
        }
        started(opened.shortID)
        #expect(took < .seconds(45))
        #expect(opened.name == name && !opened.isCopy)

        let session = try #require(await waitFor(bg, opened.shortID) { $0.state == .done || $0.state == .blocked })
        #expect(session.name == name)
        #expect(session.kind == .background)
        #expect(session.cwd.lowercased().hasSuffix("kb-bg-\(tag)"))
        let sessionID = try #require(session.sessionID)
        #expect(await transcript(sessionID) == prompt)

        #expect(await bg.stop(opened.shortID) == nil)
        _ = try #require(await waitFor(bg, opened.shortID) { !$0.isAlive })

        let resumed = try await bg.resume(SessionResume(sessionID: sessionID, message: "Responda só \"de novo\".")).get()
        #expect(resumed.shortID == opened.shortID && !resumed.isCopy)
        let back = try #require(await waitFor(bg, opened.shortID) { $0.isAlive && ($0.state == .done || $0.state == .blocked) })
        #expect(back.sessionID == sessionID)
        #expect(await bg.resume(SessionResume(sessionID: sessionID, message: "oi")) == .failure(.stillRunning(sessionID)))
        #expect(await bg.stop(opened.shortID) == nil)
    }

    func waitFor(_ bg: BackgroundSessions, _ shortID: String, _ ready: (BackgroundSession) -> Bool) async -> BackgroundSession? {
        for _ in 0..<60 {
            let list = await bg.list()
            if let found = list.sessions.first(where: { $0.shortID == shortID }), ready(found) { return found }
            try? await Task.sleep(for: .seconds(2))
        }
        return nil
    }
}

struct TranscriptLine: Decodable {
    struct Message: Decodable {
        struct Part: Decodable {
            var type: String
            var text: String?
        }

        var text: String?

        enum CodingKeys: String, CodingKey { case content }

        init(from decoder: any Decoder) throws {
            let container = try decoder.container(keyedBy: CodingKeys.self)
            if let plain = try? container.decode(String.self, forKey: .content) {
                text = plain
            } else {
                text = try container.decode([Part].self, forKey: .content).first { $0.type == "text" }?.text
            }
        }
    }

    var type: String?
    var message: Message?
}
