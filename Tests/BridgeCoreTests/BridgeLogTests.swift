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

    @Test func aClaudeErrorThatRepeatsTheMessageNeverReachesTheFile() async throws {
        let (log, folder) = try tempLog()
        let work = FileManager.default.temporaryDirectory
        var config = BackgroundSessionsConfig()
        config.macClaudePath = "/opt/claude"
        for said in ["error: unknown command 'segredo marcado da rodada'", "error: 'segredo marc…'"] {
            let runner = LoggedRunner(CallRunner { _ in CommandResult(exitCode: 1, stderr: said) }, log: log)
            for device in [SessionDevice.mac, .windows] {
                let path = device == .mac ? work.path : "C:\\Users\\dev\\x"
                _ = await BackgroundSessions(device: device, config: config, runner: runner)
                    .start(SessionStart(name: "b1", folder: path, prompt: "segredo marcado da rodada"))
            }
        }
        #expect(!contents(folder).contains("segredo"))
        #expect(contents(folder).contains("‹motivo fora do log›"))
        #expect(LogText.command("claude", ["--bg", "--name", "x", "~/segredo"], home: "/Users/dev") == "claude --bg --name ‹1› ‹9›")
        #expect(LogText.kind("Workspace not trusted. Run `claude`") == "pasta não confiada")
        #expect(LogText.kind("--bg with bypassPermissions requires accepting the disclaimer first") == "aviso do modo sem confirmação não aceito")
        #expect(LogText.kind(" \n") == nil)
    }

    @Test(arguments: ["é 1234", "oi 1234\nresto", "1234"]) func aShortMessageAlsoStaysOut(message: String) async throws {
        let (log, folder) = try tempLog()
        var config = BackgroundSessionsConfig()
        config.macClaudePath = "/opt/claude"
        let said = CommandResult(exitCode: 1, stderr: "error: bad '\(message.split(separator: "\n")[0])'")
        let runner = LoggedRunner(CallRunner { _ in said }, log: log)
        for device in [SessionDevice.mac, .windows] {
            let path = device == .mac ? FileManager.default.temporaryDirectory.path : "C:\\Users\\dev\\x"
            _ = await BackgroundSessions(device: device, config: config, runner: runner)
                .start(SessionStart(name: "b1", folder: path, prompt: message))
        }
        #expect(!contents(folder).contains("1234"))
        #expect(contents(folder).components(separatedBy: "‹motivo fora do log›").count == 3)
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

    @Test func theSharedCasesComeOutTheSameAsInTheTauriBridge() throws {
        let tests = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
        let file = tests.appending(path: "shared/log-scrub.tsv")
        let lines = try String(contentsOf: file, encoding: .utf8).split(separator: "\n").dropFirst()
        let rows = lines.map { $0.split(separator: "\t", omittingEmptySubsequences: false) }
        #expect(rows.count >= 19)
        for row in rows {
            try #require(row.count == 3)
            let got = LogText.scrub(String(row[1]), home: String(row[0]))
            #expect(got == String(row[2]), "home \(row[0]), entra \(row[1]), saiu \(got)")
        }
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

    private func oldLog(_ text: String, made: Date) throws -> URL {
        let folder = FileManager.default.temporaryDirectory.appending(path: "bridge-log-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let path = folder.appending(path: "bridge.log").path
        #expect(FileManager.default.createFile(atPath: path, contents: Data(text.utf8)))
        try FileManager.default.setAttributes([.creationDate: made], ofItemAtPath: path)
        return folder
    }

    @Test func anOldFileTurnsOverOnceAndTheNextLinesStayTogether() throws {
        let folder = try oldLog("antes de ontem\n", made: Date().addingTimeInterval(-172_800))
        defer { try? FileManager.default.removeItem(at: folder) }
        let file = LogFile(folder: folder)
        for n in 1...10 { file.append("linha \(n)") }
        #expect(file.files.map(\.lastPathComponent) == ["bridge.log", "bridge.1.log"])
        #expect(try String(contentsOf: file.url, encoding: .utf8) == (1...10).map { "linha \($0)\n" }.joined())
        #expect(try String(contentsOf: folder.appending(path: "bridge.1.log"), encoding: .utf8) == "antes de ontem\n")
    }

    @Test func aFullFileFromBeforeTurnsOverOnceAndTheNextLinesStayTogether() throws {
        let folder = try oldLog(String(repeating: "x", count: 99) + "\n", made: Date())
        defer { try? FileManager.default.removeItem(at: folder) }
        let file = LogFile(folder: folder, maxBytes: 100)
        for n in 1...5 { file.append("linha \(n)") }
        #expect(file.files.map(\.lastPathComponent) == ["bridge.log", "bridge.1.log"])
        #expect(try String(contentsOf: file.url, encoding: .utf8) == (1...5).map { "linha \($0)\n" }.joined())
    }

    @Test func aFileFromTodayGoesOnWhereItStopped() throws {
        let folder = try oldLog("mais cedo\n", made: Date().addingTimeInterval(-3_600))
        defer { try? FileManager.default.removeItem(at: folder) }
        let file = LogFile(folder: folder)
        file.append("agora")
        #expect(file.files.count == 1)
        #expect(try String(contentsOf: file.url, encoding: .utf8) == "mais cedo\nagora\n")
    }
}

@Suite struct TokenFilterTests {
    static let base64 = "Qm9yZ2Vz/aW5mT3JtYXRp+b24xMjM0NTY3OA=="
    static let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"
    static let shortBase64 = "aB3dE5/gH7jK9mN1+pQ="

    @Test(arguments: [base64, jwt, shortBase64, "token=\(base64)", "Bearer \(jwt)."])
    func aTokenGoesAsOneBlock(_ secret: String) {
        let text = LogText.scrub("o kiwi disse: \(secret) e parou", home: "/Users/dev")
        #expect(!text.contains("Qm9y") && !text.contains("eyJ") && !text.contains("aB3d"), "\(text)")
        #expect(!text.contains("aW5m") && !text.contains("dBjf") && !text.contains("gH7j"), "\(text)")
        #expect(text.hasPrefix("o kiwi disse: ") && text.hasSuffix(" e parou"))
    }

    @Test(arguments: [
        "~/code/side-project/Sources/BridgeCore/BridgeLog.swift", "/private/tmp/kb-r-12/notes2024.txt",
        "4c86d518-b982-4015-a022-6f47f914e501", "git bundle T3177-filtro no Windows", "kiwibridge-demo/stay-here.json",
        "status do Windows → 0 em 846 ms", "C:\\code\\side-project\\README.md", "arquivo no Windows: info ~/code/work/web-server/.claude/x1.json",
    ])
    func pathsAndNamesStay(_ text: String) {
        #expect(LogText.scrub(text, home: "/Users/dev") == text)
    }

    @Test(arguments: [
        ("recusado o token 3f9ac2e1b7d04a5e9c8f1b2a3d4e5f60.", "recusado o token ‹32 caracteres›."),
        ("GET https://host/api/seat/3f9ac2e1b7d04a5e9c8f1b2a3d4e5f60 falhou", "GET https://host/api/seat/‹32 caracteres› falhou"),
        ("token kq7zx2lm9pw4rt8vb3nc4hd/aa venceu", "token ‹23 caracteres›/aa venceu"),
        ("o token 3f9ac2e1b7d04a5e9c8f1b2a3d4e5f60 venceu", "o token ‹32 caracteres› venceu"),
        ("token Qm9yZ2VzaWxvcmVuYXRpdmFkZWJ/AbCdEf venceu", "token ‹34 caracteres› venceu"),
    ])
    func aLowercaseTokenStuckToADotOrSlashStillGoes(_ text: String, _ expected: String) {
        #expect(LogText.scrub(text, home: "/Users/dev") == expected)
    }

    @Test func anErrorThatEchoesTheTokenMidSentenceLosesIt() async throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: "bridge-log-\(UUID().uuidString)")
        let log = BridgeLog(file: LogFile(folder: folder), toSystem: false, home: "/Users/dev")
        let fake = CallRunner { _ in
            CommandResult(exitCode: 1, stderr: "erro: o token \(Self.base64) não vale mais; o \(Self.jwt) também não\n")
        }
        _ = await LoggedRunner(fake, log: log).run("/usr/local/bin/kiwi", ["seat", "bind"], timeout: .seconds(1))
        let text = try String(contentsOf: LogFile(folder: folder).url, encoding: .utf8)
        #expect(text.contains("error assentos: kiwi seat bind → saiu com 1"))
        #expect(text.contains("o token ‹\(Self.base64.count) caracteres› não vale mais"))
        #expect(!text.contains("Qm9y") && !text.contains("eyJ"))
    }
}

