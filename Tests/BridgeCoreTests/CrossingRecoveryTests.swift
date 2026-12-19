import Foundation
import Testing
@testable import BridgeCore

@Suite struct CrossingRecoveryTests {
    static let untilStart: [CrossingStep] = [
        .preflight, .holdSeat, .stopAgent, .commitWork, .bringCode, .moveConversation, .moveKey, .moveCursor, .startOnMac,
    ]

    static func startedOnMac() -> CrossingRecord {
        var r = CrossingRecord(agent: crossingAgent, startedAt: Date(timeIntervalSince1970: 1_797_000_000))
        r.files = FakeCrossingOps.files
        r.done = untilStart
        r.seatToken = "tok-0123456789abcdefghij"
        r.code = CodeSnapshot(branch: "t1-x", base: String(repeating: "a", count: 40), wip: String(repeating: "b", count: 40))
        r.macCheckout = MacCheckout(head: "refs/heads/main")
        r.moved = [.conversation, .key, .cursor]
        r.macHandle = "block:4242"
        return r
    }

    let undoAll = [
        "stopMac:block:4242", "toWindows:cursor", "toWindows:key", "toWindows:conversation", "undoBring", "undoCommit",
        "restart", "giveBack:tok-0123456789abcdefghij",
    ]

    @Test func aCrossingThatAlreadyStartedOnTheMacIsFinishedNotUndone() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        try store.save(Self.startedOnMac())

