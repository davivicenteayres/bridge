import Foundation
import Testing

@testable import BridgeCore

@Suite struct CrossingJoinedOnMacTests {
    static let joined = JoinedSeat(
        handle: "b7", seat: CrossingSeat(channelCode: "mc2-team_1", roomId: "beefbeefbeef", windowsAlias: "team", macAlias: "team"),
        files: [
            CrossingFile(kind: .key, windowsPath: ".kiwi/identities/beefbeefbeef/b7.json", macPath: "/m/b7.json"),
            CrossingFile(kind: .cursor, windowsPath: ".kiwi/cursors/team/b7", macPath: "/m/cursor", optional: true),
        ])
    static let token = "tok-mac-0123456789abcdef"

    func arrivedLoose(_ ops: FakeCrossingOps, _ store: CrossingStore) async throws -> (CrossingEngine, String) {
        ops.state.withLock { $0.joined = [Self.joined] }
        let engine = backEngine(ops, store)
        let agent = CrossingWithoutChannelsTests.noSeat()
        _ = try await arrived(ops, engine, agent)
        return (engine, agent.sessionID)
    }

    @Test func theSeatTakenOnTheMacGoesAlongAndTheAgentJoinsOnArrival() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps()
        let (engine, id) = try await arrivedLoose(ops, store)
        #expect(await engine.sendBack(id).failureValue == nil)
        #expect(
            ops.calls == [
                "joined?", "versions", "backPreflight", "joined?", "holdMac:b7", "pauseMac", "commitMac", "send", "toWindows:conversation",
                "toWindows:key", "toWindows:cursor", "startWin", "winSeat?", "finish",
            ])
        #expect(store.load(id) == nil)
    }

    @Test(arguments: ["pauseMac", "commitMac", "send", "toWindows:conversation", "toWindows:key", "toWindows:cursor", "startWin"])
    func aFailureAnywhereGivesTheSeatBackToTheMac(_ failing: String) async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps(failing: [failing])
        let (engine, id) = try await arrivedLoose(ops, store)
        #expect(await engine.sendBack(id).failureValue != nil)
        #expect(ops.calls.filter { $0 == "bindMac:\(Self.token)" }.count == 1, "\(ops.calls)")
        #expect(!ops.calls.contains("finish") && !ops.calls.contains { $0.hasPrefix("giveBack") || $0 == "hold" })
        let record = try #require(store.load(id))
        #expect(record.phase == .arrived && record.back == nil && record.agent.seat == nil, "a próxima volta lê o assento de novo")
    }

    @Test func whoDoesNotJoinOnTheWindowsComesBackWithTheKey() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps()
        let (engine, id) = try await arrivedLoose(ops, store)
        ops.state.withLock { $0.seatOnWindows = false }
        guard case .failedBack(.startOnWindows, let why) = await engine.sendBack(id).failureValue else { Issue.record("devia falhar"); return }
        #expect(why.contains("não voltou ao canal"))
        let undo = ops.calls.drop { $0 != "stopWin" }
        #expect(Array(undo.prefix(3)) == ["stopWin", "toMac:cursor", "toMac:key"], "para no Windows antes de tirar a chave: \(ops.calls)")
        #expect(Array(undo.suffix(2)) == ["startStayed", "bindMac:\(Self.token)"])
    }

    @Test func aSeatThatChangesDuringTheCheckStopsNothing() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        for answers in [[nil, Self.joined], [Self.joined, nil]] as [[JoinedSeat?]] {
            let ops = FakeCrossingOps()
            let (engine, id) = try await arrivedLoose(ops, store)
            ops.state.withLock { $0.joined = answers }
            guard case .refused(let why, _) = await engine.sendBack(id).failureValue else { Issue.record("devia recusar"); return }
            #expect(why.contains("entrou ou saiu de um canal"))
            #expect(!ops.calls.contains("pauseMac") && !ops.calls.contains("holdMac:b7"))
            store.delete(id)
        }
    }

    @Test func aBridgeThatFellWhilePausingLeavesTheAgentAliveWithItsSeat() async throws {
        for (alive, expected) in [
            (true, ["alive?", "bindMac:\(Self.token)"]), (false, ["alive?", "startStayed", "bindMac:\(Self.token)"]),
        ] {
            let (store, dir) = try tempCrossingStore()
            defer { try? FileManager.default.removeItem(at: dir) }
            let ops = FakeCrossingOps()
            let (engine, id) = try await arrivedLoose(ops, store)
            var record = try #require(store.load(id))
            record.phase = .returning
            record.back = WayBack()
            record.back?.joined = Self.joined
            record.back?.done = [.preflight]
            record.back?.macSeatToken = Self.token
            record.back?.pauseAsked = true
            try store.save(record)
            ops.state.withLock { $0.aliveOnMac = alive }
            _ = await engine.recover()
            #expect(ops.calls.filter { $0 != "alive?" } == expected.filter { $0 != "alive?" } && ops.calls.first == "alive?")
            #expect(store.load(id)?.phase == .arrived)
        }
    }

    @Test func aCancelInTheMiddleOfThePauseLeavesTheAgentAliveWithItsSeat() async throws {
        for (dying, restarts) in [([true, true, false], true), ([nil, false], true), ([], false)] as [([Bool?], Bool)] {
            let (store, dir) = try tempCrossingStore()
            defer { try? FileManager.default.removeItem(at: dir) }
            let ops = FakeCrossingOps()
            let (engine, id) = try await arrivedLoose(ops, store)
            ops.state.withLock {
                $0.dying = dying
                $0.onPause = { withUnsafeCurrentTask { $0?.cancel() } }
            }
            let result = await Task { await engine.sendBack(id) }.value
            #expect(result.failureValue == .cancelled)
            let undo = ops.calls.drop { $0 != "pauseMac" }.dropFirst().filter { $0 != "alive?" }
            #expect(Array(undo) == (restarts ? ["startStayed"] : []) + ["bindMac:\(Self.token)"])
            #expect(ops.cancelledCalls.allSatisfy { $0 == "pauseMac" }, "o desfazer não corre na tarefa cancelada: \(ops.cancelledCalls)")
            #expect(store.load(id)?.phase == .arrived)
        }
    }

    @Test func whoBroughtASeatAndJoinedASecondChannelIsRefusedBothWays() async throws {
        let world = try await NativeWorld()
        let (engine, dir) = try world.engine()
        defer {
            try? FileManager.default.removeItem(atPath: world.root)
            try? FileManager.default.removeItem(at: dir)
        }
        let id = world.agent.sessionID, handle = world.agent.handle
        world.windows.state.withLock { $0.seatList = Self.seats(id, ["side-project", "team"]) }
        #expect(await engine.cross(world.agent).failureValue == .refused(NativeCrossingOps.manyChannels(handle, on: .windows), twin: false))
        #expect(!world.windows.log.contains { $0.contains("seat hold") || $0.hasPrefix("stop") })

        world.windows.state.withLock { $0.seatList = Self.seats(id, ["side-project"]) }
        _ = try await engine.cross(world.agent).get()
        world.mac.state.withLock { $0.seats = Self.seats(id, ["side-project", "team"]) }
        #expect(await engine.sendBack(id).failureValue == .refused(NativeCrossingOps.manyChannels(handle, on: .mac), twin: false))
        #expect(!world.mac.log.contains("mac seat hold") && !world.mac.log.contains("mac stop"))
    }

    @Test func aBridgeThatFellBeforeTheJoinWasSeenUndoesEverything() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ops = FakeCrossingOps()
        let (engine, id) = try await arrivedLoose(ops, store)
        var record = try #require(store.load(id))
        record.phase = .returning
        record.back = WayBack()
        record.back?.joined = Self.joined
        record.back?.done = [.preflight, .stopOnMac, .commitWork, .sendCode, .moveConversation, .moveKey, .moveCursor, .bindSeat]
        record.back?.moved = [.conversation, .key, .cursor]
        record.back?.macSeatToken = Self.token
        try store.save(record)
        _ = await engine.recover()
        #expect(ops.calls == ["stopWin", "toMac:cursor", "toMac:key", "toMac:conversation", "undoUnnotedMac", "startStayed", "bindMac:\(Self.token)"])
        #expect(store.load(id)?.back == nil)
    }

    func world() async throws -> (NativeWorld, CrossingEngine, URL) {
        let world = try await NativeWorld(hasKiwi: false)
        let (engine, dir) = try world.engine()
        _ = try await engine.cross(world.agent).get()
        for (path, text) in [
            (".kiwi/config.json", #"{"channels":{"team":{"roomId":"beefbeefbeef","code":"mc2-team_1"}}}"#),
            (".kiwi/identities/beefbeefbeef/b7.json", #"{"key":"secreta"}"#), (".kiwi/cursors/team/b7", "41"),
        ] {
            let full = "\(world.mac.home)/\(path)"
            try FileManager.default.createDirectory(atPath: (full as NSString).deletingLastPathComponent, withIntermediateDirectories: true)
            #expect(FileManager.default.createFile(atPath: full, contents: Data(text.utf8)))
        }
        world.mac.state.withLock {
            $0.hasKiwi = true
            $0.seats = Self.seats(world.agent.sessionID, ["team"])
        }
        world.windows.state.withLock {
            $0.hasKiwi = true
            $0.joinsOnResume = true
            $0.seatList = #"{"version":1,"seats":[]}"#
        }
        return (world, engine, dir)
    }

    static func seats(_ session: String, _ channels: [String], handle: String = "b7") -> String {
        let list = channels.map { #"{"channel":"\#($0)","handle":"\#(handle)","folder":"/x","session":"\#(session)","running":true}"# }
        return #"{"version":1,"seats":[\#(list.joined(separator: ","))]}"#
    }

    static let key = ".kiwi/identities/beefbeefbeef/b7.json"

    @Test func thereAndBackWithTheChannelTakenOnTheMac() async throws {
        let (world, engine, dir) = try await world()
        defer {
            try? FileManager.default.removeItem(atPath: world.root)
            try? FileManager.default.removeItem(at: dir)
        }
        let back = await engine.sendBack(world.agent.sessionID)
        #expect(back.failureValue == nil, "\(String(describing: back.failureValue))")
        #expect(world.onWindows(Self.key) && world.onWindows(".kiwi/cursors/team/b7"))
        #expect(!FileManager.default.fileExists(atPath: "\(world.mac.home)/\(Self.key)"), "a chave nunca fica nos dois")
        let resumed = world.windows.state.withLock { $0.resumedWith }
        #expect(resumed.last?.contains("`kiwi join mc2-team_1 team --as b7`") == true)
        #expect(!(resumed + world.windows.log + world.mac.log).contains { $0.contains("secreta") })
        #expect(!world.windows.log.contains { $0.contains("seat bind") })
    }

    @Test func whenTheWindowsFailsTheKeyAndTheSeatStayOnTheMac() async throws {
        let (world, engine, dir) = try await world()
        defer {
            try? FileManager.default.removeItem(atPath: world.root)
            try? FileManager.default.removeItem(at: dir)
        }
        world.windows.state.withLock { $0.failsResume = true }
        #expect(await engine.sendBack(world.agent.sessionID).failureValue != nil)
        #expect(!world.onWindows(Self.key) && !world.onWindows(".kiwi/cursors/team/b7"))
        #expect(FileManager.default.contents(atPath: "\(world.mac.home)/\(Self.key)") == Data(#"{"key":"secreta"}"#.utf8))
        #expect(world.mac.log.last == "mac seat bind +token", "\(world.mac.log)")
    }

    @Test func whatTheBridgeCannotCarryIsRefusedWithTheReason() async throws {
        let (world, engine, dir) = try await world()
        defer {
            try? FileManager.default.removeItem(atPath: world.root)
            try? FileManager.default.removeItem(at: dir)
        }
        let id = world.agent.sessionID, handle = world.agent.handle
        func refusal() async -> String? {
            guard case .refused(let why, _) = await engine.sendBack(id).failureValue else { return nil }
            return why
        }
        world.mac.state.withLock { $0.seats = Self.seats(id, ["team", "outro"]) }
        #expect(await refusal() == NativeCrossingOps.manyChannels(handle, on: .mac))
        world.mac.state.withLock { $0.seats = Self.seats(id, ["sumido"]) }
        #expect(await refusal() == NativeCrossingOps.unknownChannel(handle))
        world.mac.state.withLock { $0.seats = "oi" }
        #expect(await refusal()?.hasPrefix("Não consegui ler os assentos do Mac") == true)
        world.mac.state.withLock { $0.seats = Self.seats(id, ["team"]) }
        world.windows.state.withLock { $0.hasKiwi = false }
        #expect(await refusal() != nil, "sem kiwi no Windows não há canal pra voltar")
        #expect(!world.mac.log.contains("mac stop") && !world.onWindows(Self.key))
    }

    @Test func aWindowsWhereThatNameIsAnotherChannelGetsAnotherName() async throws {
        let (world, _, dir) = try await world()
        defer {
            try? FileManager.default.removeItem(atPath: world.root)
            try? FileManager.default.removeItem(at: dir)
        }
        for (rooms, alias) in [
            ([:], "team"), (["team": "beefbeefbeef"], "team"), (["team": "0123456789ab"], "team-beef"),
            (["equipe": "beefbeefbeef"], "equipe"), (["team": "0123456789ab", "equipe": "beefbeefbeef"], "equipe"),
        ] {
            world.windows.state.withLock { $0.rooms = rooms }
            let joined = try #require(try await world.ops.joinedSeat(world.agent))
            #expect(joined.seat.windowsAlias == alias && joined.seat.macAlias == "team")
            #expect(joined.files.map(\.windowsPath) == [Self.key, ".kiwi/cursors/\(alias)/b7", ".kiwi/cursors/\(alias)/b7.seen"])
            #expect(joined.files[1].macPath.hasSuffix("/.kiwi/cursors/team/b7"))
        }
    }

    @Test func theOldHeldSeatIsFreedBeforeTheAgentOpensAgainOnTheMac() async throws {
        let world = try await NativeWorld()
        let (engine, dir) = try world.engine()
        defer {
            try? FileManager.default.removeItem(atPath: world.root)
            try? FileManager.default.removeItem(at: dir)
        }
        _ = try await engine.cross(world.agent).get()
        #expect(world.mac.log == ["mac seat release", "mac resume \(world.agent.macFolder)"])
    }
}
