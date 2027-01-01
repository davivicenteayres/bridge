import Foundation
import Synchronization
import Testing

@testable import BridgeCore
@testable import KiwiBridge

@MainActor @Suite struct LinkLanguageTests {
    @Test func windowsInEnglishReadsEnglishAndTheMacKeepsItsOwnWords() async throws {
        let line =
            #"[{"pid":11,"id":"7f3c2a11","cwd":"C:\\Users\\dev\\code\\side-project","kind":"background","startedAt":1797261269617,"sessionId":"5af853de-38d0-483b-94c0-0f58eb87dc79","name":"b1","status":"idle","state":"done"}]"#
        let service = DemoService(
            onMac: [], onWindows: try #require(BackgroundSessions.parseList(line)), stops: [2: .failedBack(.sendCode, "")], pace: 0.02)
        let model = AppModel(demo: true, demoService: service)
        for _ in 0..<2000 where model.plan.coming.count != 1 || model.mode != .code {
            await model.refresh()
            try await Task.sleep(for: .milliseconds(10))
        }
        model.bringHere()
        for _ in 0..<2000 where model.migrated.isEmpty || !model.busy.canStartElo {
            await model.refresh()
            try await Task.sleep(for: .milliseconds(10))
        }
        let session = try #require(model.migrated.first).record.agent.sessionID
        let steps = Mutex<[String]>([])
        let target = AppEloMoves(model: model)
        let result = await Language.answering(in: .en) {
            await target.run(.toWindows(session: session)) { step in steps.withLock { $0.append(step.step) } }
        }
        let (portuguese, english) = (ReturnStep.sendCode.title, Language.saying(in: .en) { ReturnStep.sendCode.title })
        #expect(portuguese != english)
        #expect(steps.withLock { $0.contains(english) && !$0.contains(portuguese) })
        guard case .failure(let failure) = result else {
            Issue.record("it should have failed")
            return
        }
        #expect(failure.message.hasPrefix("\(english): it didn't work on your Mac."), "\(failure.message)")
        let why = CrossingError.failedBack(.sendCode, Words.Crossing.commitsOnlyWindows).description
        let shown = try #require(model.crossing?.states.values.first)
        #expect(shown == .returned(why), "\(shown)")
    }
}
