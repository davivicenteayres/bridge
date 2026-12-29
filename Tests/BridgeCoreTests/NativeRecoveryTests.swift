import Foundation
import Testing

@testable import BridgeCore

extension NativeWorld {
    var macKey: String { "\(mac.home)/\(nativeKey)" }
    var macCursor: String { "\(mac.home)/\(nativeCursor)" }
    static let macTurn = Data("{\"turno\":\"feito no Mac\"}\r\n".utf8)
    static let windowsTurn = Data("{\"turno\":\"feito no Windows\"}\r\n".utf8)

    func stuckAfterStart(macAlive: Bool, windowsTurn: Bool = false) async throws -> CrossingRecord {
        let fm = FileManager.default
        try fm.createDirectory(atPath: (macConversation as NSString).deletingLastPathComponent, withIntermediateDirectories: true)
        #expect(fm.createFile(atPath: macConversation, contents: Self.conversationBytes + Self.macTurn))
        for (windowsPath, macPath) in [(nativeKey, macKey), (nativeCursor, macCursor)] {
            try fm.createDirectory(atPath: (macPath as NSString).deletingLastPathComponent, withIntermediateDirectories: true)
            try fm.moveItem(atPath: windows.path(windowsPath), toPath: macPath)
        }
        if windowsTurn {
            #expect(fm.createFile(atPath: windows.path(nativeConversation), contents: Self.conversationBytes + Self.windowsTurn))
        }
        windows.state.withLock { s in
            s.session.pid = nil
            s.running = []
        }
        mac.state.withLock { s in
            s.alive = macAlive
            s.listed = true
        }
        var r = CrossingRecord(agent: agent)
        r.files = [
            CrossingFile(kind: .conversation, windowsPath: nativeConversation, macPath: macConversation),
            CrossingFile(kind: .key, windowsPath: nativeKey, macPath: macKey),
            CrossingFile(kind: .cursor, windowsPath: nativeCursor, macPath: macCursor, optional: true),
        ]
        r.done = CrossingRecoveryTests.untilStart
        r.seatToken = "tok_abcdefghijklmnopqrstuvwxyz"
        r.code = CodeSnapshot(branch: "t12-fix", base: try await windowsGit("git rev-parse HEAD"))
        r.moved = [.conversation, .key, .cursor]
        r.macHandle = "7f3c2a10"
        return r
    }

    func recoveryEngine() throws -> (CrossingEngine, CrossingStore, URL) {
        let (store, dir) = try tempCrossingStore()
        let engine = CrossingEngine(
            ops: ops, store: store, seatTimeout: .seconds(2), seatPoll: .milliseconds(1), clock: .stepped, stayHere: { StayHereList() },
            leftovers: dir.appending(path: "sobras"))
        return (engine, store, dir)
    }

    func contents(onWindows path: String) -> Data? { FileManager.default.contents(atPath: windows.path(path)) }
}

@Suite struct NativeRecoveryTests {
    @Test func aBridgeThatClosedAfterTheMacResumedFinishesTheCrossing() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        let (engine, store, dir) = try world.recoveryEngine()
        defer { try? FileManager.default.removeItem(at: dir) }
        try store.save(try await world.stuckAfterStart(macAlive: true))

