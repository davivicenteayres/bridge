import Foundation
import Testing
@testable import BridgeCore

@Suite struct EloStuckTests {
    struct Answer: Decodable {
        struct Result: Decodable {
            struct One: Decodable, Equatable {
                var agent: String
                var session: String
                var lastStep: String?
                var partlyUndone: Bool
                var seconds: Int
            }

            var crossings: [One]
        }

        var ok: Bool
        var result: Result
    }

    static let session = "e2674301-0000-4000-8000-000000000000"
    static let start = Date(timeIntervalSince1970: 1_797_268_000)

    static func record(done: [CrossingStep], undone: [CrossingStep]? = nil) -> CrossingRecord {
        let agent = CrossingAgent(
            handle: "b2",
            seat: CrossingSeat(channelCode: "mc2-demo", roomId: "demo0room", windowsAlias: "side-project", macAlias: "side-project"),
            sessionID: session, pid: 2290, project: "side-project", macFolder: "/Users/dev/code/side-project", tab: "b2")
        var record = CrossingRecord(agent: agent, startedAt: start)
        record.done = done
        record.undone = undone
        return record
    }

    static let fixture = URL(filePath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        .appending(path: "tauri/core/src/mac_view/swift-stuck.jsonl")

    static let reachedStartOnMac = record(
        done: [.preflight, .holdSeat, .stopAgent, .commitWork, .bringCode, .moveConversation, .moveKey, .moveCursor, .startOnMac],
        undone: [.startOnMac, .moveCursor, .moveKey])

    static func line(_ records: [CrossingRecord], at now: Date) async throws -> String {
        var mac = FakeEloMac()
        mac.stuckRecords = records
        let talk = EloConversation(mac: mac, now: { now })
        _ = await talk.receive(EloConversationTests.hello)
        return try #require(await talk.receive(EloProtocolTests.request("mac.stuck", "{}")).lines.first)
    }

    static func answer(_ records: [CrossingRecord], at now: Date) async throws -> Answer {
        try JSONDecoder().decode(Answer.self, from: Data(try await line(records, at: now).utf8))
    }

    @Test func theFileTheWindowsReadsIsWhatTheMacWrites() async throws {
        let written =
            [
                try await Self.line([Self.reachedStartOnMac, Self.record(done: [.preflight])], at: Self.start.addingTimeInterval(600)),
                try await Self.line([], at: Self.start),
            ].joined(separator: "\n") + "\n"
        if ProcessInfo.processInfo.environment["KIWIBRIDGE_WRITE_FIXTURES"] == "1" {
            try written.write(to: Self.fixture, atomically: true, encoding: .utf8)
        }
        let kept = try String(contentsOf: Self.fixture, encoding: .utf8)
        #expect(kept == written, "rode com KIWIBRIDGE_WRITE_FIXTURES=1 e confira o diff do swift-stuck.jsonl")
        #expect(!kept.contains("/Users"))
    }

    @Test func aStuckCrossingSaysTheAgentTheLastStepAndHowLongAgo() async throws {
        let answer = try await Self.answer([Self.reachedStartOnMac], at: Self.start.addingTimeInterval(600))
        #expect(answer.ok)
        #expect(
            answer.result.crossings == [
                .init(agent: "b2", session: Self.session, lastStep: "Retomando no Mac", partlyUndone: true, seconds: 600)
            ])
    }

    @Test func theCheckIsNotAStepAndNothingDoneHasNoLastStep() async throws {
        let answer = try await Self.answer(
            [Self.record(done: [.preflight]), Self.record(done: [.preflight, .holdSeat], undone: [.preflight])], at: Self.start.addingTimeInterval(90.9))
        #expect(
            answer.result.crossings == [
                .init(agent: "b2", session: Self.session, lastStep: nil, partlyUndone: false, seconds: 90),
                .init(agent: "b2", session: Self.session, lastStep: "Segurando o assento no canal", partlyUndone: false, seconds: 90),
            ])
    }

    @Test func aMacClockThatWentBackNeverGivesANegativeAge() async throws {
        let answer = try await Self.answer([Self.record(done: [.holdSeat])], at: Self.start.addingTimeInterval(-3_600))
        #expect(answer.result.crossings.map(\.seconds) == [0])
    }

    @Test func noStuckCrossingIsAnEmptyList() async throws {
        let answer = try await Self.answer([], at: Self.start)
        #expect(answer.ok)
        #expect(answer.result.crossings.isEmpty)
    }

    @Test func itIsAReadSoItTakesNoArgsAndNoApproval() {
        #expect(EloProtocolTests.command(EloProtocolTests.request("mac.stuck", "{}")) == .macStuck)
        #expect(EloProtocolTests.failure(EloProtocolTests.request("mac.stuck", #"{"session":"x"}"#)) == .badArgs)
        #expect(EloProtocolTests.failure(EloProtocolTests.request("mac.stuck", "{}", extra: EloProtocolTests.approval)) == .badArgs)
        #expect(!Elo.Action.macStuck.changesTheMac)
    }

    @Test func theLastStepIsAlwaysOneOfTheFixedStepTitles() {
        for step in CrossingStep.allCases {
            #expect(!step.title.contains("/") && !step.title.contains("\\"), "\(step.title)")
            var record = Self.record(done: [step])
            record.agent.macFolder = "/Users/dev/work/hidden-project"
            let sent = EloOut.Stuck(record, now: Self.start)
            #expect(sent.lastStep == (step == .preflight ? nil : step.title))
        }
    }

    @Test func theMacCardAndTheEloReadTheSameSteps() {
        let record = Self.record(done: [.preflight, .holdSeat, .stopAgent], undone: [.stopAgent])
        let card = StuckCrossing(record: record, problems: [])
        let sent = EloOut.Stuck(record, now: Self.start)
        #expect(card.reached == "O último passo feito foi \"\(sent.lastStep ?? "")\". A Bridge já desfez parte dela.")
        #expect(sent.partlyUndone)
    }
}
