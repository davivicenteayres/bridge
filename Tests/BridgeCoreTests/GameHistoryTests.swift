import Foundation
import Testing
@testable import BridgeCore

/// What the history script prints for a WSL with one finished game mode and one still waiting.
///
/// Game mode 1: down at 18:00 (-03:00), restored at 18:40:05.
/// - b1 came back with the same Claude session (pane block:n1).
/// - rev came back, but a `/clear` gave its new pane another session: matched by folder + args.
/// - exp never came back; its only record is from before the game mode.
/// Game mode 2: down at 21:00, no restore yet; b1 is waiting.
let historyOutput = CommandResult(
    exitCode: 0,
    stdout: """
        S snapshot.restored-20261211-184005.json {"ts":"2026-12-11T18:00:00-03:00","agents":[\
        {"pid":11,"block":"block:a","session_id":"s-b1","cwd":"/home/dev/code/kiwinotes","args":"b1","rex_session":"kiwinotes","rex_window":"b1"},\
        {"pid":12,"block":"block:b","session_id":"s-rev","cwd":"/home/dev/code/kiwinotes","args":"rev","rex_session":"kiwinotes","rex_window":"rev"},\
        {"pid":13,"block":"block:c","session_id":"s-exp","cwd":"/home/dev/code/side-project","args":"exp","rex_session":"","rex_window":""}]}
        S snapshot.json {"ts":"2026-12-11T21:00:00-03:00","agents":[\
        {"pid":21,"block":"block:n1","session_id":"s-b1","cwd":"/home/dev/code/kiwinotes","args":"b1","rex_session":"kiwinotes","rex_window":"b1"}]}
        B {"block":"block:a","session_id":"s-b1","cwd":"/home/dev/code/kiwinotes","source":"startup","args":"b1","ts":"2026-12-11T09:00:00-03:00"}
        B {"block":"block:c","session_id":"s-exp","cwd":"/home/dev/code/side-project","source":"startup","args":"exp","ts":"2026-12-11T10:00:00-03:00"}
        B {"block":"block:n1","session_id":"s-b1","cwd":"/home/dev/code/kiwinotes","source":"resume","args":"b1","ts":"2026-12-11T18:40:07-03:00"}
        B {"block":"block:n2","session_id":"s-new","cwd":"/home/dev/code/kiwinotes","source":"clear","args":"rev","ts":"2026-12-11T19:12:00-03:00"}
        B not json
        __end__

        """)

func isoDate(_ text: String) -> Date { WindowsBridge.parseISODate(text)! }

func tempStore() -> GameHistoryStore {
    GameHistoryStore(
        url: FileManager.default.temporaryDirectory
            .appending(path: "kiwibridge-tests-\(UUID().uuidString)/game-history.json"))
}

@Suite struct GameHistoryParseTests {
    @Test func finishedGameMode() throws {
        let parsed = WindowsBridge.parseHistory(historyOutput)
        #expect(parsed.reachedLinux)
        #expect(parsed.problems.isEmpty)
        #expect(parsed.sessions.count == 2)

        let finished = try #require(parsed.sessions.last)
        #expect(finished.id == "2026-12-11T18:00:00-03:00")
        #expect(finished.startedAt == isoDate("2026-12-11T21:00:00Z"))
        #expect(finished.endedAt == isoDate("2026-12-11T21:40:05Z"))
        #expect(!finished.isOpen)
        #expect(finished.agents.map(\.agent.args) == ["b1", "rev", "exp"])
        #expect(finished.agents.map(\.state) == [.returned, .returned, .notSeen])
        #expect(finished.returnedCount == 2)

        let b1 = finished.agents[0].agent
        #expect(b1.claudeSessionID == "s-b1")
        #expect(b1.rexSession == "kiwinotes")
        #expect(b1.rexWindow == "b1")
        #expect(b1.project == "kiwinotes")
        #expect(b1.runningSeconds == nil)
        #expect(finished.agents[2].agent.rexSession == nil)
    }