        let result = await engine.recover()
        #expect(result[world.agent.sessionID] == [])
        #expect(store.load(world.agent.sessionID)?.phase == .arrived)
        #expect(FileManager.default.contents(atPath: world.macConversation) == NativeWorld.conversationBytes + NativeWorld.macTurn)
        #expect(!world.onWindows(nativeConversation))
        #expect(!world.windows.log.contains { $0.hasPrefix("resume windows") || $0.hasPrefix("upload") || $0.hasPrefix("kiwi seat bind") })
        #expect(!world.mac.log.contains("mac stop"))
    }

    @Test func whenTheMacSessionDiedTheUndoTakesTheMacTurnBack() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        let (engine, store, dir) = try world.recoveryEngine()
        defer { try? FileManager.default.removeItem(at: dir) }
        try store.save(try await world.stuckAfterStart(macAlive: false))

        let result = await engine.recover()
        #expect(result[world.agent.sessionID] == [])
        #expect(world.contents(onWindows: nativeConversation) == NativeWorld.conversationBytes + NativeWorld.macTurn)
        #expect(world.onWindows(nativeKey) && world.onWindows(nativeCursor))
        #expect(!FileManager.default.fileExists(atPath: world.macConversation))
        let order = indexes(world.windows.log, ["upload \(nativeConversation)", "resume windows", "kiwi seat bind +token"])
        #expect(!order.contains(-1) && order == order.sorted(), "\(world.windows.log)")
        #expect(store.load(world.agent.sessionID) == nil)
    }

    @Test func aConversationThatChangedOnBothSidesStopsTheUndoBeforeAnything() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        let (engine, store, dir) = try world.recoveryEngine()
        defer { try? FileManager.default.removeItem(at: dir) }
        try store.save(try await world.stuckAfterStart(macAlive: false, windowsTurn: true))

        let result = await engine.recover()
        #expect(result[world.agent.sessionID]?.first?.contains("mudou no Mac e no Windows") == true)
        #expect(!world.windows.log.contains { $0.hasPrefix("resume windows") || $0.hasPrefix("upload") || $0.hasPrefix("kiwi seat bind") })
        #expect(!world.mac.log.contains("mac stop"))
        #expect(FileManager.default.contents(atPath: world.macConversation) == NativeWorld.conversationBytes + NativeWorld.macTurn)
        #expect(await engine.stuck().count == 1)

        let again = await engine.recover()
        #expect(again == result, "abrir de novo não refaz nada")
        #expect(!world.windows.log.contains { $0.hasPrefix("resume windows") })

        let left = await engine.leaveOnWindows(world.agent.sessionID)
        #expect(left.problems.isEmpty)
        let kept = try #require(left.kept)
        #expect(FileManager.default.contents(atPath: kept) == NativeWorld.conversationBytes + NativeWorld.macTurn)
        #expect(world.contents(onWindows: nativeConversation) == NativeWorld.conversationBytes + NativeWorld.windowsTurn)
        #expect(world.onWindows(nativeKey) && world.onWindows(nativeCursor))
        #expect(!FileManager.default.fileExists(atPath: world.macKey))
        #expect(world.mac.log.contains("mac stop"))
        let order = indexes(world.windows.log, ["upload \(nativeKey)", "resume windows", "kiwi seat bind +token"])
        #expect(!order.contains(-1) && order == order.sorted(), "\(world.windows.log)")
        #expect(store.load(world.agent.sessionID) == nil)
    }

    @Test func anAgentAlreadyRunningOnTheWindowsIsHandedBackWithoutASecondCopy() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        let (engine, store, dir) = try world.recoveryEngine()
        defer { try? FileManager.default.removeItem(at: dir) }
        var record = try await world.stuckAfterStart(macAlive: false, windowsTurn: true)
        let base = try await world.windowsGit("git rev-parse HEAD")
        let wip = try await world.windowsGit("git add -A && git commit -qm wip && git rev-parse HEAD")
        let later = try await world.windowsGit("echo depois >> a.txt && git commit -qam depois && git rev-parse HEAD")
        record.code = CodeSnapshot(branch: "t12-fix", base: base, wip: wip)
        try store.save(record)
        world.windows.state.withLock { s in
            s.session.pid = 5151
            s.running = [5151]
        }

        let left = await engine.leaveOnWindows(world.agent.sessionID)
        #expect(left.problems.isEmpty, "\(left.problems)")
        #expect(left.warnings.count == 1 && left.warnings[0].contains("andou depois da travessia"))
        #expect(left.kept != nil)
        #expect(world.windows.state.withLock { $0.session.pid } == 5151, "não abre uma segunda cópia")
        #expect(try await world.windowsGit("git rev-parse HEAD") == later)
        #expect(world.windows.log.contains("kiwi seat bind +token"))
        #expect(store.load(world.agent.sessionID) == nil)
    }

    @Test func handingBackAConversationTheWindowsLostPutsTheMacCopyThere() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        let (engine, store, dir) = try world.recoveryEngine()
        defer { try? FileManager.default.removeItem(at: dir) }
        try store.save(try await world.stuckAfterStart(macAlive: true))
        try FileManager.default.removeItem(atPath: world.windows.path(nativeConversation))

        let left = await engine.leaveOnWindows(world.agent.sessionID)
        #expect(left.problems.isEmpty && left.kept == nil)
        #expect(world.contents(onWindows: nativeConversation) == NativeWorld.conversationBytes + NativeWorld.macTurn)
        #expect(!FileManager.default.fileExists(atPath: dir.appending(path: "sobras").path))
        #expect(world.windows.log.contains { $0.hasPrefix("resume windows") })
        #expect(world.windows.log.contains("kiwi seat bind +token"))
        #expect(store.load(world.agent.sessionID) == nil)
    }

    @Test func aReturnThatFindsAnOlderCopyOnTheWindowsReplacesIt() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        let file = CrossingFile(kind: .conversation, windowsPath: nativeConversation, macPath: world.macConversation)
        try FileManager.default.createDirectory(atPath: (world.macConversation as NSString).deletingLastPathComponent, withIntermediateDirectories: true)
        #expect(FileManager.default.createFile(atPath: world.macConversation, contents: NativeWorld.conversationBytes + NativeWorld.macTurn))

        #expect(try await world.ops.sendToWindows(file))
        #expect(world.contents(onWindows: nativeConversation) == NativeWorld.conversationBytes + NativeWorld.macTurn)

        #expect(FileManager.default.createFile(atPath: world.windows.path(nativeConversation), contents: NativeWorld.windowsTurn))
        await #expect(throws: CrossingError.self) { _ = try await world.ops.sendToWindows(file) }
        #expect(world.contents(onWindows: nativeConversation) == NativeWorld.windowsTurn)
    }

    @Test func aMacCopyThatIsBehindTheWindowsIsReplacedOnTheWayIn() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        let file = CrossingFile(kind: .conversation, windowsPath: nativeConversation, macPath: world.macConversation)
        try FileManager.default.createDirectory(atPath: (world.macConversation as NSString).deletingLastPathComponent, withIntermediateDirectories: true)
        #expect(FileManager.default.createFile(atPath: world.macConversation, contents: NativeWorld.conversationBytes.prefix(10)))

        #expect(try await world.ops.moveToMac(file))
        #expect(FileManager.default.contents(atPath: world.macConversation) == NativeWorld.conversationBytes)
    }
}