@Suite struct RoutineLogTests {
    @Test func theRoutineCheckStaysOutOfTheFileUnlessItFails() throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: "bridge-log-\(UUID().uuidString)")
        let log = BridgeLog(file: LogFile(folder: folder), toSystem: false, home: "/Users/dev")
        BridgeLog.$routine.withValue(true) {
            log.write(.debug, .windows, "status do Windows → 0 em 800 ms")
            log.write(.error, .windows, "status do Windows → saiu com 255 em 3.0 s")
            log.write(.info, .ponte, "b1 · começa holdSeat")
        }
        log.write(.debug, .ponte, "git bundle main no Windows → 0 em 2.0 s")
        let text = try String(contentsOf: LogFile(folder: folder).url, encoding: .utf8)
        #expect(!text.contains("→ 0 em 800 ms"))
        #expect(text.contains("error windows: status do Windows → saiu com 255"))
        #expect(text.contains("info ponte: b1 · começa holdSeat"))
        #expect(text.contains("debug ponte: git bundle main no Windows → 0"))
    }
}

@Suite struct AppRunMarkerTests {
    private func marker() -> AppRunMarker {
        AppRunMarker(folder: FileManager.default.temporaryDirectory.appending(path: "bridge-run-\(UUID().uuidString)"))
    }

