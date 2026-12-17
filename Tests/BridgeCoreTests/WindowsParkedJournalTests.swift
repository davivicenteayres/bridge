import Foundation
import Synchronization
import Testing
@testable import BridgeCore

final class JournalWindows: CommandRunner {
    struct State {
        var file: Data?
        var offline = false
        var failWrite = false
        var dropWrites = false
        var ops: [String] = []
        var commands: [String] = []
        var stdins: [String] = []
    }

    private let state: Mutex<State>

    init(file: Data? = nil) { state = Mutex(State(file: file)) }

    var file: Data? { state.withLock { $0.file } }
    var ops: [String] { state.withLock { $0.ops } }
    var commands: [String] { state.withLock { $0.commands } }
    var stdins: [String] { state.withLock { $0.stdins } }
    func set(_ change: (inout State) -> Void) { state.withLock { change(&$0) } }

    func run(
        _ executable: String, _ arguments: [String], stdin: Data?, timeout: Duration,
        onLine: (@Sendable (String) -> Void)?
    ) async -> CommandResult {
        state.withLock { s in
            if s.offline { return CommandResult(exitCode: 255, stderr: "ssh: connect to host windows: Operation timed out") }
            guard let stdin else { return windowsOn }
            let line = String(decoding: stdin, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines)
            guard let json = Data(base64Encoded: line), let job = try? JSONDecoder().decode([String: String].self, from: json),
                let op = job["op"]
            else { return CommandResult(exitCode: 2, stderr: "pedido desconhecido") }
            s.ops.append(op)
            s.commands.append(arguments.joined(separator: " "))
            s.stdins.append(String(decoding: json, as: UTF8.self))
            switch op {
            case "exists":
                return CommandResult(exitCode: 0, stdout: s.file == nil ? "state=none\r\n" : "state=file\r\n")
            case "read":
                guard let file = s.file else { return CommandResult(exitCode: 0, stdout: "state=none\r\n") }
                return CommandResult(exitCode: 0, stdout: "state=file\r\nbody=\(file.base64EncodedString())\r\n")
            case "write":
                if s.failWrite { return CommandResult(exitCode: 1, stderr: "Acesso negado.") }
                guard let body = job["body"].flatMap({ Data(base64Encoded: $0) }) else { return CommandResult(exitCode: 1) }
                if !s.dropWrites { s.file = body }
                return CommandResult(exitCode: 0, stdout: "sha=\(WindowsParkedJournal.sha256(body).uppercased())\r\n")
            case "clear":
                s.file = nil
                return CommandResult(exitCode: 0)
            default:
                return CommandResult(exitCode: 2, stderr: "pedido desconhecido")
            }
        }
    }
}

let heldToken = "tok-b1-0123456789abcdef"

func parkedOne(_ id: String = "aa11bb22-1111-4222-8333-444455556666") -> ParkedSessions {
    ParkedSessions(
        parkedAt: isoDate("2026-12-16T21:00:00Z"),
        sessions: [
            ParkedSession(
                sessionID: id, shortID: String(id.prefix(8)), name: "side-project-b1", cwd: "C:\\Users\\dev\\code\\side-project",
                seat: ParkedSeat(channel: "side-project", handle: "b1", token: heldToken))
        ])
}

func journal(_ windows: JournalWindows, legacy: ParkedSessionsStore? = nil) -> WindowsParkedJournal {
    WindowsParkedJournal(bridge: WindowsBridge(runner: windows), legacy: legacy)
}

@Suite struct WindowsParkedJournalTests {
    @Test func theJournalIsReadFromTheWindows() async throws {
        let parked = parkedOne()
        let windows = JournalWindows(file: parked.encoded())

        #expect(await journal(windows).presence() == true)
        #expect(try await journal(windows).load() == parked)
        #expect(await journal(JournalWindows()).presence() == false)
        #expect(try await journal(JournalWindows()).load() == nil)
    }

    @Test func askingWhetherItExistsDoesNotBringTheTokenOver() async throws {
        let windows = JournalWindows(file: parkedOne().encoded())

        #expect(await journal(windows).presence() == true)

        #expect(windows.ops == ["exists"])
    }

