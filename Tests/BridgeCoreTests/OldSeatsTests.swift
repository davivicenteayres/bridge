import Foundation
import Testing

@testable import BridgeCore

@Suite struct OldSeatsTests {
    static let seat = #""channelCode":"mc2-x","roomId":"r1","windowsAlias":"team","macAlias":"equipe","#
    static let files =
        #"{"kind":"conversation","windowsPath":"/w/c.jsonl","macPath":"/m/c.jsonl","optional":false},{"kind":"key","windowsPath":".kiwi/k.json","macPath":"/m/k.json","optional":false},{"kind":"cursor","windowsPath":".kiwi/c","macPath":"/m/c","optional":true}"#
    static let allDone =
        #""preflight","holdSeat","stopAgent","commitWork","bringCode","moveConversation","moveKey","moveCursor","startOnMac","waitForSeat","releaseWindows""#

    static func old(phase: String = "arrived", seat: String = seat, done: String = allDone, rest: String = "") throws -> CrossingRecord {
        let preset = String(decoding: try JSONEncoder().encode(try #require(Preset.builtIns.first)), as: UTF8.self)
        let text = #"""
            {"agent":{"handle":"b1",\#(seat)"sessionID":"\#(crossingAgent.sessionID)","pid":2,"project":"side-project",
            "macFolder":"/Users/dev/code/side-project","tab":"b1","neverLeaves":false,"preset":\#(preset)},
            "phase":"\#(phase)","done":[\#(done)],"files":[\#(files)],"moved":["conversation","key","cursor"],"warnings":[],
            "seatToken":"tok-windows","macHandle":"block:4242","startedAt":"2026-12-28T10:00:00Z"\#(rest)}
            """#
        return try CrossingStore.decoder.decode(CrossingRecord.self, from: Data(text.utf8))
    }

    static let given = ["toWindows:key", "toWindows:cursor", "giveBack:windows:team:b1:tok-windows"]

    @Test func whoArrivedWithASeatGoesBackAndItsSeatIsReturnedOnce() async throws {
        let record = try Self.old()
        #expect(record.done == [.preflight, .stopAgent, .commitWork, .bringCode, .moveConversation, .startOnMac, .confirmAwake, .releaseWindows])
        for refuses in [false, true] {
            let (store, dir) = try tempCrossingStore()
            defer { try? FileManager.default.removeItem(at: dir) }
            try store.save(record)
            let ops = FakeCrossingOps()
            ops.state.withLock { $0.seatsRefused = refuses }
            _ = try await backEngine(ops, store).sendBack(crossingAgent.sessionID).get()
            #expect(ops.calls == backward + Self.given, "um lugar que não volta não prende o agente")
            #expect(store.all().isEmpty)
        }
    }

    @Test func aFileOfTheSeatThatIsGoneDoesNotHoldTheAgent() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        try store.save(try Self.old())
        let ops = FakeCrossingOps(failing: ["toWindows:key"])
        _ = try await backEngine(ops, store).sendBack(crossingAgent.sessionID).get()
        #expect(ops.calls == backward + Self.given && store.all().isEmpty)
    }

    @Test func aCrossingAnOldBridgeLeftHalfwayIsUndoneWithItsSeat() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        try store.save(try Self.old(phase: "crossing", done: #""preflight","holdSeat","stopAgent","commitWork","bringCode","moveConversation","moveKey""#))
        let ops = FakeCrossingOps()
        #expect(await engine(ops, store).recover()[crossingAgent.sessionID] == [])
        #expect(Array(ops.calls.suffix(4)) == ["restart"] + Self.given && store.all().isEmpty)
    }

    @Test func aWayBackAnOldBridgeLeftHalfwayGivesTheMacItsSeatOnce() async throws {
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        let joined =
            #"{"handle":"b7","seat":{\#(Self.seat.dropLast())},"files":[{"kind":"key","windowsPath":".kiwi/k.json","macPath":"/m/k.json","optional":false}]}"#
        let back =
            #","back":{"joined":\#(joined),"done":["preflight","stopOnMac","commitWork","sendCode","moveConversation","moveKey"],"moved":["conversation","key"],"macSeatToken":"tok-mac","pauseAsked":true,"startedAt":"2026-12-28T11:00:00Z"}"#
        try store.save(try Self.old(phase: "returning", seat: "", rest: back))
        let ops = FakeCrossingOps()
        #expect(await backEngine(ops, store).recover()[crossingAgent.sessionID] == [])
        #expect(ops.calls.contains("startStayed") && ops.calls.contains("toMac:key") && ops.calls.last == "giveBack:mac:equipe:b7:tok-mac")
        let left = try #require(store.load(crossingAgent.sessionID))
        #expect(left.phase == .arrived && left.back == nil)
    }

    @Test func theDiaryKeepsAnOldSeatUntilItGoesBackAndNewOnesHaveNone() throws {
        let agent = try Self.old().agent
        #expect(agent.oldSeat == OldSeat(channelCode: "mc2-x", roomId: "r1", windowsAlias: "team", macAlias: "equipe"))
        for agent in [agent, crossingAgent] {
            let data = try CrossingStore.encoder.encode(agent)
            #expect(try CrossingStore.decoder.decode(CrossingAgent.self, from: data) == agent)
            #expect(String(decoding: data, as: UTF8.self).contains("channelCode") == (agent.oldSeat != nil))
        }
    }
}