    @Test func snapshotReadInCodeModeEndedWithoutRestore() throws {
        // The WSL answered, so this game mode is over even though restore never renamed the file.
        let closed = try #require(WindowsBridge.parseHistory(historyOutput).sessions.first)
        #expect(closed.id == "2026-12-11T21:00:00-03:00")
        #expect(closed.endedWithoutRestore)
        #expect(!closed.isOpen)
        #expect(closed.endedAt == nil)
        // b1's newest record (18:40) is older than this game mode (21:00): not brought back.
        #expect(closed.agents.map(\.state) == [.pending])
    }

    @Test func snapshotRightAfterDownStaysOpen() throws {
        let open = try #require(WindowsBridge.parseHistory(historyOutput, snapshotIsCurrent: true).sessions.first)
        #expect(open.isOpen)
        #expect(!open.endedWithoutRestore)
        #expect(open.agents.map(\.state) == [.pending])
        // Restored files are closed either way.
        #expect(WindowsBridge.parseHistory(historyOutput, snapshotIsCurrent: true).sessions.last?.isOpen == false)
    }

    @Test func emptySnapshotLeftByRestoreIsClosed() throws {
        // `pc-agents restore` with 0 agents says "snapshot vazio" and leaves snapshot.json in place (#544).
        let parsed = WindowsBridge.parseHistory(
            CommandResult(
                exitCode: 0,
                stdout: """
                    S snapshot.json {"ts":"2026-12-11T19:39:00-03:00","agents":[]}
                    __end__
                    """))
        let session = try #require(parsed.sessions.first)
        #expect(!session.isOpen)
        #expect(session.agents.isEmpty)
    }

    @Test func recordsFromBeforeGameModeDontCount() {
        let agent = Agent(pid: 1, block: "block:x", claudeSessionID: "s", cwd: "/c", args: "b1")
        let old = BlockRecord(block: "block:x", sessionID: "s", cwd: "/c", args: "b1", ts: isoDate("2026-12-11T10:00:00Z"))
        #expect(WindowsBridge.cameBack(agent, after: isoDate("2026-12-11T11:00:00Z"), records: [old], used: []) == nil)
        #expect(WindowsBridge.cameBack(agent, after: isoDate("2026-12-11T09:00:00Z"), records: [old], used: []) == "block:x")
    }

    @Test func oneRecordIsNotClaimedTwice() throws {
        let output = CommandResult(
            exitCode: 0,
            stdout: """
                S snapshot.restored-20261211-120000.json {"ts":"2026-12-11T11:00:00-03:00","agents":[\
                {"pid":1,"block":"block:a","session_id":"s1","cwd":"/c","args":"b1"},\
                {"pid":2,"block":"block:b","session_id":"s2","cwd":"/c","args":"b1"}]}
                B {"block":"block:n","session_id":"s9","cwd":"/c","source":"clear","args":"b1","ts":"2026-12-11T12:01:00-03:00"}
                __end__
                """)
        let session = try #require(WindowsBridge.parseHistory(output).sessions.first)
        #expect(session.agents.map(\.state) == [.returned, .notSeen])
    }

    @Test func emptySnapshotAndNoState() {
        let empty = WindowsBridge.parseHistory(CommandResult(exitCode: 0, stdout: "__end__\n"))
        #expect(empty.reachedLinux)
        #expect(empty.sessions.isEmpty)
        #expect(empty.problems.isEmpty)

        let noAgents = WindowsBridge.parseHistory(
            CommandResult(
                exitCode: 0,
                stdout: """
                    S snapshot.json {"ts":"2026-12-11T11:00:00-03:00","agents":[]}
                    __end__
                    """))
        #expect(noAgents.sessions.first?.agents.isEmpty == true)
    }