    @Test func aMoveThatFailsNeverTakesTheOnlyCopyWithIt() throws {
        let script = WindowsParkedJournal.script
        let keepsOnlyAWholeCopy =
            "if ((Test-Path -LiteralPath $t) -and (-not $written -or (Test-Path -LiteralPath $p))) { Remove-Item -LiteralPath $t -Force }"
        #expect(script.contains(keepsOnlyAWholeCopy))
        let closed = try #require(script.range(of: "finally { $f.Close() }\n      $written = $true\n"))
        let moved = try #require(script.range(of: "Move-Item -LiteralPath $t -Destination $p -Force"))
        #expect(closed.upperBound < moved.lowerBound)
        #expect(!WindowsParkedJournal.script.contains("if (Test-Path -LiteralPath $t) { Remove-Item"))
    }

    @Test func aJournalLeftUnderItsTemporaryNameComesBackBeforeAnyAnswer() throws {
        let script = WindowsParkedJournal.script
        #expect(script.contains("if (Test-Path -LiteralPath $p -PathType Leaf) { return }"))
        #expect(script.contains("$all = @(Leftovers | Sort-Object LastWriteTimeUtc -Descending)"))
        #expect(script.contains("Move-Item -LiteralPath $all[0].FullName -Destination $p\n  $all | Select-Object -Skip 1 | Remove-Item -Force"))
        #expect(script.contains("Where-Object { $_.Name -cmatch '^\\.windows-parked\\.json\\.[0-9a-f]{32}$' }"))
        #expect(script.contains("[Guid]::NewGuid().ToString('N')"))
        let exists = try #require(script.range(of: "'exists' {\n    Recover\n"))
        let read = try #require(script.range(of: "'read' {\n    Recover\n"))
        #expect(exists.lowerBound < read.lowerBound)
        #expect(script.contains("Leftovers | Remove-Item -Force"))
        #expect(script.contains("if ((Test-Path -LiteralPath $p) -or (Leftovers)) { exit 7 }"))
    }

    @Test func aSilentWindowsIsNeitherFreeNorParked() async throws {
        let windows = JournalWindows(file: parkedOne().encoded())
        windows.set { $0.offline = true }

        #expect(await journal(windows).presence() == nil)
        await #expect(throws: ParkedSessionsError.windowsSilent("sem conexão")) { try await journal(windows).load() }
        await #expect(throws: ParkedSessionsError.windowsSilent("sem conexão")) { try await journal(windows).save(parkedOne()) }
    }

    @Test func theTokenTravelsOnStdinAndNeverOnTheCommandLine() async throws {
        let windows = JournalWindows()
        let parked = parkedOne()

        try await journal(windows).save(parked)

        #expect(windows.file == parked.encoded())
        #expect(windows.ops == ["write"])
        #expect(windows.stdins.allSatisfy { !$0.isEmpty })
        #expect(windows.commands.allSatisfy { !$0.contains(heldToken) && !$0.contains(parked.encoded()?.base64EncodedString() ?? "-") })
        #expect(Set(windows.commands).count == 1)
    }

    @Test func aWriteTheWindowsDidNotKeepIsAnError() async throws {
        let windows = JournalWindows()
        windows.set { $0.failWrite = true }
        await #expect(throws: ParkedSessionsError.unwritable(WindowsParkedJournal.place + ": Acesso negado.")) {
            try await journal(windows).save(parkedOne())
        }
    }

    @Test func clearRemovesTheWindowsJournalAndTheOldMacOne() async throws {
        let legacy = try tempParkedStore()
        try legacy.save(parkedOne())
        let windows = JournalWindows(file: parkedOne().encoded())

        try await journal(windows, legacy: legacy).clear()

        #expect(windows.file == nil)
        #expect(!legacy.exists)
    }

    @Test func theScriptLocksTheFileToTheUserAndNeverLoosensIt() {
        let script = WindowsParkedJournal.script
        #expect(script.contains("$sec.SetAccessRuleProtection($true, $false)"))
        #expect(script.contains("$sec.SetOwner($sid)"))
        #expect(script.contains("FileSystemAccessRule($sid, 'FullControl', 'Allow')"))
        #expect(script.contains("[IO.FileMode]::CreateNew"))
        #expect(script.contains("Join-Path $env:APPDATA 'KiwiBridge\\game-mode'"))
        #expect(!script.contains("Set-Acl") && !script.contains("icacls"))
    }
}

