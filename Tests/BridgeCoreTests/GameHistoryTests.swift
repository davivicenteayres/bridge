import Foundation
import Testing
@testable import BridgeCore

func isoDate(_ text: String) -> Date { ISO8601DateFormatter().date(from: text)! }

func tempStore() -> GameHistoryStore {
    let dir = FileManager.default.temporaryDirectory.appending(path: "kb-history-\(UUID().uuidString)")
    return GameHistoryStore(url: dir.appending(path: "game-history.json"))
}

let parkedB1 = ParkedSession(
    sessionID: "aa11bb22-1111-4222-8333-444455556666", shortID: "aa11bb22", name: "side-project-b1",
    cwd: "C:\\Users\\dev\\code\\side-project")
let parkedRev = ParkedSession(
    sessionID: "cc33dd44-1111-4222-8333-444455556666", shortID: "cc33dd44", name: "side-project-rev",
    cwd: "C:\\Users\\dev\\code\\side-project")

@Suite struct GameHistoryStoreTests {
    func session(_ id: String, ended: Bool = true, returned: Bool = true) -> GameModeSession {
        let start = isoDate(id)
        let agent = Agent(pid: 1, block: "block:a", claudeSessionID: "s", cwd: "/Users/dev/code/side-project", args: "b1")
        return GameModeSession(
            id: id, startedAt: start, endedAt: ended ? start.addingTimeInterval(600) : nil,
            agents: [GameModeAgent(agent: agent, state: returned ? .returned : .pending)])
    }

    @Test func aHistoryWrittenWithTheOldRexNamesStillReadsAndIsWrittenWithTheNewOnes() throws {
        let store = tempStore()
        defer { try? FileManager.default.removeItem(at: store.url.deletingLastPathComponent()) }
        try FileManager.default.createDirectory(at: store.url.deletingLastPathComponent(), withIntermediateDirectories: true)
        let old = """
            [{"id":"parked-1797000000","startedAt":"2026-12-14T20:00:00Z","endedWithoutRestore":false,"agents":[{"state":"pending",
            "agent":{"pid":0,"block":"win-bg:3f2a9c1e","claudeSessionID":"3f2a9c1e-1111-4222-8333-444455556666",
            "cwd":"C:\\\\Users\\\\dev\\\\code\\\\web-server","args":"","source":"claude --bg","rexWindow":"b1-web-server",
            "rexSession":"web-server","rexSessionID":"session:S1","rexWindowID":"window:W1"}}]}]
            """
        try Data(old.utf8).write(to: store.url)

        let agent = try #require(store.load().first?.agents.first?.agent)

        #expect(agent.sessionName == "b1-web-server" && agent.project == "web-server")
        try store.save(store.load())
        let written = try String(contentsOf: store.url, encoding: .utf8)
        #expect(written.contains("\"sessionName\" : \"b1-web-server\"") && !written.lowercased().contains("rex"))
        #expect(store.load().first?.agents.first?.agent == agent)
    }

    @Test func aHistoryWithTheGroupAndTabKeysStillReadsAndDropsThem() throws {
        let store = tempStore()
        defer { try? FileManager.default.removeItem(at: store.url.deletingLastPathComponent()) }
        try FileManager.default.createDirectory(at: store.url.deletingLastPathComponent(), withIntermediateDirectories: true)
        let old = """
            [{"id":"parked-1797000000","startedAt":"2026-12-14T20:00:00Z","endedWithoutRestore":false,"agents":[{"state":"pending",
            "agent":{"pid":0,"block":"win-bg:3f2a9c1e","claudeSessionID":"3f2a9c1e-1111-4222-8333-444455556666",
            "cwd":"C:\\\\Users\\\\dev\\\\code\\\\web-server","args":"","source":"claude --bg","sessionName":"b1-web-server",
            "groupName":"web-server","groupID":"session:S1","tabID":"window:W1"}}]}]
            """
        try Data(old.utf8).write(to: store.url)

        let agent = try #require(store.load().first?.agents.first?.agent)

        #expect(agent.sessionName == "b1-web-server" && agent.project == "web-server" && agent.block == "win-bg:3f2a9c1e")
        try store.save(store.load())
        let written = try String(contentsOf: store.url, encoding: .utf8)
        #expect(!written.contains("group") && !written.contains("tabID"))
        #expect(store.load().first?.agents.first?.agent == agent)
    }