    @Test func badSnapshotIsReportedOthersStillRead() {
        let parsed = WindowsBridge.parseHistory(
            CommandResult(
                exitCode: 0,
                stdout: """
                    S snapshot.restored-20261211-120000.json {"agents":[]}
                    S snapshot.restored-20261211-130000.json {"ts":"not a date","agents":[]}
                    S snapshot.json {"ts":"2026-12-11T11:00:00-03:00","agents":[]}
                    __end__
                    """))
        #expect(parsed.sessions.count == 1)
        #expect(
            parsed.problems == [
                "Não consegui ler snapshot.restored-20261211-120000.json",
                "Hora inválida em snapshot.restored-20261211-130000.json",
            ])
    }

    @Test func cutOutputIsReported() {
        let parsed = WindowsBridge.parseHistory(CommandResult(exitCode: 1, stdout: "", stderr: "bash: jq: command not found"))
        #expect(parsed.reachedLinux)
        #expect(parsed.problems == ["O histórico veio pela metade (erro 1): bash: jq: command not found"])
    }

    @Test func unreachableLinux() {
        let parsed = WindowsBridge.parseHistory(CommandResult(exitCode: 255, stderr: "Connection refused"))
        #expect(!parsed.reachedLinux)
        #expect(parsed.problems.count == 1)
        #expect(WindowsBridge.parseHistory(CommandResult(exitCode: 0, timedOut: true)).reachedLinux == false)
    }
}

@Suite struct GameHistoryDateTests {
    @Test func restoredFileNameUsesSnapshotOffset() {
        let tz = WindowsBridge.timeZone(ofISO: "2026-12-11T18:00:00-03:00")
        #expect(tz?.secondsFromGMT() == -3 * 3600)
        #expect(
            WindowsBridge.restoredDate(fromFile: "snapshot.restored-20261211-184005.json", timeZone: tz)
                == isoDate("2026-12-11T21:40:05Z"))
    }

    @Test func timeZones() {
        #expect(WindowsBridge.timeZone(ofISO: "2026-12-11T18:00:00Z")?.secondsFromGMT() == 0)
        #expect(WindowsBridge.timeZone(ofISO: "2026-12-11T18:00:00+05:30")?.secondsFromGMT() == 19800)
        #expect(WindowsBridge.timeZone(ofISO: "2026-12-11T18:00:00") == nil)
    }

    @Test(arguments: [
        "snapshot.json",
        "snapshot.restored-2026121-184005.json",
        "snapshot.restored-20261311-184005.json",
        "snapshot.restored-20261231-256000.json",
        "snapshot.restored-2026121a-184005.json",
        "other-20261211-184005.json",
    ])
    func badRestoredNames(file: String) {
        #expect(WindowsBridge.restoredDate(fromFile: file, timeZone: .gmt) == nil)
    }
}

@Suite struct GameHistoryStoreTests {
    func session(_ id: String, ended: Bool = true, returned: Bool = true) -> GameModeSession {
        let start = isoDate(id)
        let agent = Agent(pid: 1, block: "block:a", claudeSessionID: "s", cwd: "/home/dev/code/kiwinotes", args: "b1")
        return GameModeSession(
            id: id, startedAt: start, endedAt: ended ? start.addingTimeInterval(600) : nil,
            agents: [GameModeAgent(agent: agent, state: returned ? .returned : .pending)])
    }

    @Test func fetchedWinsCachedKeptNewestFirst() {
        let old = session("2026-12-01T10:00:00-03:00")
        let waiting = session("2026-12-10T10:00:00-03:00", ended: false, returned: false)
        let restored = session("2026-12-10T10:00:00-03:00")
        let newest = session("2026-12-11T10:00:00-03:00")

        let merged = GameHistoryStore.merge(cached: [waiting, old], fetched: [newest, restored])
        #expect(merged == [newest, restored, old])
    }

