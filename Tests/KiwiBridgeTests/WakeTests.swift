import Foundation
import Testing

@testable import BridgeCore
@testable import KiwiBridge

@MainActor @Suite struct WakeTests {
    static let sid = "4c86d518-b982-4015-a022-6f47f914e501"

    static func session(_ state: BackgroundSession.State, pid: Int? = nil) -> BackgroundSession {
        BackgroundSession(
            shortID: "4c86d518", sessionID: sid, name: "b1", cwd: "/Users/dev/code/side-project", kind: .background, state: state, pid: pid, startedAt: .now)
    }

    static func model(onMac: [BackgroundSession], onWindows: [BackgroundSession] = []) async throws -> AppModel {
        let model = AppModel(demo: true, demoService: DemoService(onMac: onMac, onWindows: onWindows, stops: [:], pace: 0.02))
        for _ in 0..<2000 where model.sessions(on: .mac) == nil || model.sessions(on: .windows) == nil {
            await model.refresh()
            try await Task.sleep(for: .milliseconds(5))
        }
        return model
    }

    @Test func onlyWhoSleepsOrWaitsCanBeResumed() async throws {
        let model = try await Self.model(onMac: [Self.session(.blocked)])
        for (state, can) in [(BackgroundSession.State.blocked, true), (.done, true), (.working, true), (.stopped, false), (.failed, true)] {
            #expect(model.canWake(Self.session(state), on: .mac) == can)
        }
        #expect(!model.canWake(Self.session(.blocked, pid: 7), on: .mac))
    }

    @Test func anAgentRunningOnTheOtherComputerIsNotResumedHere() async throws {
        let model = try await Self.model(onMac: [Self.session(.blocked)], onWindows: [Self.session(.working, pid: 7)])
        #expect(!model.canWake(Self.session(.blocked), on: .mac))
        await model.wake(Self.session(.blocked), on: .mac)
        #expect(model.sessionNotice == nil)
    }

    @Test func resumingSaysSo() async throws {
        let model = try await Self.model(onMac: [Self.session(.blocked)])
        await model.wake(Self.session(.blocked), on: .mac)
        #expect(model.sessionNotice == "O agente b1 voltou a rodar no Mac, na mesma conversa.")
        #expect(model.waking.isEmpty)
    }

    @Test func whoWaitedForThePersonNeedsAMessage() {
        let said = AppModel.said(of: .backUnasked, "b1", on: .mac)
        #expect(said == "O agente b1 voltou a rodar, mas o Claude Code não repete a pergunta. Mande uma mensagem pra ele continuar.")
    }

    @Test func whoMayHaveAskedNeedsAMessage() {
        let said = AppModel.said(of: .backUnsure, "b1", on: .mac)
        #expect(said == "O agente b1 voltou a rodar. Não deu pra saber se ele tinha uma pergunta pra você. Mande uma mensagem pra ele continuar.")
    }

    @Test func aCopyIsNotSaidToBeTheAgent() {
        let said = AppModel.said(of: .copied("c9f0f45b"), "b1", on: .mac)
        #expect(said.contains("uma cópia de b1 (c9f0f45b)") && said.contains("o original continua na lista"))
        #expect(!said.contains("voltou a rodar"))
    }

    @Test func whatWasSaidStaysOnlyWhileTheListAgrees() {
        func list(_ sessions: [BackgroundSession], problem: String? = nil) -> BackgroundSessionList {
            BackgroundSessionList(device: .mac, sessions: sessions, problem: problem)
        }
        func stays(_ seen: StartedSession.Seen, _ list: BackgroundSessionList) -> Bool { AppModel.stillTrue("4c86d518", seen, in: list) }
        #expect(stays(.notYet, list([Self.session(.blocked)])))
        #expect(!stays(.notYet, list([Self.session(.working, pid: 7)])))
        #expect(!stays(.unseen, list([Self.session(.done)])))
        #expect(!stays(.notYet, list([])))
        #expect(stays(.unseen, list([])))
        #expect(stays(.notYet, list([], problem: "sem daemon")))
    }
}
