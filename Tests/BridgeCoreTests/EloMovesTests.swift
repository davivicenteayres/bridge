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

@Suite final class EloMovesTests {
    static let session = "5af853de-38d0-483b-94c0-0f58eb87dc79"
    static let hello = #"{"elo":1,"type":"hello","side":"windows","bridge":"0.1.0"}"#
    static let subject = EloMoveSubject(name: "b1", project: "side-project", macFolder: "/Users/dev/code/side-project")
    static let toMac = #"{"session":"\#(session)"}"#

    struct Challenged: Decodable {
        struct Result: Decodable { var nonce: String }
        var result: Result?
    }

    let folder = FileManager.default.temporaryDirectory.appending(path: "elo-moves-\(UUID().uuidString)")
    let key: TestHelloKey

    init() throws { key = try TestHelloKey() }

    deinit { try? FileManager.default.removeItem(at: folder) }

    func talk(_ target: FakeMoveTarget, live: Bool = true, stayHere: StayHereList = StayHereList()) async throws -> EloConversation {
        let store = EloKeyStore(url: folder.appending(path: "elo-keys.json"))
        try store.add(EloKey(name: "windows-hello", publicKey: key.spki.base64EncodedString(), addedAt: Date()))
        let moves = EloMoves(target: target, liveCrossing: { live }, stayHere: { stayHere })
        let talk = EloConversation(mac: FakeEloMac(), moves: moves, keys: store)
        _ = await talk.receive(Self.hello)
        return talk
    }

    func send(_ talk: EloConversation, _ action: String, _ args: String = "{}", signer: TestHelloKey? = nil) async throws -> [String] {
        let asked = #"{"elo":1,"type":"request","id":"c-1","action":"elo.challenge","args":{"action":"\#(action)","args":\#(args)}}"#
        let challenge = await talk.receive(asked).lines
        guard let nonce = try JSONDecoder().decode(Challenged.self, from: Data(try #require(challenge.first).utf8)).result?.nonce else {
            return challenge
        }
        let plain = #"{"elo":1,"type":"request","id":"r-9","action":"\#(action)","args":\#(args)}"#
        let command = try #require(EloProtocolTests.command(plain))
        guard case .success(let checked) = await talk.checked(command), let body = EloApproval.body(command, checked: checked) else {
            throw CocoaError(.coderInvalidValue)
        }
        let signature = try (signer ?? key).sign(EloApproval.text(body: body, nonce: nonce))
        let line =
            #"{"elo":1,"type":"request","id":"r-9","action":"\#(action)","args":\#(args),"approval":{"key":"windows-hello","nonce":"\#(nonce)","signature":"\#(signature)"}}"#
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
        let out = try await send(try await talk(target), "mac.park")
        try #require(out.count == 3)
        #expect(out[0] == #"{"elo":1,"event":{"done":1,"of":2,"step":"primeiro passo"},"id":"r-9","type":"event"}"#)
        #expect(out[1].contains(#""done":2"#))
        #expect(out[2] == #"{"elo":1,"id":"r-9","ok":true,"result":{"done":["b1"],"problems":[]},"type":"response"}"#)
        #expect(target.runs == [.park(now: false)])
    }

    @Test func parkNowReachesTheMacAsNow() async throws {
        let target = FakeMoveTarget()
        let out = try await send(try await talk(target), "mac.park", #"{"now":true}"#)
        #expect(out.last?.contains(#""ok":true"#) == true)
        #expect(target.runs == [.park(now: true)])
    }

    @Test func aSignatureFromAnotherKeyNeverReachesTheMove() async throws {
        let target = FakeMoveTarget()
        let out = try await send(try await talk(target), "mac.park", signer: try TestHelloKey())
        #expect(out.count == 1 && out[0].contains(#""code":"not_allowed""#))
        #expect(target.runs.isEmpty)
    }

    @Test func aMadeUpApprovalNeverReachesTheMove() async throws {
        let target = FakeMoveTarget()
        let talk = try await talk(target)
        let line = #"{"elo":1,"type":"request","id":"r-9","action":"mac.park","args":{},\#(EloProtocolTests.approval)}"#
        let out = await talk.receive(line).lines
        #expect(out.count == 1 && out[0].contains(#""code":"not_allowed""#))
        #expect(target.runs.isEmpty)
    }

    @Test func withNothingToParkOrResumeNothingRuns() async throws {
        let target = FakeMoveTarget(running: 0)
        let talk = try await talk(target)
        let park = try await send(talk, "mac.park")
        let resume = try await send(talk, "mac.resume")
        #expect(park.count == 1 && park[0].contains(#""code":"not_found""#))
        #expect(resume.count == 1 && resume[0].contains("Não há agente desligado"))
        #expect(target.runs.isEmpty)
    }

    @Test func theLockedPonteRefusesWithItsOwnSentence() async throws {
        let target = FakeMoveTarget(onWindows: [Self.session: Self.subject])
        let out = try await send(try await talk(target, live: false), "crossing.toMac", Self.toMac)
        #expect(out.count == 1)
        #expect(out[0].contains(#""code":"not_allowed""#))
        #expect(out[0].contains(LiveCrossingSwitch.offReason))
        #expect(target.runs.isEmpty)
    }

    @Test func aFolderThatNeverLeavesRefusesTheCrossing() async throws {
        let target = FakeMoveTarget(onMac: [Self.session: Self.subject])
        var list = StayHereList()
        _ = list.add("/Users/dev/code/side-project")
        let out = try await send(try await talk(target, stayHere: list), "crossing.toWindows", Self.toMac)
        #expect(out.count == 1 && out[0].contains(#""code":"not_allowed""#))
        #expect(out[0].contains("nunca sai daqui") && !out[0].contains("/Users/"), "\(out)")
        #expect(target.runs.isEmpty)
    }

    @Test func anUnreadableStayHereListStopsEveryone() async {
        let target = FakeMoveTarget(onMac: [Self.session: Self.subject])
        let moves = EloMoves(target: target, liveCrossing: { true }, stayHere: { throw CocoaError(.fileReadCorruptFile) })
        let result = await moves.check(.toWindows(session: Self.session))
        #expect(result == .failure(Elo.Failure(.notAllowed, "Não consegui ler a lista \"nunca sai daqui\": ninguém muda de computador até ela voltar.")))
    }

    @Test func aSessionThatIsNotThereIsNotFound() async throws {
        let target = FakeMoveTarget()
        let out = try await send(try await talk(target), "crossing.toWindows", Self.toMac)
        #expect(out.count == 1 && out[0].contains(#""code":"not_found""#) && out[0].contains("no Mac"))
        #expect(target.runs.isEmpty)
    }

    @Test func theWindowsCardSaysBeforeTheHelloThatTheFilesStay() async {
        var loose = Self.subject
        loose.filesStay = true
        let target = FakeMoveTarget(onMac: [Self.session: loose], onWindows: [Self.session: loose])
        let moves = EloMoves(target: target, liveCrossing: { true }, stayHere: { StayHereList() })
        #expect(
            await moves.check(.toMac(session: Self.session))
                == .success(["b1 (side-project) vai do Windows pro Mac. Só a conversa: os arquivos ficam no Windows."]))
        #expect(
            await moves.check(.toWindows(session: Self.session))
                == .success(["b1 (side-project) vai do Mac pro Windows. Só a conversa: os arquivos ficam no Mac."]))
    }

