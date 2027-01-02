import Foundation
import Testing

@testable import BridgeCore
@testable import KiwiBridge

@MainActor @Suite struct BringSeveralTests {
    private static func onWindows(_ count: Int) throws -> [BackgroundSession] {
        let lines = (1...count).map { n in
            #"{"pid":\#(10 + n),"id":"7f3c2a1\#(n)","cwd":"C:\\Users\\dev\\code\\side-project-\#(n)","kind":"background","startedAt":1797261269617,"sessionId":"5af853de-38d0-483b-94c0-0f58eb87dc7\#(n)","name":"b\#(n)","status":"idle","state":"done"}"#
        }
        return try #require(BackgroundSessions.parseList("[\(lines.joined(separator: ","))]"))
    }

    private func model(_ count: Int, _ stops: [Int: CrossingError]) async throws -> AppModel {
        try await model(count, on: DemoService(onMac: [], onWindows: try Self.onWindows(count), stops: stops, pace: 0.02))
    }

    private func model(_ count: Int, on service: DemoService) async throws -> AppModel {
        let model = AppModel(demo: true, demoService: service)
        for _ in 0..<2000 where model.plan.coming.count != count || model.mode != .code {
            await model.refresh()
            try await Task.sleep(for: .milliseconds(10))
        }
        #expect(model.plan.coming.count == count)
        return model
    }

    private func ended(_ model: AppModel) async throws -> CrossingRun {
        for _ in 0..<2000 where model.crossing?.finished != true { try await Task.sleep(for: .milliseconds(10)) }
        let run = try #require(model.crossing)
        #expect(run.finished)
        return run
    }

    private func words(_ run: CrossingRun) -> [String] {
        run.agents.map {
            switch run.states[$0.id] {
            case .arrived: "chegou"
            case .returned: "não chegou"
            case .stayed: "não saiu"
            default: "sem fim"
            }
        }
    }

    @Test(arguments: [3, 5]) func whoeverFailsHoldsTheOthersAndTheScreenNamesEveryone(count: Int) async throws {
        for at in 1...count {
            let model = try await model(count, [at: .failed(.bringCode, "a ligação caiu")])
            model.bringHere()
            let run = try await ended(model)
            #expect(
                words(run)
                    == Array(repeating: "chegou", count: at - 1) + ["não chegou"] + Array(repeating: "não saiu", count: count - at), "\(at) de \(count)")
            let said = try #require(run.together).lines.joined(separator: " ")
            for agent in run.agents { #expect(said.contains(agent.name), "\(agent.name): \(said)") }
            #expect(run.freedWindows == false && model.mode == .code)
            #expect(model.plan.coming.count == count - at + 1, "whoever came is not offered again")
            #expect(model.windowsAgents.count == count - at + 1)
        }
    }

    @Test func whoCameIsNotAmongThoseWhoStay() async throws {
        let story = DemoStory.load(FirstOpenViewTests.repo.appending(path: "Resources/\(DemoStory.fileName).json"))
        let service = DemoService(
            onMac: story.sessions(on: .mac, now: .now), onWindows: story.sessions(on: .windows, now: .now), stops: [:], pace: 0.02)
        let model = AppModel(demo: true, demoService: service)
        for _ in 0..<2000 where model.plan.coming.count != 3 || model.mode != .code {
            await model.refresh()
            try await Task.sleep(for: .milliseconds(10))
        }
        model.bringHere()
        #expect(try await ended(model).together == nil)
        for _ in 0..<2000 where !model.busy.canCross || model.migrated.count != 3 {
            await model.refresh()
            try await Task.sleep(for: .milliseconds(10))
        }
        let said = model.sharingOnMac
        #expect(said.count == 2)
        #expect(said[0].hasPrefix("O notes também trabalha na pasta do side-project-b1 e do side-project-b2 e fica no Mac."), "\(said)")
    }

    @Test(arguments: [3, 5]) func whoeverIsRefusedDoesNotHoldTheOthers(count: Int) async throws {
        let model = try await model(count, [2: .refused("ele ainda não recebeu nenhuma mensagem", twin: false)])
        model.bringHere()
        let run = try await ended(model)
        #expect(words(run) == (1...count).map { $0 == 2 ? "não chegou" : "chegou" })
        #expect(run.together?.title == "Chegaram \(count - 1) de \(count) no Mac.")
        #expect(run.freedWindows == false)
    }

    @Test(arguments: [3, 5]) func goingBackWhoeverFailsHoldsTheOthers(count: Int) async throws {
        let model = try await model(count, [count + 2: .failedBack(.sendCode, "a ligação caiu")])
        model.bringHere()
        #expect(try await ended(model).together == nil)
        for _ in 0..<2000 where !model.busy.canCross || model.migrated.count != count {
            await model.refresh()
            try await Task.sleep(for: .milliseconds(10))
        }
        #expect(model.migrated.count == count)
        model.dismissCrossing()
        model.sendToWindows()
        let run = try await ended(model)
        #expect(words(run) == ["chegou", "não chegou"] + Array(repeating: "não saiu", count: count - 2))
        #expect(run.together?.title == "Chegou 1 de \(count) no Windows.")
        #expect(model.windowsAgents.count == 1, "whoever went back is already there")
        #expect(model.migrated.count == count - 1)
    }

    @Test func nobodyCrossesUntilTheBridgeSeesWindowsFreed() async throws {
        let model = try await model(3, [:])
        model.bringHere()
        _ = try await ended(model)
        for _ in 0..<4000 where !model.busy.canCross {
            Task { await model.refresh() }
            try await Task.sleep(for: .milliseconds(5))
        }
        #expect(model.busy.canCross && model.mode == .game)
    }

    @Test func aSlowReadFromBeforeDoesNotHideThatWindowsWasFreed() async throws {
        let service = DemoService(onMac: [], onWindows: try Self.onWindows(3), stops: [:], pace: 0.02)
        let model = try await model(3, on: service)
        model.bringHere()
        _ = try await ended(model)
        await service.state.read(in: .seconds(16))
        let old = Task { await model.refresh() }
        try await Task.sleep(for: .milliseconds(500))
        #expect(model.isRefreshing)
        await service.state.read(in: .milliseconds(300))
        for _ in 0..<6000 where !model.busy.canCross { try await Task.sleep(for: .milliseconds(5)) }
        #expect(model.busy.canCross && model.mode == .game)
        await old.value
    }

    @Test func cancelingLeavesTheOthersWhereTheyWere() async throws {
        let model = try await model(5, [:])
        model.bringHere()
        for _ in 0..<2000 where model.crossing?.arrived.count != 1 { try await Task.sleep(for: .milliseconds(2)) }
        model.cancelCrossing()
        let run = try await ended(model)
        #expect(words(run).first == "chegou" && words(run).last == "não saiu" && !words(run).contains("sem fim"))
        #expect(run.cancelling && run.together != nil)
    }
}