@Suite struct SeatAlreadyBackTests {
    static let refusal = "upbeat-gibbon in side-project isn't held: kiwi seat hold first"
    static let token = "tok_abcdefghijklmnopqrstuvwxyz"

    static func seats(session: String?) -> String {
        let field = session.map { #","session":"\#($0)""# } ?? ""
        return #"{"version":1,"seats":[{"channel":"side-project","handle":"b1","folder":"C:\\x"\#(field),"running":true}]}"#
    }

    @Test func aSeatAlreadyWithTheSameSessionCountsAsGivenBack() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        world.windows.state.withLock { s in
            s.bindRefusal = Self.refusal
            s.seatList = Self.seats(session: world.agent.sessionID)
        }
        try await world.ops.giveSeatBack(world.agent, token: Self.token)
        #expect(world.windows.log.suffix(2) == ["kiwi seat bind +token", "kiwi seat list"])
    }

    @Test func aSeatWithAnotherSessionOrNoneIsStillAProblem() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        for (session, says) in [("11111111-0000-4000-8000-000000000002", "outro agente"), (nil, "não está com agente nenhum")] {
            world.windows.state.withLock { s in
                s.bindRefusal = Self.refusal
                s.seatList = Self.seats(session: session)
            }
            do {
                try await world.ops.giveSeatBack(world.agent, token: Self.token)
                Issue.record("devia falhar com \(String(describing: session))")
            } catch {
                #expect(error.description.contains(says), "\(error.description)")
                #expect(error.description.contains("isn't held"))
                #expect(!error.description.contains(Self.token))
            }
        }
    }

    @Test func anotherRefusalDoesNotLookAtTheSeats() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        world.windows.state.withLock { s in
            s.bindRefusal = "kiwi: the relay is down"
            s.seatList = Self.seats(session: world.agent.sessionID)
        }
        await #expect(throws: CrossingError.self) { try await world.ops.giveSeatBack(world.agent, token: Self.token) }
        #expect(!world.windows.log.contains("kiwi seat list"))

        world.windows.state.withLock { s in
            s.bindRefusal = Self.refusal
            s.seatList = nil
        }
        do {
            try await world.ops.giveSeatBack(world.agent, token: Self.token)
            Issue.record("sem a lista, não dá pra conferir")
        } catch {
            #expect(error.description.contains("não consegui ler os assentos"))
        }
    }
}

@Suite struct RestartKeepsTheNameTests {
    @Test func theUndoRestartsTheWindowsSessionWithItsName() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        world.windows.state.withLock { $0.session.pid = nil }
        try await world.ops.restartAgent(world.agent)
        let resumed = world.windows.state.withLock { $0.resumedWith }
        #expect(resumed == ["--name", world.agent.tab, NativeCrossingOps.stayedMessage(world.agent)])
    }

    @Test func aCopyFromTheUndoIsStoppedByItsOwnIdAndTheOriginalStays() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        world.windows.state.withLock { $0.copiesOnResume = true }
        try await world.ops.restartAgent(world.agent)
        let log = world.windows.state.withLock { $0.log }
        #expect(log.filter { $0.hasPrefix("stop ") } == ["stop \(copyShortID)"])
        #expect(world.windows.state.withLock { $0.session.pid } == 4242)
    }

    @Test func aCopyFromTheUndoThatWillNotStopFailsTheStep() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        world.windows.state.withLock {
            $0.copiesOnResume = true
            $0.copyWontStop = true
        }
        do {
            try await world.ops.restartAgent(world.agent)
            Issue.record("a cópia de pé tem que aparecer")
        } catch {
            guard case .failed(.stopAgent, let why) = error else {
                Issue.record("esperava o passo de parar o agente: \(error)")
                return
            }
            #expect(why.contains("cópia (\(copyShortID))") && why.contains("não parou"))
        }
    }

    @Test func aCopyOnTheWayBackIsStoppedByItsOwnIdAndTheReturnFails() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        world.windows.state.withLock { $0.copiesOnResume = true }
        do {
            try await world.ops.startOnWindows(world.agent)
            Issue.record("uma cópia não é a volta")
        } catch {
            guard case .failedBack(.startOnWindows, _) = error else {
                Issue.record("esperava o passo de abrir no Windows: \(error)")
                return
            }
        }
        let log = world.windows.state.withLock { $0.log }
        #expect(log.filter { $0.hasPrefix("stop ") } == ["stop \(copyShortID)"])
    }

    @Test func aTabThatIsNotASessionNameIsLeftOut() {
        var agent = crossingAgent
        agent.tab = "--rascunho"
        #expect(agent.problem == nil)
        #expect(agent.sessionName == nil)
        #expect(crossingAgent.sessionName == crossingAgent.tab)
    }
}
