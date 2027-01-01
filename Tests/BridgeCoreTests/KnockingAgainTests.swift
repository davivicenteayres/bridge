import Foundation
import Synchronization
import Testing

@testable import BridgeCore

private final class Door: CommandRunner {
    let answers: Mutex<[CommandResult]>
    let knocks = Mutex(0)
    init(_ answers: [CommandResult]) { self.answers = Mutex(answers) }

    func run(_ executable: String, _ arguments: [String], stdin: Data?, timeout: Duration, onLine: (@Sendable (String) -> Void)?) async -> CommandResult {
        knocks.withLock { $0 += 1 }
        return answers.withLock { $0.removeFirst() }
    }
}

@Suite struct KnockingAgainTests {
    static let full = CommandResult(exitCode: 255, stderr: "kex_exchange_identification: read: Connection reset by peer\r\n")
    static let fine = CommandResult(exitCode: 0, stdout: "certo")

    private func ask(_ answers: [CommandResult]) async -> (CommandResult, Int) {
        let door = Door(answers)
        var config = BridgeConfig()
        config.beforeKnockingAgain = .zero
        let answer = await WindowsBridge(config: config, runner: door).ssh("windows", "x")
        return (answer, door.knocks.withLock { $0 })
    }

    @Test func aConnectionRefusedBeforeAnythingRanIsTriedOnceMore() async {
        let (answer, knocks) = await ask([Self.full, Self.fine])
        #expect(answer.stdout == "certo" && knocks == 2)
        let (still, twice) = await ask([Self.full, Self.full, Self.fine])
        #expect(still.exitCode == 255 && twice == 2)
    }

    @Test(arguments: [
        fine, CommandResult(exitCode: 255, stderr: "ssh: connect to host windows port 22: Operation timed out"),
        CommandResult(exitCode: 255, stderr: "client_loop: send disconnect: Broken pipe"), CommandResult(exitCode: 1, stderr: "kex_exchange_identification"),
        CommandResult(exitCode: 255, stdout: "feito", stderr: "kex_exchange_identification"),
    ]) func whatMayHaveRunIsNeverRepeated(answer: CommandResult) async {
        #expect(await ask([answer, Self.fine]).1 == 1)
    }
}