    @Test func openCopyOverwrittenByLaterDownIsClosed() {
        // Saved while open (read right after down), then a later down wrote over its snapshot.json
        // before any restore, so the WSL no longer lists it.
        let overwritten = session("2026-12-11T19:39:00-03:00", ended: false, returned: false)
        #expect(overwritten.isOpen)
        let newer = session("2026-12-11T21:00:00-03:00")

        let merged = GameHistoryStore.merge(cached: [overwritten], fetched: [newer])
        #expect(merged.map(\.id) == [newer.id, overwritten.id])
        #expect(merged[1].endedWithoutRestore)
        #expect(!merged[1].isOpen)
        #expect(merged[1].agents.map(\.state) == [.pending])
    }

    @Test func oldCopyWithoutNewFieldLoads() throws {
        let store = tempStore()
        defer { try? FileManager.default.removeItem(at: store.url.deletingLastPathComponent()) }
        try FileManager.default.createDirectory(at: store.url.deletingLastPathComponent(), withIntermediateDirectories: true)
        try Data(
            """
            [{"id":"2026-12-11T10:00:00-03:00","startedAt":"2026-12-11T13:00:00Z","agents":[]}]
            """.utf8
        ).write(to: store.url)
        let loaded = store.load()
        #expect(loaded.count == 1)
        #expect(loaded.first?.isOpen == true)
        #expect(loaded.first?.endedWithoutRestore == false)
    }

    @Test func mergeKeepsTheLimit() {
        let many = (1...9).map { session("2026-12-0\($0)T10:00:00-03:00") }
        let merged = GameHistoryStore.merge(cached: many, fetched: [], limit: 3)
        #expect(merged.map(\.id) == ["2026-12-09T10:00:00-03:00", "2026-12-08T10:00:00-03:00", "2026-12-07T10:00:00-03:00"])
    }

    @Test func saveAndLoad() throws {
        let store = tempStore()
        defer { try? FileManager.default.removeItem(at: store.url.deletingLastPathComponent()) }
        #expect(store.load().isEmpty)
        let sessions = [session("2026-12-11T10:00:00-03:00"), session("2026-12-10T10:00:00-03:00", ended: false)]
        try store.save(sessions)
        #expect(store.load() == sessions)
    }

    @Test func corruptCopyLoadsEmpty() throws {
        let store = tempStore()
        defer { try? FileManager.default.removeItem(at: store.url.deletingLastPathComponent()) }
        try FileManager.default.createDirectory(at: store.url.deletingLastPathComponent(), withIntermediateDirectories: true)
        try Data("not json".utf8).write(to: store.url)
        #expect(store.load().isEmpty)
    }
}

@Suite struct GameHistoryBridgeTests {
    @Test func codeModeReadsWSLAndSavesCopy() async throws {
        let store = tempStore()
        defer { try? FileManager.default.removeItem(at: store.url.deletingLastPathComponent()) }
        let fake = FakeRunner(["win": historyOutput])

        let history = await WindowsBridge(runner: fake).gameHistory(store: store)
        #expect(!history.fromCache)
        #expect(history.problems.isEmpty)
        #expect(history.sessions.count == 2)
        #expect(store.load() == history.sessions)
        #expect(fake.hostsCalled == ["win"])
        let command = try #require(fake.recorded.first?.last)
        #expect(command.hasSuffix("| base64 -d | bash"))
    }

    @Test func gameModeShowsTheMacCopy() async throws {
        let store = tempStore()
        defer { try? FileManager.default.removeItem(at: store.url.deletingLastPathComponent()) }
        _ = await WindowsBridge(runner: FakeRunner(["win": historyOutput])).gameHistory(store: store)

        let history = await WindowsBridge(runner: FakeRunner([:])).gameHistory(store: store)
        #expect(history.fromCache)
        #expect(history.sessions.count == 2)
        #expect(history.problems.count == 1)
    }