    @Test func aCrossingThatPassesTheLocksRuns() async throws {
        let target = FakeMoveTarget(onWindows: [Self.session: Self.subject])
        let moves = EloMoves(target: target, liveCrossing: { true }, stayHere: { StayHereList() })
        #expect(await moves.check(.toMac(session: Self.session)) == .success(["b1 (side-project) vai do Windows pro Mac."]))
        let out = try await send(try await talk(target), "crossing.toMac", Self.toMac)
        #expect(out.count == 3 && out[2].contains(#""ok":true"#))
        #expect(target.runs == [.toMac(session: Self.session)])
    }

    @Test func withoutTheMovesTheMacSaysItDoesNotServeThem() async throws {
        let store = EloKeyStore(url: folder.appending(path: "elo-keys.json"))
        try store.add(EloKey(name: "windows-hello", publicKey: key.spki.base64EncodedString(), addedAt: Date()))
        let talk = EloConversation(mac: FakeEloMac(), keys: store)
        _ = await talk.receive(Self.hello)
        let out = try await send(talk, "mac.park")
        #expect(out.count == 1 && out[0].contains("ainda não atende"))
    }

    @Test func theSummarySaysHowManySessions() async {
        let target = FakeMoveTarget(running: 1, parked: 3)
        let moves = EloMoves(target: target)
        #expect(await moves.check(.park(now: false)) == .success(["Desligar tudo no Mac: 1 agente param num ponto seguro."]))
        #expect(
            await moves.check(.park(now: true)) == .success(["Desligar agora no Mac: 1 agente param já, sem esperar um ponto seguro."]))
        #expect(await moves.check(.resume) == .success(["Religar o Mac: 3 agentes voltam de onde pararam."]))
    }
}

@Suite struct EloMoveAppRulesTests {
    @Test func aNamedSessionThatFailedIsNeverCountedAsBack() {
        let parked = [
            ParkedSession(sessionID: "5af853de-38d0-483b-94c0-0f58eb87dc79", shortID: "5af853de", name: "b1", cwd: "/Users/dev/code/side-project"),
            ParkedSession(sessionID: "0f0f0f0f-1111-4222-8333-444455556666", shortID: "0f0f0f0f", name: "b2", cwd: "/Users/dev/code/web-server"),
        ]
        let moved = EloMoved.resumed(parked, MacReturn(failures: ["5af853de-38d0-483b-94c0-0f58eb87dc79": "o agente não voltou", "": "o diário não salvou"]))
        #expect(moved.done == ["b2"])
        #expect(moved.problems == ["b1 não voltou.", "Não consegui religar tudo no Mac."])
        let needed = EloMoved.resumed(parked, MacReturn(needs: ["5af853de-38d0-483b-94c0-0f58eb87dc79": "mande uma mensagem"]))
        #expect(needed.done == ["b1", "b2"] && needed.problems == ["mande uma mensagem"])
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

    @Test func theScreenSaysWhatTheWindowsIsDoingWhileTheButtonsAreOff() {
        #expect(MacBusy().eloLine == nil)
        #expect(MacBusy(crossing: true).eloLine == nil)
        let lines = [
            MacBusy(elo: .park(now: false)), MacBusy(elo: .resume), MacBusy(elo: .toWindows(session: "a")), MacBusy(elo: .toMac(session: "a")),
        ].compactMap(\.eloLine)
        #expect(Set(lines).count == 4)
        for line in lines {
            #expect(line.hasPrefix("O Windows está "))
            #expect(line.hasSuffix(" Os botões voltam quando ele terminar."))
            #expect(!line.contains("PC") && !line.contains("elo"))
            #expect(line.count <= 110)
        }
        #expect(MacBusy(elo: .park(now: false)).eloLine == "O Windows está estacionando os agentes do Mac. Os botões voltam quando ele terminar.")
    }
}
