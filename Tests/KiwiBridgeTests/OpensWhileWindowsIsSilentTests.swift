import Foundation
import Testing

@testable import BridgeCore
@testable import KiwiBridge

@MainActor @Suite struct OpensWhileWindowsIsSilentTests {
    @Test("abrir um agente no Mac relê logo os do Mac, mesmo à espera de um Windows que não responde")
    func theListIsFreshAtOnce() async throws {
        let story = DemoStory.load(FirstOpenViewTests.repo.appending(path: "Resources/\(DemoStory.fileName).json"))
        let service = DemoService(onMac: story.sessions(on: .mac, now: .now), onWindows: [], stops: [:], pace: 0.02)
        let model = AppModel(demo: true, demoService: service)
        await model.refresh()
        let leaves = try #require(model.macSessions?.sessions.first)
        await service.state.read(in: .seconds(20))
        let waiting = Task { await model.refresh() }
        for _ in 0..<200 where !model.isRefreshing { try await Task.sleep(for: .milliseconds(5)) }
        try await Task.sleep(for: .milliseconds(300))
        await service.state.end(leaves.rowID)
        #expect(model.macSessions?.sessions.contains { $0.rowID == leaves.rowID } == true)
        let new = NewSession(device: .mac, preset: Preset.builtIns[0], folder: "/Users/dev/Bridge", name: "novo", message: "")
        #expect(await model.startSession(new, onStandard: false, trusting: nil, bypass: false) == .started)
        #expect(model.isRefreshing)
        #expect(model.macSessions?.sessions.contains { $0.rowID == leaves.rowID } == false)
        waiting.cancel()
    }
}