    @Test func withoutStore() async {
        let history = await WindowsBridge(runner: FakeRunner(["win": historyOutput])).gameHistory(store: nil)
        #expect(history.sessions.count == 2)
        #expect(!history.fromCache)
    }
}

/// Runs the real script with bash and jq on this Mac, against a made-up `pc-agents` folder.
@Suite struct GameHistoryScriptTests {
    @Test func scriptReadsStateFolder() async throws {
        let root = FileManager.default.temporaryDirectory.appending(path: "kiwibridge-state-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: root) }
        let state = root.appending(path: "pc-agents")
        try FileManager.default.createDirectory(at: state.appending(path: "blocks"), withIntermediateDirectories: true)

        // Pretty-printed like `jq` writes them, so the script has to squash them to one line.
        try Data(
            """
            {
              "ts": "2026-12-11T18:00:00-03:00",
              "agents": [{"pid": 1, "block": "block:a", "session_id": "s-b1", "cwd": "/home/dev/code/kiwinotes", "args": "b1"}]
            }
            """.utf8
        ).write(to: state.appending(path: "snapshot.restored-20261211-184005.json"))
        try Data(#"{"ts":"2026-12-11T21:00:00-03:00","agents":[]}"#.utf8).write(to: state.appending(path: "snapshot.json"))
        try Data("broken {".utf8).write(to: state.appending(path: "snapshot.restored-20261210-090000.json"))
        // The hook writes one line, with a newline at the end; the second has none.
        try Data(
            #"{"block":"block:n1","session_id":"s-b1","cwd":"/home/dev/code/kiwinotes","source":"resume","args":"b1","ts":"2026-12-11T18:40:07-03:00"}"#
                .appending("\n").utf8
        )
        .write(to: state.appending(path: "blocks/block_n1.json"))
        try Data(#"{"block":"block:n2","session_id":"s2","cwd":"/x","source":"startup","args":"rev","ts":"2026-12-11T18:41:00-03:00"}"#.utf8)
            .write(to: state.appending(path: "blocks/block_n2.json"))

        let result = await ProcessRunner().run(
            "/usr/bin/env", ["XDG_STATE_HOME=\(root.path)", "/bin/bash", "-c", WindowsBridge.historyCommand],
            timeout: .seconds(10))
        #expect(result.succeeded, "\(result.stderr)")

        let lines = result.stdout.split(separator: "\n").map(String.init)
        #expect(lines.last == "__end__")
        #expect(lines.filter { $0.hasPrefix("S ") }.count == 2)  // the broken one is skipped
        #expect(lines.filter { $0.hasPrefix("B ") }.count == 2)
        #expect(lines.first?.hasPrefix("S snapshot.restored-20261211-184005.json {") == true)

        let parsed = WindowsBridge.parseHistory(result)
        #expect(parsed.problems.isEmpty)
        #expect(parsed.sessions.map(\.id) == ["2026-12-11T21:00:00-03:00", "2026-12-11T18:00:00-03:00"])
        #expect(parsed.sessions.last?.agents.map(\.state) == [.returned])
    }

    @Test func scriptWithoutStateFolder() async {
        let result = await ProcessRunner().run(
            "/usr/bin/env", ["XDG_STATE_HOME=/nonexistent-\(UUID().uuidString)", "/bin/bash", "-c", WindowsBridge.historyCommand],
            timeout: .seconds(10))
        #expect(result.succeeded)
        #expect(result.stdout == "__end__\n")
    }
}

/// Reads the real WSL. Only with KIWIBRIDGE_LIVE=1 and the Windows in code mode.
@Suite(.enabled(if: ProcessInfo.processInfo.environment["KIWIBRIDGE_LIVE"] == "1"))
struct GameHistoryLiveTests {
    @Test func realHistory() async {
        let history = await WindowsBridge().gameHistory(store: nil)
        #expect(!history.fromCache, "\(history.problems)")
        #expect(history.problems.isEmpty, "\(history.problems)")
    }
}