        let ops = FakeCrossingOps()
        let result = await engine(ops, store).recover()
        #expect(ops.calls == ["alive?", "seat?", "release"])
        #expect(result[crossingAgent.sessionID] == [])
        let record = try #require(store.load(crossingAgent.sessionID))
        #expect(record.phase == .arrived && record.arrivedAt != nil)
        #expect(record.done.suffix(2) == [.waitForSeat, .releaseWindows])
    }

    @Test func aCrossingBeforeTheMacStartedIsStillUndone() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        var record = Self.startedOnMac()
        record.done.removeLast()
        record.macHandle = nil
        try store.save(record)

        let ops = FakeCrossingOps()
        _ = await engine(ops, store).recover()
        #expect(!ops.calls.contains("alive?") && !ops.calls.contains("release"))
        #expect(ops.calls.contains("restart"))
        #expect(store.load(crossingAgent.sessionID) == nil)
    }

    @Test func whenTheMacSessionIsGoneTheCrossingIsUndone() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        try store.save(Self.startedOnMac())

        let ops = FakeCrossingOps()
        ops.state.withLock { $0.aliveOnMac = false }
        let result = await engine(ops, store).recover()
        #expect(ops.calls == ["alive?"] + undoAll)
        #expect(result[crossingAgent.sessionID] == [])
        #expect(store.load(crossingAgent.sessionID) == nil)
    }

    @Test func whenTheMacCannotBeReadNothingMoves() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        try store.save(Self.startedOnMac())

        let ops = FakeCrossingOps()
        ops.state.withLock { $0.aliveOnMac = nil }
        let result = await engine(ops, store).recover()
        #expect(ops.calls == ["alive?"])
        #expect(result[crossingAgent.sessionID]?.first?.contains("fica como está") == true)
        #expect(store.load(crossingAgent.sessionID) == Self.startedOnMac())
    }

    @Test func aSeatThatNeverComesBackIsUndone() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        try store.save(Self.startedOnMac())

        let ops = FakeCrossingOps(seatAfter: 1_000_000)
        _ = await engine(ops, store, seatTimeout: .milliseconds(30)).recover()
        #expect(ops.calls.first == "alive?" && ops.calls.contains("seat?"))
        #expect(!ops.calls.contains("release"))
        #expect(Array(ops.calls.drop { $0 != "stopMac:block:4242" }) == undoAll)
    }

    @Test func anUndoThatStoppedHalfwayDoesNotRedoWhatItUndid() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        try store.save(Self.startedOnMac())

        let first = FakeCrossingOps(failing: ["undoBring"])
        first.state.withLock { $0.aliveOnMac = false }
        let problems = await engine(first, store).recover()[crossingAgent.sessionID] ?? []
        #expect(problems.count == 1)
        let kept = try #require(store.load(crossingAgent.sessionID))
        #expect(kept.undone?.contains(.bringCode) == false && kept.undone?.contains(.stopAgent) == true)

        let second = FakeCrossingOps()
        let again = await engine(second, store).recover()
        #expect(second.calls == ["undoBring"], "não religa o Windows nem devolve o assento de novo")
        #expect(again[crossingAgent.sessionID] == [])
        #expect(store.load(crossingAgent.sessionID) == nil)
    }

    @Test func anUndoThatWouldLoseATurnTouchesNothing() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        try store.save(Self.startedOnMac())

        let ops = FakeCrossingOps()
        ops.state.withLock {
            $0.aliveOnMac = false
            $0.relation = .diverged
        }
        let crossing = engine(ops, store)
        let result = await crossing.recover()
        #expect(ops.calls == ["alive?"])
        #expect(result[crossingAgent.sessionID]?.first?.contains("mudou no Mac e no Windows") == true)
        #expect(store.load(crossingAgent.sessionID) == Self.startedOnMac())
        #expect(await crossing.stuck().map(\.agent.sessionID) == [crossingAgent.sessionID])
    }

    @Test func handingItBackToTheWindowsUndoesEverythingAndReturnsTheSeat() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        try store.save(Self.startedOnMac())

        let ops = FakeCrossingOps()
        let left = await engine(ops, store).leaveOnWindows(crossingAgent.sessionID)
        #expect(left.problems.isEmpty && left.kept == nil)
        #expect(ops.calls == undoAll, "a conversa volta pro Windows, o assento é devolvido e o Windows religa")
        #expect(store.load(crossingAgent.sessionID) == nil)
    }

    @Test func onlyAConversationThatChangedOnBothSidesIsKeptAside() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let macConversation = dir.appending(path: "mac/c.jsonl")
        try FileManager.default.createDirectory(at: macConversation.deletingLastPathComponent(), withIntermediateDirectories: true)
        let turn = Data("{\"turno\":\"do Mac\"}\n".utf8)
        #expect(FileManager.default.createFile(atPath: macConversation.path, contents: turn))
        var record = Self.startedOnMac()
        record.files[0].macPath = macConversation.path
        try store.save(record)

        let ops = FakeCrossingOps()
        ops.state.withLock { $0.relation = .diverged }
        let leftovers = dir.appending(path: "sobras")
        let crossing = CrossingEngine(ops: ops, store: store, seatPoll: .milliseconds(5), clock: .stepped, leftovers: leftovers)
        let left = await crossing.leaveOnWindows(crossingAgent.sessionID)

        #expect(left.problems.isEmpty)
        #expect(ops.calls == undoAll.filter { $0 != "toWindows:conversation" })
        let kept = try #require(left.kept)
        #expect(kept.hasPrefix(leftovers.path + "/\(crossingAgent.sessionID)-") && kept.hasSuffix(".jsonl"))
        #expect(FileManager.default.contents(atPath: kept) == turn)
        #expect(!FileManager.default.fileExists(atPath: macConversation.path))
        #expect(store.load(crossingAgent.sessionID) == nil)
        #expect(left.notice.contains(kept))
        #expect(await crossing.leaveOnWindows(crossingAgent.sessionID).problems.count == 1)
    }

    @Test func aWindowsBranchThatMovedIsAWarningNotAStuckCard() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        try store.save(Self.startedOnMac())

        let ops = FakeCrossingOps()
        ops.state.withLock { $0.commitWarning = "O branch t1-x do Windows andou depois da travessia." }
        let left = await engine(ops, store).leaveOnWindows(crossingAgent.sessionID)
        #expect(left.problems.isEmpty)
        #expect(left.warnings == ["O branch t1-x do Windows andou depois da travessia."])
        #expect(left.notice.hasPrefix("Pronto") && left.notice.hasSuffix("andou depois da travessia."))
        #expect(store.load(crossingAgent.sessionID) == nil)
    }

    @Test func aSeatThatDoesNotGoBackKeepsTheRecordAndItsToken() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        try store.save(Self.startedOnMac())

        let ops = FakeCrossingOps(failing: ["giveBack:tok-0123456789abcdefghij"])
        let left = await engine(ops, store).leaveOnWindows(crossingAgent.sessionID)
        #expect(left.problems.count == 1 && left.notice.hasPrefix("A travessia continua presa"))
        let kept = try #require(store.load(crossingAgent.sessionID))
        #expect(kept.seatToken == "tok-0123456789abcdefghij")
        #expect(kept.undone?.contains(.holdSeat) == false && kept.undone?.contains(.stopAgent) == true)

        let retry = FakeCrossingOps()
        #expect(await engine(retry, store).leaveOnWindows(crossingAgent.sessionID).problems.isEmpty)
        #expect(retry.calls == ["giveBack:tok-0123456789abcdefghij"])
        #expect(store.load(crossingAgent.sessionID) == nil)
    }

    @Test func theConversationRelationFollowsWhatOnlyGrew() {
        let base = Data("a\nb\n".utf8)
        #expect(ConversationRelation(mac: base, windows: base) == .same)
        #expect(ConversationRelation(mac: base + Data("c\n".utf8), windows: base) == .macAhead)
        #expect(ConversationRelation(mac: base, windows: base + Data("c\n".utf8)) == .windowsAhead)
        #expect(ConversationRelation(mac: base + Data("c\n".utf8), windows: base + Data("d\n".utf8)) == .diverged)
        #expect(ConversationRelation(mac: Data("x\n".utf8), windows: base) == .diverged)
    }

    @Test func theStuckCardSaysWhereItStopped() {
        var record = Self.startedOnMac()
        let card = StuckCrossing(record: record, problems: [])
        #expect(card.title == "A travessia do b1 ficou no meio")
        #expect(card.reached == "O último passo feito foi \"Retomando no Mac\".")
        record.undone = [.startOnMac]
        #expect(StuckCrossing(record: record, problems: []).reached.hasSuffix("A Bridge já desfez parte dela."))
    }
}