    @Test func aParkOpensASessionWithTheParkedAgentsPending() throws {
        let store = tempStore()
        defer { try? FileManager.default.removeItem(at: store.url.deletingLastPathComponent()) }
        let at = isoDate("2026-12-14T20:00:00Z")
        try store.recordPark(ParkedSessions(parkedAt: at, sessions: [parkedB1, parkedRev]))

        let sessions = store.load()
        #expect(sessions.count == 1)
        let open = try #require(sessions.first)
        #expect(open.isOpen)
        #expect(open.startedAt == at)
        #expect(open.agents.map(\.state) == [.pending, .pending])
        #expect(open.agents.map(\.agent.name) == ["side-project-b1", "side-project-rev"])
        #expect(open.agents.map(\.agent.project) == ["side-project", "side-project"])
        #expect(open.agents[0].id == parkedB1.sessionID)
    }

    @Test func aSecondParkOfTheSameJournalAddsOnlyTheNewOnes() throws {
        let store = tempStore()
        defer { try? FileManager.default.removeItem(at: store.url.deletingLastPathComponent()) }
        let at = isoDate("2026-12-14T20:00:00Z")
        try store.recordPark(ParkedSessions(parkedAt: at, sessions: [parkedB1]))
        try store.recordPark(ParkedSessions(parkedAt: at, sessions: [parkedB1, parkedRev]))
        #expect(store.load().count == 1)
        #expect(store.load().first?.agents.map(\.id) == [parkedB1.sessionID, parkedRev.sessionID])
    }

    @Test func aNewParkClosesAnOpenOneThatNeverCameBack() throws {
        let store = tempStore()
        defer { try? FileManager.default.removeItem(at: store.url.deletingLastPathComponent()) }
        try store.recordPark(ParkedSessions(parkedAt: isoDate("2026-12-13T20:00:00Z"), sessions: [parkedB1]))
        try store.recordPark(ParkedSessions(parkedAt: isoDate("2026-12-14T20:00:00Z"), sessions: [parkedRev]))
        let sessions = store.load()
        #expect(sessions.map(\.startedAt) == [isoDate("2026-12-14T20:00:00Z"), isoDate("2026-12-13T20:00:00Z")])
        #expect(sessions[0].isOpen)
        #expect(sessions[1].endedWithoutRestore)
    }

    @Test func theReturnMarksWhoCameBackAndEndsWhenEveryoneDid() throws {
        let store = tempStore()
        defer { try? FileManager.default.removeItem(at: store.url.deletingLastPathComponent()) }
        let at = isoDate("2026-12-14T20:00:00Z")
        try store.recordPark(ParkedSessions(parkedAt: at, sessions: [parkedB1, parkedRev]))

        try store.recordReturn(parkedAt: at, back: [parkedB1.sessionID], everyoneBack: false)
        var open = try #require(store.load().first)
        #expect(open.isOpen)
        #expect(open.agents.map(\.state) == [.returned, .pending])

        let end = isoDate("2026-12-14T23:00:00Z")
        try store.recordReturn(parkedAt: at, back: [parkedRev.sessionID], everyoneBack: true, at: end)
        open = try #require(store.load().first)
        #expect(open.endedAt == end)
        #expect(open.returnedCount == 2)
    }

    @Test func aReturnWithoutItsParkChangesNothing() throws {
        let store = tempStore()
        defer { try? FileManager.default.removeItem(at: store.url.deletingLastPathComponent()) }
        try store.recordReturn(parkedAt: Date(), back: [parkedB1.sessionID], everyoneBack: true)
        #expect(store.load().isEmpty)
        #expect(!FileManager.default.fileExists(atPath: store.url.path))
    }

