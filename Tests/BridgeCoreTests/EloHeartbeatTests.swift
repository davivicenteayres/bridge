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
        var park = EloParkProgress(of: 2)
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

    func feed(_ event: ParkEvent) {
        let (send, step) = state.withLock { ($0.progress, $0.park.apply(event)) }
        if let step { send?(step) }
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
        let run = Task { await moves.run(.park(now: false), progress: lines.add) }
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
        let run = Task { await moves.run(.park(now: false), progress: lines.add) }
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
        let run = Task { await moves.run(.park(now: false), progress: lines.add) }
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
        #expect(EloParkProgress.waitingStep([named]) == "esperando o turno de side-project-b1")
        #expect(EloParkProgress.waitingStep([unnamed]) == "esperando o turno de web-server")
        #expect(EloParkProgress.waitingStep([named, unnamed]) == "esperando o turno de 2 sessões")
        #expect(EloParkProgress.waitingStep([]) == nil)
    }

    @Test func aSessionNameGoesOutEscapedLikeEveryOtherLine() throws {
        let agent = Agent(
            pid: 4103, block: "block:4103", claudeSessionID: "5af853de-38d0-483b-94c0-0f58eb87dc79", cwd: "/Users/dev/code/side-project",
            args: "", sessionName: "revisão\u{2028}\"b1\"\n")
        let progress = EloProgress(step: EloParkProgress.waitingStep([agent]) ?? "", done: 0, of: 1)
        let line = EloRelay.asciiOnly(EloOut.line(EloOut.Event(id: "r-0009", event: progress)))
        #expect(line.unicodeScalars.allSatisfy { $0.isASCII && $0.value >= 0x20 })
        #expect(line.contains(#"revis\u00e3o\u2028\"b1\"\n"#))
        struct Read: Decodable {
            struct Event: Decodable { var step: String }
            var event: Event
        }
        #expect(try JSONDecoder().decode(Read.self, from: Data(line.utf8)).event.step == progress.step)
    }

    static func agent(_ pid: Int, _ name: String) -> Agent {
        Agent(
            pid: pid, block: "block:\(pid)", claudeSessionID: "5af853de-38d0-483b-94c0-0f58eb87dc7\(pid % 10)", cwd: "/Users/dev/code/side-project",
            args: "", sessionName: name)
    }

    @Test func whenTheFirstOfTwoTurnsEndsTheSignNamesTheOneStillWorking() async {
        let first = Self.agent(4101, "side-project-b1")
        let second = Self.agent(4102, "side-project-b2")
        let clock = ManualSleep()
        let target = WaitingTarget(first: nil)
        let lines = SentLines()
        let moves = Self.moves(target, clock)
        let run = Task { await moves.run(.park(now: false), progress: lines.add) }
        #expect(await eventually { target.holding && clock.pending == 1 })
        target.feed(.waiting(first))
        target.feed(.waiting(second))
        clock.pass()
        #expect(await eventually { clock.pending == 1 })
        #expect(lines.all.count == 2)
        clock.pass()
        #expect(await eventually { lines.all.count == 3 && clock.pending == 1 })
        #expect(lines.all.last?.step == "esperando o turno de 2 sessões")
        target.feed(.turnEnded(first))
        #expect(lines.all.last?.step == "esperando o turno de side-project-b2")
        clock.pass()
        #expect(await eventually { clock.pending == 1 })
        #expect(lines.all.count == 4)
        clock.pass()
        #expect(await eventually { lines.all.count == 5 && clock.pending == 1 })
        #expect(lines.all.last?.step == "esperando o turno de side-project-b2")
        target.release()
        _ = await run.value
        clock.pass()
    }

    @Test func theParkStepsFollowTheTurnsAndTheStops() {
        let first = Self.agent(4101, "side-project-b1")
        let second = Self.agent(4102, "side-project-b2")
        var park = EloParkProgress(of: 2)
        let steps = [
            ParkEvent.found([first, second]), .waiting(first), .waiting(second), .waiting(second), .turnEnded(second), .turnEnded(first),
            .stopping(first), .done(first, .parked), .stopping(second), .done(second, .leftRunning("ainda trabalhando")),
        ].compactMap { park.apply($0) }
        #expect(
            steps == [
                EloProgress(step: "esperando o turno de side-project-b1", done: 0, of: 2),
                EloProgress(step: "esperando o turno de 2 sessões", done: 0, of: 2),
                EloProgress(step: "esperando o turno de 2 sessões", done: 0, of: 2),
                EloProgress(step: "esperando o turno de side-project-b1", done: 0, of: 2),
                EloProgress(step: "desligando as sessões", done: 0, of: 2),
                EloProgress(step: "side-project-b1 parou", done: 1, of: 2),
                EloProgress(step: "side-project-b2 parou", done: 2, of: 2),
            ])
        #expect(park.moved == EloMoved(done: ["side-project-b1"], problems: ["side-project-b2 continua rodando no Mac."]))
    }
}