    @Test func aCleanCloseLeavesNothingToSay() {
        let m = marker()
        #expect(m.opened(pid: 100) == nil)
        m.closed(pid: 100)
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
        m.closing("sinal SIGTERM, vindo de fora (um kill, por exemplo)", pid: 100)
        let line = try #require(m.opened(pid: 101))
        #expect(line.contains("foi fechada por sinal SIGTERM"))
    }

    @Test func anOpeningThatEndsLateLeavesTheRecordOfTheNextOneAlone() {
        let m = marker()
        _ = m.opened(pid: 100)
        _ = m.opened(pid: 200)
        m.closing("sair", pid: 100)
        m.closed(pid: 100)
        #expect(m.read()?.pid == 200)
        #expect(m.read()?.closedBy == nil)
        m.closed(pid: 200)
        #expect(m.read() == nil)
    }
}

private struct AnswerRunner: CommandRunner {
    let answer: CommandResult

    func run(
        _ executable: String, _ arguments: [String], stdin: Data?, timeout: Duration,
        onLine: (@Sendable (String) -> Void)?
    ) async -> CommandResult { answer }
}

@Suite struct ProbeLogTests {
    @Test func aProbeWithTheExpectedCodeIsDebugAndAnyOtherCodeIsAnError() async throws {
        let (log, folder) = try tempLog()
        let pgrep = { (result: CommandResult) in
            log.command("/usr/bin/pgrep", ["-f", "claude --resume x"], hadInput: false, result: result, elapsed: .milliseconds(20))
        }
        await BridgeLog.probe(BridgeLog.notFound) {
            pgrep(CommandResult(exitCode: 1))
            pgrep(CommandResult(exitCode: 2, stderr: "pgrep: bad pattern"))
            pgrep(CommandResult(exitCode: 1, timedOut: true))
        }
        pgrep(CommandResult(exitCode: 1, stderr: "fora da sonda"))
        let text = contents(folder)
        #expect(text.contains("debug app: pgrep -f ‹17› → 1 em 20 ms (esperado)"))
        #expect(text.contains("error app: pgrep -f ‹17› → saiu com 2 em 20 ms: pgrep: bad pattern"))
        #expect(text.contains("error app: pgrep -f ‹17› → passou do tempo"))
        #expect(text.contains("error app: pgrep -f ‹17› → saiu com 1 em 20 ms: fora da sonda"))
    }

    @Test func anExpectedCodeKeepsTheFirstLineOfStderr() async throws {
        let (log, folder) = try tempLog()
        await BridgeLog.probe(BridgeLog.noSuchObject) {
            log.command(
                "/usr/bin/git", ["cat-file", "-e", "abc123"], hadInput: false,
                result: CommandResult(exitCode: 128, stderr: "fatal: not a git repository\nsegunda linha"),
                elapsed: .milliseconds(3))
            log.command(
                "/usr/bin/git", ["cat-file", "-e", "abc123"], hadInput: false,
                result: CommandResult(exitCode: 1), elapsed: .milliseconds(3))
        }
        let text = contents(folder)
        #expect(text.contains("→ 128 em 3 ms (esperado): fatal: not a git repository\n"))
        #expect(text.contains("→ 1 em 3 ms (esperado)\n"))
        #expect(!text.contains("segunda linha"))
        #expect(!text.contains("error "))
    }

    @Test func aProcessThatIsGoneIsDebugOnTheCrossingPath() async throws {
        let (log, folder) = try tempLog()
        let side = MacCrossingSide(runner: LoggedRunner(AnswerRunner(answer: CommandResult(exitCode: 1)), log: log))
        #expect(await side.isClaude(4242) == false)
        let text = contents(folder)
        #expect(text.contains("debug app: ps -p ‹4› -o ‹5› → 1 em 0 ms (esperado)"))
        #expect(!text.contains("error "))
    }
}
