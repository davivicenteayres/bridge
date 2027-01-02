import Foundation
import Testing

@testable import BridgeCore
@testable import KiwiBridge

@MainActor @Suite struct GoToTerminalTests {
    private func agent(_ id: String) -> Agent {
        Agent(
            pid: 42, block: Agent.terminalSessionPrefix + id, claudeSessionID: id, cwd: "/Users/dev/web", args: "", source: "mac", runningSeconds: 0,
            sessionName: id)
    }

    @Test("à espera da licença do macOS, um segundo clique não abre outra espera, e os outros agentes continuam a responder")
    func aSecondClickDoesNotWaitTwice() async throws {
        let model = AppModel(demo: true)
        let (first, other) = (agent("a"), agent("b"))
        let (answers, person) = AsyncStream.makeStream(of: Void.self)
        var asked = 0
        let waiting = Task {
            await model.goToTerminal(first) { _ in
                asked += 1
                for await _ in answers { break }
                return .appOnly(.terminal, .noPermission)
            }
        }
        for _ in 0..<400 where asked == 0 { try await Task.sleep(for: .milliseconds(5)) }
        #expect(model.goingToTerminal == [first.id])
        await model.goToTerminal(first) { _ in
            asked += 1
            return .gone
        }
        #expect(asked == 1 && model.terminalNotices[first.id] == nil)
        await model.goToTerminal(other) { _ in .gone }
        #expect(model.terminalNotices[other.id] == TerminalFocus.Outcome.gone.says)
        person.yield()
        await waiting.value
        #expect(model.goingToTerminal.isEmpty)
        #expect(model.terminalNotices[first.id]?.contains("Ajustes do Sistema") == true)
        await model.goToTerminal(first) { _ in .focused(.terminal) }
        #expect(model.terminalNotices[first.id] == nil)
    }
}