@Suite struct WindowsJournalMigrationTests {
    @Test func theMacJournalMovesOnceAndOnlyAfterTheCopyChecksOut() async throws {
        let legacy = try tempParkedStore()
        let parked = parkedOne()
        try legacy.save(parked)
        let windows = JournalWindows()

        #expect(try await journal(windows, legacy: legacy).load() == parked)

        #expect(windows.ops == ["read", "write", "read"])
        #expect(windows.file == parked.encoded())
        #expect(!legacy.exists)
        #expect(try await journal(windows, legacy: legacy).load() == parked)
        #expect(windows.ops == ["read", "write", "read", "read"])
    }

    @Test func aFailedCopyLeavesTheMacJournalWhereItWas() async throws {
        let legacy = try tempParkedStore()
        let parked = parkedOne()
        try legacy.save(parked)
        let windows = JournalWindows()
        windows.set { $0.failWrite = true }

        #expect(try await journal(windows, legacy: legacy).load() == parked)

        #expect(legacy.exists)
        #expect(try legacy.load() == parked)
        #expect(await journal(windows, legacy: legacy).presence() == true)
    }

    @Test func aCopyThatDoesNotReadBackLeavesTheMacJournal() async throws {
        let legacy = try tempParkedStore()
        try legacy.save(parkedOne())
        let windows = JournalWindows()
        windows.set { $0.dropWrites = true }

        _ = try await journal(windows, legacy: legacy).load()

        #expect(windows.ops == ["read", "write", "read"])
        #expect(legacy.exists)
    }

    @Test func whenBothExistTheWindowsWinsAndTheMacOneIsLeftAlone() async throws {
        let legacy = try tempParkedStore()
        let old = parkedOne("ee55ff66-1111-4222-8333-444455556666")
        try legacy.save(old)
        let current = parkedOne()
        let windows = JournalWindows(file: current.encoded())

        #expect(try await journal(windows, legacy: legacy).load() == current)

        #expect(windows.ops == ["read"])
        #expect(try legacy.load() == old)
    }

    @Test func aSilentWindowsMigratesNothing() async throws {
        let legacy = try tempParkedStore()
        try legacy.save(parkedOne())
        let windows = JournalWindows()
        windows.set { $0.offline = true }

        await #expect(throws: ParkedSessionsError.windowsSilent("sem conexão")) { try await journal(windows, legacy: legacy).load() }

        #expect(legacy.exists)
        #expect(windows.ops.isEmpty)
    }
}

@Suite struct WindowsJournalStatusTests {
    @Test func aSilentJournalLeavesTheModeUnknown() async throws {
        let windows = JournalWindows(file: parkedOne().encoded())
        var config = BridgeConfig()
        config.parkedStore = journal(windows)
        #expect(await WindowsBridge(config: config, runner: windows).status().mode == .game)

        config.parkedStore = WindowsParkedJournal(bridge: WindowsBridge(runner: OnlyStatus()), legacy: nil)
        let status = await WindowsBridge(config: config, runner: OnlyStatus()).status()
        #expect(status.windows == .reachable)
        #expect(status.mode == .unknown)
    }

    @Test func aSilentJournalClosesNoHistoryEntry() async throws {
        let history = GameHistoryStore(url: try tempParkedStore().url.deletingLastPathComponent().appending(path: "history.json"))
        defer { try? FileManager.default.removeItem(at: history.url.deletingLastPathComponent()) }
        let open = GameModeSession(id: "open", startedAt: isoDate("2026-12-16T20:00:00Z"), endedAt: nil, agents: [])
        try history.save([open])
        var config = BridgeConfig()
        config.historyStore = history
        config.parkedStore = WindowsParkedJournal(bridge: WindowsBridge(runner: OnlyStatus()), legacy: nil)

        let read = await WindowsBridge(config: config, runner: OnlyStatus()).gameHistory()

        #expect(read.sessions == [open])
    }
}

struct OnlyStatus: CommandRunner {
    func run(
        _ executable: String, _ arguments: [String], stdin: Data?, timeout: Duration,
        onLine: (@Sendable (String) -> Void)?
    ) async -> CommandResult {
        stdin == nil ? windowsOn : CommandResult(exitCode: 255, stderr: "ssh: connect to host windows: Connection reset")
    }
}