    @Test func theHistoryKeepsTheLimit() throws {
        let store = tempStore()
        defer { try? FileManager.default.removeItem(at: store.url.deletingLastPathComponent()) }
        let base = isoDate("2026-01-01T00:00:00Z")
        for day in 0..<(GameHistoryStore.limit + 3) {
            try store.recordPark(ParkedSessions(parkedAt: base.addingTimeInterval(Double(day) * 86_400), sessions: [parkedB1]))
        }
        let sessions = store.load()
        #expect(sessions.count == GameHistoryStore.limit)
        #expect(sessions.first?.startedAt == base.addingTimeInterval(Double(GameHistoryStore.limit + 2) * 86_400))
    }

    @Test func theFileIsPrivateAndAnExistingFolderKeepsItsMode() throws {
        let manager = FileManager.default
        let store = tempStore()
        let folder = store.url.deletingLastPathComponent()
        defer { try? manager.removeItem(at: folder) }
        try store.save([session("2026-12-11T10:00:00-03:00")])
        #expect(try manager.attributesOfItem(atPath: store.url.path)[.posixPermissions] as? Int == 0o600)
        #expect(try manager.attributesOfItem(atPath: folder.path)[.posixPermissions] as? Int == 0o700)

        try manager.setAttributes([.posixPermissions: 0o755], ofItemAtPath: folder.path)
        try store.save([session("2026-12-12T10:00:00-03:00")])
        #expect(try manager.attributesOfItem(atPath: store.url.path)[.posixPermissions] as? Int == 0o600)
        #expect(try manager.attributesOfItem(atPath: folder.path)[.posixPermissions] as? Int == 0o755)
        #expect(try manager.contentsOfDirectory(atPath: folder.path) == ["game-history.json"])
    }

