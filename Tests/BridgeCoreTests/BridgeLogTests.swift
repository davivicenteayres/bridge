import Foundation
import Testing
@testable import BridgeCore

private let seatToken = "s3atT0ken_9f8e7d6c5b4a3210zyxw"
private let inviteCode = "kq7Zx2Lm9Pw4Rt8Vb3Nc"
private let invite = "Entre no canal side-project: kiwi join \(inviteCode)"

private func tempLog() throws -> (BridgeLog, URL) {
    let folder = FileManager.default.temporaryDirectory.appending(path: "bridge-log-\(UUID().uuidString)")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    return (BridgeLog(file: LogFile(folder: folder), toSystem: false, home: "/Users/dev"), folder)
}

private func contents(_ folder: URL) -> String {
    let file = LogFile(folder: folder)
    return file.files.compactMap { try? String(contentsOf: $0, encoding: .utf8) }.joined()
}

@Suite struct BridgeLogTests {
    @Test func tokenAndInviteNeverReachTheLog() async throws {
        let (log, folder) = try tempLog()
        let work = FileManager.default.temporaryDirectory.appending(path: "bridge-log-work-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: work, withIntermediateDirectories: true)
        let fake = CallRunner { _ in
            let doing = BridgeLog.context?.text ?? ""
            if doing.contains("seat hold") { return CommandResult(exitCode: 0, stdout: "assento segurado\n\(seatToken)\n") }
            if doing.contains("seat bind") { return CommandResult(exitCode: 1, stderr: "token \(seatToken) recusado") }
            return Sample.started
        }
        let runner = LoggedRunner(fake, log: log)

        var config = BackgroundSessionsConfig()
        config.macClaudePath = "/opt/claude"
        for device in [SessionDevice.mac, .windows] {
            let sessions = BackgroundSessions(device: device, config: config, runner: runner)
            let folderPath = device == .mac ? work.path : "C:\\Users\\dev\\code\\side-project"
            _ = await sessions.start(SessionStart(name: "side-project-b1", folder: folderPath, prompt: invite))
        }
        let windows = LiveNativeWindows(runner: runner)
        _ = await windows.kiwi(["seat", "hold", "--as", "b1"], in: "C:\\Users\\dev\\code\\side-project", token: nil)
        _ = await windows.kiwi(["seat", "bind", "--as", "b1"], in: "C:\\Users\\dev\\code\\side-project", token: seatToken)

        #expect(fake.recorded.count >= 4)
        #expect(fake.recorded.contains { $0.arguments.contains(invite) || ($0.stdin.map { String(decoding: $0, as: UTF8.self) } ?? "").contains(inviteCode) })
        let text = contents(folder)
        #expect(!text.isEmpty)
        #expect(!text.contains(seatToken))
        #expect(!text.contains(inviteCode))
        #expect(!text.contains("kiwi join"))
        #expect(!text.contains("\\Users\\dev"))
        #expect(text.contains("debug sessoes: claude --bg --name ‹15› ‹\(invite.count)› no Mac → 0"))
        #expect(text.contains("debug sessoes: claude --bg --name ‹15› ‹\(invite.count)› no Windows (com entrada) → 0"))
        #expect(text.contains("debug assentos: kiwi seat hold --as ‹2› no Windows (com entrada) → 0"))
        #expect(text.contains("error assentos: kiwi seat bind --as ‹2› no Windows (com entrada) → saiu com 1"))
        #expect(text.contains("token ‹\(seatToken.count) caracteres› recusado"))
    }

    @Test func aCrossingErrorWithTheTokenIsScrubbed() throws {
        let (log, folder) = try tempLog()
        let (level, line) = CrossingLog.line(
            .returned(.failed(.holdSeat, "não consegui devolver o assento: \(seatToken)"), undoProblems: ["kiwi disse \(seatToken)"]))
        log.write(level, .ponte, "b1 · \(line)")
        let text = contents(folder)
        #expect(level == .error)
        #expect(text.contains("error ponte: b1 · não atravessou"))
        #expect(!text.contains(seatToken))
    }

    @Test func aCommandKeepsItsShapeAndLosesItsValues() {
        let line = LogText.command(
            "/usr/local/bin/kiwi", ["seat", "bind", "--harness", "claude", "--session", "4c86d518-b982-4015-a022-6f47f914e501", invite],
            home: "/Users/dev")
        #expect(line == "kiwi seat bind --harness ‹6› --session 4c86d518-b982-4015-a022-6f47f914e501 ‹\(invite.count)›")
        #expect(
            LogText.command("/usr/bin/ssh", ["windows", "powershell", "-EncodedCommand", "SQBuAHYAbwBrAGUA"], home: "/Users/dev")
                == "ssh windows powershell -EncodedCommand ‹16›")
        #expect(
            LogText.command("/usr/bin/git", ["-C", "/Users/dev/code/side-project", "status"], home: "/Users/dev")
                == "git -C ~/code/side-project ‹6›")
        #expect(LogText.command("/opt/claude", ["--name=\(inviteCode)"], home: "/Users/dev") == "claude --name=‹…›")
    }

    @Test func pathsLoseThePersonsName() {
        let text = LogText.scrub("em /Users/dev/code e C:\\Users\\dev\\code e /Users/outra/x e /home/dev/y", home: "/Users/dev")
        #expect(text == "em ~/code e %USERPROFILE%\\code e /Users/‹pessoa›/x e /home/‹pessoa›/y")
    }

    @Test func plainWordsAndSessionIDsStay() {
        let text = LogText.scrub("mac-win-sync-code personal-projects 4c86d518-b982-4015-a022-6f47f914e501", home: "/Users/dev")
        #expect(text == "mac-win-sync-code personal-projects 4c86d518-b982-4015-a022-6f47f914e501")
    }

    @Test func aFailedCommandSaysHowItEnded() throws {
        let (log, folder) = try tempLog()
        log.command(
            "/usr/bin/ssh", ["windows", "kb"], hadInput: true, result: CommandResult(exitCode: 255, stderr: "Connection refused\nmore"),
            elapsed: .milliseconds(1500))
        log.command("/opt/claude", ["agents"], hadInput: false, result: CommandResult(exitCode: 0, timedOut: true), elapsed: .seconds(8))
        let text = contents(folder)
        #expect(text.contains("error windows: ssh windows kb (com entrada) → saiu com 255 em 1.5 s: Connection refused"))
        #expect(!text.contains("more"))
        #expect(text.contains("error sessoes: claude agents → passou do tempo em 8.0 s"))
    }

    @Test func theFileTurnsOverBySizeAndKeepsThree() throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: "bridge-log-\(UUID().uuidString)")
        let file = LogFile(folder: folder, maxBytes: 100, keep: 3)
        for n in 0..<20 { file.append("linha \(n) " + String(repeating: "x", count: 30)) }
        let names = try FileManager.default.contentsOfDirectory(atPath: folder.path).sorted()
        #expect(names == ["bridge.1.log", "bridge.2.log", "bridge.3.log", "bridge.log"])
        let current = try String(contentsOf: file.url, encoding: .utf8)
        #expect(current.contains("linha 19"))
        #expect(current.utf8.count <= 100)
        let attributes = try FileManager.default.attributesOfItem(atPath: file.url.path)
        #expect((attributes[.posixPermissions] as? NSNumber)?.intValue == 0o600)
    }

    @Test func theFileTurnsOverAfterADay() throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: "bridge-log-\(UUID().uuidString)")
        let file = LogFile(folder: folder, maxBytes: 1_000_000, keep: 3, maxAge: 60)
        file.append("ontem")
        file.append("hoje", now: Date().addingTimeInterval(120))
        #expect(try String(contentsOf: file.url, encoding: .utf8) == "hoje\n")
        #expect(try String(contentsOf: folder.appending(path: "bridge.1.log"), encoding: .utf8) == "ontem\n")
    }
}

@Suite struct AppRunMarkerTests {
    private func marker() -> AppRunMarker {
        AppRunMarker(folder: FileManager.default.temporaryDirectory.appending(path: "bridge-run-\(UUID().uuidString)"))
    }

    @Test func aCleanCloseLeavesNothingToSay() {
        let m = marker()
        #expect(m.opened(pid: 100) == nil)
        m.closed()
        #expect(m.opened(pid: 101) == nil)
    }

    @Test func anOpeningAfterACrashSaysSo() throws {
        let m = marker()
        _ = m.opened(pid: 100, now: Date(timeIntervalSince1970: 0))
        let line = try #require(m.opened(pid: 101))
        #expect(line.contains("pid 100"))
        #expect(line.contains("não fechou direito"))
        #expect(m.read()?.pid == 101)
    }

    @Test func aSignalIsRememberedForTheNextOpening() throws {
        let m = marker()
        _ = m.opened(pid: 100)
        m.closing("sinal SIGTERM, vindo de fora (um kill, por exemplo)")
        let line = try #require(m.opened(pid: 101))
        #expect(line.contains("foi fechada por sinal SIGTERM"))
    }
}
