import Foundation
import Synchronization
import Testing
@testable import BridgeCore

final class FakeMoveTarget: EloMoveTarget {
    let running: Int
    let parked: Int
    let onMac: [String: EloMoveSubject]
    let onWindows: [String: EloMoveSubject]
    private let ran = Mutex<[EloMove]>([])

    init(running: Int = 2, parked: Int = 0, onMac: [String: EloMoveSubject] = [:], onWindows: [String: EloMoveSubject] = [:]) {
        self.running = running
        self.parked = parked
        self.onMac = onMac
        self.onWindows = onWindows
    }

    var runs: [EloMove] { ran.withLock { $0 } }

    func parkCount() async -> Int { running }
    func resumeCount() async -> Int { parked }

    func subject(_ move: EloMove) async -> Result<EloMoveSubject, Elo.Failure> {
        let found: EloMoveSubject? =
            switch move {
            case .toWindows(let session): onMac[session]
            case .toMac(let session): onWindows[session]
            case .park, .resume: nil
            }
        return found.map { .success($0) } ?? .failure(EloMoves.notHere(move))
    }

    func run(_ move: EloMove, progress: @escaping @Sendable (EloProgress) -> Void) async -> Result<EloMoved, Elo.Failure> {
        ran.withLock { $0.append(move) }
        progress(EloProgress(step: "primeiro passo", done: 1, of: 2))
        progress(EloProgress(step: "segundo passo", done: 2, of: 2))
        return .success(EloMoved(done: ["b1"]))
    }
}

@Suite struct EloMovesTests {
    static let session = "5af853de-38d0-483b-94c0-0f58eb87dc79"
    static let hello = #"{"elo":1,"type":"hello","side":"windows","bridge":"0.1.0"}"#
    static let subject = EloMoveSubject(name: "b1", project: "side-project", macFolder: "/Users/dev/code/side-project")

    static func request(_ action: String, _ args: String = "{}") -> String {
        #"{"elo":1,"type":"request","id":"r-9","action":"\#(action)","args":\#(args),\#(EloProtocolTests.approval)}"#
    }

    static func talk(_ target: FakeMoveTarget, live: Bool = true, stayHere: StayHereList = StayHereList()) async -> EloConversation {
        let moves = EloMoves(target: target, liveCrossing: { live }, stayHere: { stayHere })
        let talk = EloConversation(mac: FakeEloMac(), moves: moves)
        _ = await talk.receive(hello)
        return talk
    }

    static func lines(_ talk: EloConversation, _ line: String) async -> [String] {
        let emitted = Mutex<[String]>([])
        let reply = await talk.receive(line, emit: { out in emitted.withLock { $0.append(out) } })
        return emitted.withLock { $0 } + reply.lines
    }

    @Test func theHelloListsTheMovesOnlyWhenTheMacServesThem() async {
        let with = EloConversation(mac: FakeEloMac(), moves: EloMoves(target: FakeMoveTarget())).opening()
        let without = EloConversation(mac: FakeEloMac()).opening()
        #expect(with.contains("mac.park") && with.contains("crossing.toMac"))
        #expect(!without.contains("mac.park"))
    }

    @Test func parkSendsProgressBeforeTheAnswer() async throws {
        let target = FakeMoveTarget()
        let out = await Self.lines(await Self.talk(target), Self.request("mac.park"))
        #expect(out.count == 3)
        #expect(out[0] == #"{"elo":1,"event":{"done":1,"of":2,"step":"primeiro passo"},"id":"r-9","type":"event"}"#)
        #expect(out[1].contains(#""done":2"#))
        #expect(out[2] == #"{"elo":1,"id":"r-9","ok":true,"result":{"done":["b1"],"problems":[]},"type":"response"}"#)
        #expect(target.runs == [.park])
    }

    @Test func withNothingToParkOrResumeNothingRuns() async {
        let target = FakeMoveTarget(running: 0)
        let talk = await Self.talk(target)
        let park = await Self.lines(talk, Self.request("mac.park"))
        let resume = await Self.lines(talk, Self.request("mac.resume"))
        #expect(park.count == 1 && park[0].contains(#""code":"not_found""#))
        #expect(resume.count == 1 && resume[0].contains("Não há sessão desligada"))
        #expect(target.runs.isEmpty)
    }

