import Foundation
import Synchronization
import Testing
@testable import BridgeCore

final class ManualSleep: Sendable {
    private struct State {
        var asked: [Duration] = []
        var waiting: [CheckedContinuation<Void, any Error>] = []
    }

    private let state = Mutex(State())

    @Sendable func sleep(_ duration: Duration) async throws {
        try await withCheckedThrowingContinuation { continuation in
            state.withLock {
                $0.asked.append(duration)
                $0.waiting.append(continuation)
            }
        }
    }

    var pending: Int { state.withLock { $0.waiting.count } }
    var asked: [Duration] { state.withLock { $0.asked } }

    func pass() {
        let next = state.withLock { $0.waiting.isEmpty ? nil : $0.waiting.removeFirst() }
        next?.resume()
    }
}

final class WaitingTarget: EloMoveTarget {
    private struct State {
        var gate: CheckedContinuation<Void, Never>?
        var progress: (@Sendable (EloProgress) -> Void)?
    }

    let first: EloProgress?
    private let state = Mutex(State())

    init(first: EloProgress?) {
        self.first = first
    }

    var holding: Bool { state.withLock { $0.gate != nil } }

    func parkCount() async -> Int { 1 }
    func resumeCount() async -> Int { 0 }
    func subject(_ move: EloMove) async -> Result<EloMoveSubject, Elo.Failure> { .failure(EloMoves.notHere(move)) }

    func run(_ move: EloMove, progress: @escaping @Sendable (EloProgress) -> Void) async -> Result<EloMoved, Elo.Failure> {
        if let first { progress(first) }
        await withCheckedContinuation { continuation in
            state.withLock {
                $0.progress = progress
                $0.gate = continuation
            }
        }
        return .success(EloMoved(done: ["side-project-b1"]))
    }

    func say(_ progress: EloProgress) {
        let send = state.withLock { $0.progress }
        send?(progress)
    }

    func release() {
        let gate = state.withLock { state in
            let gate = state.gate
            state.gate = nil
            return gate
        }
        gate?.resume()
    }
}

final class SentLines: Sendable {
    private let lines = Mutex<[EloProgress]>([])

    @Sendable func add(_ progress: EloProgress) { lines.withLock { $0.append(progress) } }
    var all: [EloProgress] { lines.withLock { $0 } }
}

func eventually(_ condition: () -> Bool) async -> Bool {
    for _ in 0..<100_000 {
        if condition() { return true }
        await Task.yield()
    }
    return condition()
}

@Suite struct EloHeartbeatTests {
    static let waiting = EloProgress(step: "esperando o turno de side-project-b1", done: 0, of: 1)

    static func moves(_ target: WaitingTarget, _ clock: ManualSleep) -> EloMoves {
        EloMoves(target: target, liveCrossing: { true }, stayHere: { StayHereList() }, sleep: clock.sleep)
    }

    @Test func threeMinutesOfWaitingSendSixSignsOfLifeAndThenTheNormalAnswer() async {
        let clock = ManualSleep()
        let target = WaitingTarget(first: Self.waiting)
        let lines = SentLines()
        let moves = Self.moves(target, clock)
        let run = Task { await moves.run(.park, progress: lines.add) }
        #expect(await eventually { target.holding && clock.pending == 1 })
        for passed in 1...6 {
            clock.pass()
            #expect(await eventually { lines.all.count == 1 + passed && clock.pending == 1 })
        }
        target.release()
        #expect(await run.value == .success(EloMoved(done: ["side-project-b1"])))
        clock.pass()
        for _ in 0..<1_000 { await Task.yield() }
        #expect(lines.all == Array(repeating: Self.waiting, count: 7))
        #expect(clock.asked == Array(repeating: .seconds(30), count: clock.asked.count))
    }

    @Test func aNewStepRestartsTheThirtySeconds() async {
        let clock = ManualSleep()
        let target = WaitingTarget(first: Self.waiting)
        let lines = SentLines()
        let moves = Self.moves(target, clock)
        let run = Task { await moves.run(.park, progress: lines.add) }
        #expect(await eventually { target.holding && clock.pending == 1 })
        clock.pass()
        #expect(await eventually { lines.all.count == 2 && clock.pending == 1 })
        let next = EloProgress(step: "side-project-b1 parou", done: 1, of: 1)
        target.say(next)
        clock.pass()
        #expect(await eventually { clock.pending == 1 })
        #expect(lines.all == [Self.waiting, Self.waiting, next])
        clock.pass()
        #expect(await eventually { lines.all.count == 4 && clock.pending == 1 })
        #expect(lines.all.last == next)
        target.release()
        _ = await run.value
        clock.pass()
    }

    @Test func anActionThatSaidNothingYetStillSendsASignOfLife() async {
        let clock = ManualSleep()
        let target = WaitingTarget(first: nil)
        let lines = SentLines()
        let moves = Self.moves(target, clock)
        let run = Task { await moves.run(.park, progress: lines.add) }
        #expect(await eventually { target.holding && clock.pending == 1 })
        clock.pass()
        #expect(await eventually { lines.all.count == 1 && clock.pending == 1 })
        #expect(lines.all == [EloProgress(step: "trabalhando", done: 0, of: 0)])
        target.release()
        _ = await run.value
        clock.pass()
    }

    @Test func theWaitSaysWhoseTurnItIs() {
        let named = Agent(
            pid: 4101, block: "block:4101", claudeSessionID: "5af853de-38d0-483b-94c0-0f58eb87dc79", cwd: "/Users/dev/code/side-project",
            args: "", sessionName: "side-project-b1")
        let unnamed = Agent(
            pid: 4102, block: "block:4102", claudeSessionID: "5af853de-38d0-483b-94c0-0f58eb87dc79", cwd: "/Users/dev/code/web-server", args: "")
        #expect(EloMoves.waitingStep(named) == "esperando o turno de side-project-b1")
        #expect(EloMoves.waitingStep(unnamed) == "esperando o turno de web-server")
    }

    @Test func aSessionNameGoesOutEscapedLikeEveryOtherLine() throws {
        let agent = Agent(
            pid: 4103, block: "block:4103", claudeSessionID: "5af853de-38d0-483b-94c0-0f58eb87dc79", cwd: "/Users/dev/code/side-project",
            args: "", sessionName: "revisão\u{2028}\"b1\"\n")
        let progress = EloProgress(step: EloMoves.waitingStep(agent), done: 0, of: 1)
        let line = EloRelay.asciiOnly(EloOut.line(EloOut.Event(id: "r-0009", event: progress)))
        #expect(line.unicodeScalars.allSatisfy { $0.isASCII && $0.value >= 0x20 })
        #expect(line.contains(#"revis\u00e3o\u2028\"b1\"\n"#))
        struct Read: Decodable {
            struct Event: Decodable { var step: String }
            var event: Event
        }
        #expect(try JSONDecoder().decode(Read.self, from: Data(line.utf8)).event.step == progress.step)
    }
}