    @Test func anOldFileThatWasOpenBecomesPrivate() throws {
        let manager = FileManager.default
        let store = tempStore()
        defer { try? manager.removeItem(at: store.url.deletingLastPathComponent()) }
        try manager.createDirectory(at: store.url.deletingLastPathComponent(), withIntermediateDirectories: true)
        #expect(manager.createFile(atPath: store.url.path, contents: Data("[]".utf8), attributes: [.posixPermissions: 0o644]))
        try store.save([session("2026-12-11T10:00:00-03:00")])
        #expect(try manager.attributesOfItem(atPath: store.url.path)[.posixPermissions] as? Int == 0o600)
        #expect(store.load().count == 1)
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

@Suite struct GameHistoryFromTheModeSwitchTests {
    @Test func gameModeWritesTheHistoryAndCodeModeClosesIt() async throws {
        let b1 = SimSession.alive("aa11bb22", "side-project-b1")
        let sleepy = SimSession.asleep("ee55ff66", "web-server-b2")
        let sim = WindowsSim(sessions: [b1, sleepy], seats: ["aa11bb22": "b1"])
        let parked = try tempParkedStore()
        let history = tempStore()
        defer { try? FileManager.default.removeItem(at: history.url.deletingLastPathComponent()) }
        let bridge = sim.bridge(store: parked) { $0.historyStore = history }

        _ = await collect(bridge.switchMode(to: .game(now: true)))
        let open = try #require(await bridge.gameHistory().sessions.first)
        #expect(open.isOpen)
        #expect(open.agents.map(\.agent.name) == ["side-project-b1", "web-server-b2"])
        #expect(open.agents.allSatisfy { $0.state == .pending })

        _ = await collect(bridge.switchMode(to: .code))
        let closed = try #require(await bridge.gameHistory().sessions.first)
        #expect(closed.endedAt != nil)
        #expect(closed.returnedCount == 2)
        #expect(await bridge.gameHistory().sessions.count == 1)
    }

    @Test func aCancelledGameModeLeavesNoHistory() async throws {
        let sim = WindowsSim(sessions: [SimSession.alive("aa11bb22", "side-project-b1")])
        sim.set { $0.sessions[0].busyPolls = Int.max }
        let parked = try tempParkedStore()
        let history = tempStore()
        let bridge = sim.bridge(store: parked) {
            $0.historyStore = history
            $0.waitClock = .stopped
        }
        let task = Task { await collect(bridge.switchMode(to: .game(now: false))) }
        while !sim.log.contains("claude agents --json --all") { await Task.yield() }
        task.cancel()
        _ = await task.value
        #expect(history.load().isEmpty)
    }

    @Test func anEmptyGameModeClosesWhenTheWindowsGoesBackToCode() async throws {
        let sim = WindowsSim(sessions: [])
        let parked = try tempParkedStore()
        let history = tempStore()
        defer { try? FileManager.default.removeItem(at: history.url.deletingLastPathComponent()) }
        let bridge = sim.bridge(store: parked) { $0.historyStore = history }

        _ = await collect(bridge.switchMode(to: .game(now: false)))
        #expect(history.load().first?.isOpen == true)

        _ = await collect(bridge.switchMode(to: .code))
        let entry = try #require(history.load().first)
        #expect(!entry.isOpen)
        #expect(entry.endedAt != nil)
    }

    func openEntry(_ id: String, pending: Bool) -> GameModeSession {
        let agent = Agent(pid: 0, block: "win-bg:aa11bb22", claudeSessionID: "aa11bb22-1111", cwd: "C:\\Users\\dev\\code\\side-project", args: "")
        return GameModeSession(
            id: id, startedAt: isoDate("2026-12-11T22:39:25Z"), endedAt: nil,
            agents: pending ? [GameModeAgent(agent: agent, state: .pending)] : [])
    }

    @Test func seeingTheWindowsInCodeModeClosesAnOpenEntryAtThatTime() async throws {
        let parked = try tempParkedStore()
        let history = tempStore()
        defer { try? FileManager.default.removeItem(at: history.url.deletingLastPathComponent()) }
        let done = GameModeSession(
            id: "done", startedAt: isoDate("2026-12-11T20:00:00Z"), endedAt: isoDate("2026-12-11T20:10:00Z"), agents: [])
        let gaveUp = GameModeSession(
            id: "gave-up", startedAt: isoDate("2026-12-11T21:00:00Z"), endedAt: nil, endedWithoutRestore: true, agents: [])
        try history.save([openEntry("open", pending: true), gaveUp, done])
        var config = BridgeConfig()
        config.parkedStore = parked
        config.historyStore = history
        let seen = isoDate("2026-12-15T23:30:00Z")

        let read = await WindowsBridge(config: config, runner: FakeRunner([:])).gameHistory(now: seen)

        #expect(read.problems.isEmpty)
        let closed = try #require(read.sessions.first { $0.id == "open" })
        #expect(closed.endedAt == seen)
        #expect(closed.agents.map(\.state) == [.notSeen])
        #expect(read.sessions.first { $0.id == "gave-up" } == gaveUp)
        #expect(read.sessions.first { $0.id == "done" } == done)
        #expect(history.load() == read.sessions)
    }

    @Test func anOpenEntryStaysOpenWhileTheWindowsIsInGameMode() async throws {
        let parked = try tempParkedStore()
        try parked.save(ParkedSessions(sessions: [parkedB1]))
        let history = tempStore()
        defer { try? FileManager.default.removeItem(at: history.url.deletingLastPathComponent()) }
        try history.save([openEntry("open", pending: true)])
        var config = BridgeConfig()
        config.parkedStore = parked
        config.historyStore = history

        let read = await WindowsBridge(config: config, runner: FakeRunner([:])).gameHistory()

        #expect(read.sessions.first?.isOpen == true)
        #expect(read.sessions.first?.agents.map(\.state) == [.pending])
    }

    @Test func withoutADiaryTheModeIsUnknownAndNothingCloses() async throws {
        let history = tempStore()
        defer { try? FileManager.default.removeItem(at: history.url.deletingLastPathComponent()) }
        try history.save([openEntry("open", pending: false)])
        var config = BridgeConfig()
        config.historyStore = history

        let read = await WindowsBridge(config: config, runner: FakeRunner([:])).gameHistory()

        #expect(read.sessions.first?.isOpen == true)
    }

    @Test func theHistoryIsReadWithoutTalkingToTheWindows() async {
        let runner = FakeRunner([:])
        _ = await WindowsBridge(runner: runner).gameHistory()
        #expect(runner.recorded.isEmpty)
    }
}