    @Test func theLockedPonteRefusesWithItsOwnSentence() async {
        let target = FakeMoveTarget(onWindows: [Self.session: Self.subject])
        let out = await Self.lines(await Self.talk(target, live: false), Self.request("crossing.toMac", #"{"session":"\#(Self.session)"}"#))
        #expect(out.count == 1)
        #expect(out[0].contains(#""code":"not_allowed""#))
        #expect(out[0].contains(LiveCrossingSwitch.offReason))
        #expect(target.runs.isEmpty)
    }

    @Test func aFolderThatNeverLeavesRefusesTheCrossing() async {
        let target = FakeMoveTarget(onMac: [Self.session: Self.subject])
        var list = StayHereList()
        _ = list.add("/Users/dev/code/side-project")
        let out = await Self.lines(await Self.talk(target, stayHere: list), Self.request("crossing.toWindows", #"{"session":"\#(Self.session)"}"#))
        #expect(out.count == 1 && out[0].contains(#""code":"not_allowed""#))
        #expect(target.runs.isEmpty)
    }

    @Test func anUnreadableStayHereListStopsEveryone() async {
        let target = FakeMoveTarget(onMac: [Self.session: Self.subject])
        let moves = EloMoves(target: target, liveCrossing: { true }, stayHere: { throw CocoaError(.fileReadCorruptFile) })
        let result = await moves.check(.toWindows(session: Self.session))
        #expect(result == .failure(Elo.Failure(.notAllowed, "Não consegui ler a lista \"nunca sai daqui\": ninguém muda de computador até ela voltar.")))
    }

    @Test func aSessionThatIsNotThereIsNotFound() async {
        let target = FakeMoveTarget()
        let out = await Self.lines(await Self.talk(target), Self.request("crossing.toWindows", #"{"session":"\#(Self.session)"}"#))
        #expect(out.count == 1 && out[0].contains(#""code":"not_found""#) && out[0].contains("no Mac"))
        #expect(target.runs.isEmpty)
    }

    @Test func aCrossingThatPassesTheLocksRuns() async throws {
        let target = FakeMoveTarget(onWindows: [Self.session: Self.subject])
        let moves = EloMoves(target: target, liveCrossing: { true }, stayHere: { StayHereList() })
        #expect(await moves.check(.toMac(session: Self.session)) == .success(["b1 (side-project) vai do Windows pro Mac."]))
        let out = await Self.lines(await Self.talk(target), Self.request("crossing.toMac", #"{"session":"\#(Self.session)"}"#))
        #expect(out.count == 3 && out[2].contains(#""ok":true"#))
        #expect(target.runs == [.toMac(session: Self.session)])
    }

    @Test func withoutTheMovesTheMacSaysItDoesNotServeThem() async {
        let talk = EloConversation(mac: FakeEloMac())
        _ = await talk.receive(Self.hello)
        let out = await Self.lines(talk, Self.request("mac.park"))
        #expect(out.count == 1 && out[0].contains("ainda não atende"))
    }

    @Test func theSummarySaysHowManySessions() async {
        let target = FakeMoveTarget(running: 1, parked: 3)
        let moves = EloMoves(target: target)
        #expect(await moves.check(.park) == .success(["Desligar tudo no Mac: 1 sessão param num ponto seguro."]))
        #expect(await moves.check(.resume) == .success(["Religar o Mac: 3 sessões voltam de onde pararam."]))
    }
}

@Suite struct EloMoveAppRulesTests {
    @Test func aNamedSessionThatFailedIsNeverCountedAsBack() {
        let parked = [
            ParkedSession(sessionID: "5af853de-38d0-483b-94c0-0f58eb87dc79", shortID: "5af853de", name: "b1", cwd: "/Users/dev/code/side-project"),
            ParkedSession(sessionID: "0f0f0f0f-1111-4222-8333-444455556666", shortID: "0f0f0f0f", name: "b2", cwd: "/Users/dev/code/web-server"),
        ]
        let moved = EloMoved.resumed(parked, failures: ["5af853de-38d0-483b-94c0-0f58eb87dc79": "a sessão não voltou", "": "o diário não salvou"])
        #expect(moved.done == ["b2"])
        #expect(moved.problems == ["b1: a sessão não voltou", "o diário não salvou"])
    }

    @Test func whileTheEloMovesTheScreenStartsNothing() {
        let busy = MacBusy(elo: .toWindows(session: "5af853de-38d0-483b-94c0-0f58eb87dc79"))
        #expect(!busy.canCross)
        #expect(!busy.canPark)
        #expect(!busy.canSwitchMode)
        #expect(!busy.canStartElo)
    }

    @Test func whileTheScreenMovesTheEloWaits() {
        #expect(!MacBusy(crossing: true).canStartElo)
        #expect(!MacBusy(parking: true).canStartElo)
        #expect(!MacBusy(switching: true).canStartElo)
        #expect(MacBusy().canStartElo && MacBusy().canCross && MacBusy().canPark && MacBusy().canSwitchMode)
    }
}
