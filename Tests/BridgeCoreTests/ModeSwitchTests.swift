import Foundation
import Synchronization
import Testing
@testable import BridgeCore

final class ScriptedRunner: CommandRunner {
    struct Rule {
        var target: String
        var prefix: String
        var answers: [CommandResult]
    }

    private let rules: Mutex<[Rule]>
    private let log = Mutex<[String]>([])

    init(_ rules: [Rule]) { self.rules = Mutex(rules) }

    var calls: [String] { log.withLock { $0 } }

    func run(
        _ executable: String, _ arguments: [String], stdin: Data?, timeout: Duration,
        onLine: (@Sendable (String) -> Void)?
    ) async -> CommandResult {
        let (target, command) =
            executable.hasSuffix("ssh")
            ? (arguments[arguments.count - 2], arguments[arguments.count - 1])
            : (executable, arguments.joined(separator: " "))
        log.withLock { $0.append("\(target): \(command)") }
        let answer: CommandResult? = rules.withLock { rules in
            guard let i = rules.firstIndex(where: { $0.target == target && command.hasPrefix($0.prefix) }) else { return nil }
            let first = rules[i].answers[0]
            if rules[i].answers.count > 1 { rules[i].answers.removeFirst() }
            return first
        }
        let result = answer ?? CommandResult(exitCode: 255, stderr: "nothing scripted for \(target): \(command)")
        if let onLine {
            for line in result.stdout.split(separator: "\n", omittingEmptySubsequences: false).dropLast() { onLine(String(line)) }
        }
        return result
    }
}

private let rexJSON = """
    {"clients":[{"client_id":"client:app1","info":{"kind":"app"}},
                {"client_id":"client:cli","principal":{"kind":"peer"}},
                {"client_id":"client:app2","info":{"kind":"app"}}]}
    """

func collect(_ stream: AsyncStream<ModeEvent>) async -> [ModeEvent] {
    var events: [ModeEvent] = []
    for await e in stream { events.append(e) }
    return events
}

func finalStates(_ events: [ModeEvent]) -> [ModeStep: StepState] {
    var states: [ModeStep: StepState] = [:]
    for case let .step(step, state) in events { states[step] = state }
    return states
}

@Suite struct ModeHelpersTests {
    @Test func rexAppClientsKeepsOnlyApps() {
        #expect(ModeRun.rexAppClients(rexJSON) == ["client:app1", "client:app2"])
        #expect(ModeRun.rexAppClients("not json") == [])
    }

    @Test func streamingDeliversLinesAsTheyCome() async {
        let lines = Mutex<[String]>([])
        let result = await ProcessRunner().run(
            "/bin/sh", ["-c", "printf 'um\\r\\ndois\\n'; sleep 0.1; echo erro >&2; printf 'tres'"],
            timeout: .seconds(5), onLine: { line in lines.withLock { $0.append(line) } })
        #expect(result.succeeded)
        #expect(result.stdout == "um\r\ndois\ntres")
        #expect(lines.withLock { $0 }.sorted() == ["dois", "erro", "tres", "um"])
        #expect(Array(lines.withLock { $0 }.filter { $0 != "erro" }) == ["um", "dois", "tres"])
    }

    @Test func droppingTheStreamCancelsTheSwitch() async throws {
        let sim = WindowsSim(sessions: [.alive("aa11bb22", "side-project-b1", busy: true)])
        let store = try tempParkedStore()
        let b = sim.bridge(store: store) { $0.turnWaitTimeout = .seconds(300) }
        let clock = ContinuousClock()
        let start = clock.now
        let task = Task { await collect(b.switchMode(to: .code)) }
        try? await Task.sleep(for: .milliseconds(300))
        task.cancel()
        _ = await task.value
        #expect(clock.now - start < .seconds(60))
        #expect(!sim.log.contains { $0.hasPrefix("claude stop") })
    }
}
