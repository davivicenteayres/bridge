import BridgeCore
import Foundation
import Testing

@testable import KiwiBridge

@MainActor @Suite("Pastas da folha Novo agente")
struct NewAgentFoldersTests {
    static func session(_ id: String, in folder: String, kind: BackgroundSession.Kind = .background) -> BackgroundSession {
        BackgroundSession(
            shortID: id, sessionID: "\(id)-0000-4000-8000-000000000000", name: "side-project-b1", cwd: folder, kind: kind, state: .working, pid: 42,
            status: .busy, startedAt: Date(timeIntervalSince1970: 0))
    }

    static let running = [session("0a1b2c3d", in: "/Users/dev/code/side-project"), session("1a1b2c3d", in: "/Users/dev/code/side-project")]

    @Test("a folha aberta antes da primeira leitura relê as pastas quando os agentes chegam")
    func readsAgainWhenAgentsArrive() async throws {
        let model = AppModel(demo: true, demoOnMac: Self.running)
        let before = model.runningFolders(on: .mac)
        #expect(before.isEmpty)
        #expect(await model.folderChoices(on: .mac).used.isEmpty)
        await model.refresh()
        #expect(model.runningFolders(on: .mac) == ["/Users/dev/code/side-project"])
        #expect(await model.folderChoices(on: .mac).used == ["/Users/dev/code/side-project"])
    }

    @Test("o que muda num agente sem mudar a pasta não faz reler")
    func onlyFoldersCount() async {
        let one = AppModel(demo: true, demoOnMac: [Self.running[0]])
        let two = AppModel(demo: true, demoOnMac: Self.running)
        await one.refresh()
        await two.refresh()
        #expect(one.runningFolders(on: .mac) == two.runningFolders(on: .mac))
    }

    @Test("a pasta já escolhida fica na lista, mesmo que a leitura nova não a traga")
    func keepsTheChosenFolder() {
        let choices = FolderChoices(standard: "/Users/dev/Bridge", used: ["/Users/dev/code/a"])
        #expect(choices.keeping("/Users/dev/code/b").used == ["/Users/dev/code/a", "/Users/dev/code/b"])
        #expect(choices.keeping("/Users/dev/code/a") == choices)
        #expect(choices.keeping(nil) == choices)
    }
}
