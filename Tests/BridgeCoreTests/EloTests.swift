import Foundation
import Testing
@testable import BridgeCore

struct FakeEloMac: EloMac {
    var bridgeVersion = "0.1.0"
    var parkWait: Duration = .seconds(180)
    var list = BackgroundSessionList(
        device: .mac,
        sessions: [
            BackgroundSession(
                shortID: "5af853de", sessionID: "5af853de-38d0-483b-94c0-0f58eb87dc79", name: "side-project-b1", cwd: "/Users/dev/code/side-project",
                kind: .background, state: .working, pid: 4242, status: .busy, startedAt: Date(timeIntervalSince1970: 1_797_268_338)),
            BackgroundSession(
                shortID: "0f0f0f0f", sessionID: "0f0f0f0f-1111-4222-8333-444455556666", name: nil, cwd: "/Users/dev/code/web-server",
                kind: .interactive, state: .working, pid: 4343, startedAt: Date(timeIntervalSince1970: 1_797_268_000)),
        ])
    var channelSeats: ChannelSeats? = ChannelSeats(seats: [
        ChannelSeat(
            channel: "side-project", handle: "warm-koala", folder: "/Users/dev/code/side-project", pid: 4242,
            session: "5af853de-38d0-483b-94c0-0f58eb87dc79", role: "builder", state: .waiting, task: .init(id: "T7", title: "Exportar em PDF"),
            gate: .init(kind: "decision", ask: 57), link: "kiwi://open/0123456789abcdef0123456789abcdef?ask=57")
    ])

    func host() async -> MacHostState {
        MacHostState(
            onPower: true, lidOpen: true, externalDisplay: false, memory: Memory(usedBytes: 6_000, totalBytes: 16_000), availableBytes: 10_000)
    }

    func sessions() async -> BackgroundSessionList { list }
    func seats() async -> ChannelSeats? { channelSeats }
    func history() async -> GameHistory { GameHistory(sessions: []) }

    var macSettings = MacSettings(
        liveCrossing: true,
        stayHere: ["/Users/dev/code/private-notes", "/Users/dev/Documents/taxes"],
        projectFolders: ["side-project": "/Users/dev/code/side-project", "work/web-server": "/Users/dev/code/web-server"])

    func settings() async -> MacSettings { macSettings }

    var stuckRecords: [CrossingRecord] = []

    func stuck() async -> [CrossingRecord] { stuckRecords }
}

@Suite struct EloProtocolTests {
    static let session = "5af853de-38d0-483b-94c0-0f58eb87dc79"
    static let approval = #""approval":{"key":"windows-hello","nonce":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA","signature":"c2lnbmF0dXJl"}"#

    static func request(_ action: String, _ args: String, extra: String = "") -> String {
        #"{"elo":1,"type":"request","id":"r-1","action":"\#(action)","args":\#(args)\#(extra.isEmpty ? "" : "," + extra)}"#
    }

    static func command(_ line: String) -> Elo.Command? {
        guard case .request(let request) = Elo.parse(line) else { return nil }
        return request.command
    }

    static func failure(_ line: String) -> Elo.Code? {
        guard case .invalid(_, let failure) = Elo.parse(line) else { return nil }
        return failure.code
    }

    static func refusal(_ line: String) -> Elo.Failure? {
        guard case .invalid(_, let failure) = Elo.parse(line) else { return nil }
        return failure
    }

    @Test func readsTheWindowsHello() {
        #expect(Elo.parse(#"{"elo":1,"type":"hello","side":"windows","bridge":"0.1.0"}"#) == .hello(bridge: "0.1.0"))
        #expect(Self.failure(#"{"elo":1,"type":"hello","side":"mac","bridge":"0.1.0"}"#) == .badMessage)
        #expect(Self.failure(#"{"elo":1,"type":"hello","side":"windows","bridge":"0.1.0","x":1}"#) == .badMessage)
        #expect(Self.failure(#"{"elo":1,"type":"hello","side":"windows","bridge":"0.1 0"}"#) == .badMessage)
    }

    @Test func anotherVersionIsToldApart() {
        #expect(Elo.parse(#"{"elo":2,"type":"hello","side":"windows","bridge":"9"}"#) == .otherVersion)
    }

    @Test func readsEachReadAction() {
        #expect(Self.command(Self.request("mac.status", "{}")) == .macStatus)
        #expect(Self.command(Self.request("mac.sessions", "{}")) == .macSessions)
        #expect(Self.command(Self.request("mac.seats", "{}")) == .macSeats)
        #expect(Self.command(Self.request("mac.presets", "{}")) == .macPresets)
        #expect(Self.command(Self.request("mac.history", "{}")) == .macHistory)
        #expect(Self.command(Self.request("mac.settings", "{}")) == .macSettings)
        #expect(Self.failure(Self.request("mac.settings", #"{"x":1}"#)) == .badArgs)
        #expect(Self.command(Self.request("elo.ping", "{}")) == .eloPing)
    }

    @Test func thePingTakesNoArgsAndNoApproval() {
        #expect(Self.failure(Self.request("elo.ping", #"{"x":1}"#)) == .badArgs)
        #expect(Self.failure(Self.request("elo.ping", "{}", extra: Self.approval)) == .badArgs)
        #expect(Elo.Action.eloPing.changesTheMac == false)
        #expect(Self.failure(Self.request("elo.challenge", #"{"action":"elo.ping","args":{}}"#)) == .badArgs)
    }

    @Test func aFieldTooManyOrTooFewIsBadArgs() {
        #expect(Self.failure(Self.request("mac.status", #"{"x":1}"#)) == .badArgs)
        #expect(Self.failure(Self.request("session.stop", "{}")) == .badArgs)
        #expect(Self.failure(Self.request("session.stop", #"{"session":"\#(Self.session)","x":"y"}"#)) == .badArgs)
        #expect(Self.failure(Self.request("session.stop", #"{"request":"\#(Self.session)"}"#)) == .badArgs)
        #expect(Self.failure(#"{"elo":1,"type":"request","id":"r-1","action":"mac.status"}"#) == .badArgs)
        #expect(Self.failure(#"{"elo":1,"type":"request","id":"r-1","action":"mac.status","args":{},"more":1}"#) == .badMessage)
    }

    @Test func actionsOutsideTheListAreUnknown() {
        #expect(Self.failure(Self.request("shell.run", #"{"command":"rm -rf ~"}"#)) == .unknownAction)
        #expect(Self.failure(Self.request("MAC.STATUS", "{}")) == .unknownAction)
    }

    @Test func idsAreCheckedBeforeAnything() {
        #expect(Elo.parse(#"{"elo":1,"type":"request","id":"r 1","action":"mac.status","args":{}}"#) == .invalid(id: nil, Elo.Failure.badID))
        #expect(Elo.parse(#"{"elo":1,"type":"request","action":"mac.status","args":{}}"#) == .invalid(id: nil, Elo.Failure.badID))
        #expect(Self.failure(Self.request("session.stop", #"{"session":"5af853de"}"#)) == .badArgs)
        #expect(
            Self.command(Self.request("session.message", #"{"session":"\#(Self.session)","message":"oi"}"#))
                == .sessionMessage(Elo.Said(session: Self.session, message: "oi")))
        for args in [
            #"{"session":"\#(Self.session)"}"#, #"{"message":"oi"}"#, #"{"session":"x","message":"oi"}"#,
            #"{"session":"\#(Self.session)","message":"/clear"}"#, #"{"session":"\#(Self.session)","message":" "}"#,
            #"{"session":"\#(Self.session)","message":"oi","x":"y"}"#,
        ] {
            #expect(Self.failure(Self.request("session.message", args)) == .badArgs)
        }
        #expect(Self.failure(Self.request("session.stop", #"{"session":"--help"}"#)) == .badArgs)
        #expect(Self.failure(Self.request("build.approve", #"{"request":"req-1"}"#)) == .unknownAction)
    }

    @Test func notJSONOrTooLongIsABadMessage() {
        #expect(Elo.parse("oi") == .invalid(id: nil, Elo.Failure.notJSON))
        #expect(Elo.parse(#"{"elo":1}"#) == .invalid(id: nil, Elo.Failure.notJSON))
        let long = Self.request("mac.status", "{}", extra: #""pad":"\#(String(repeating: "a", count: Elo.maxLineBytes))""#)
        #expect(Elo.parse(long) == .invalid(id: nil, Elo.Failure.tooLong))
    }

    static let old = #"{"code":"mc2-abcDEF_123-xyz","nick":"b1","invite":"eyJ3aGF0Ijoia2l3aS1pbnZpdGUifQ"}"#

    static func start(_ rest: String) -> String {
        request("session.start", #"{"preset":"builder","project":"side-project"\#(rest)}"#, extra: approval)
    }

    struct MessageCase: Decodable {
        var message: String
        var ok: Bool
    }

    static func shared<T: Decodable>(_ name: String, as type: T.Type) throws -> T {
        let file = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .appending(path: "tauri/core/src/elo/\(name)")
        return try JSONDecoder().decode(type, from: Data(contentsOf: file))
    }

    @Test func aStartMayComeWithoutAMessage() {
        #expect(Self.command(Self.start("")) == .sessionStart(Elo.Start(preset: "builder", project: "side-project")))
        #expect(Self.failure(Self.start(#","message":null"#)) == .badArgs)
        #expect(Self.failure(Self.start(#","message":7"#)) == .badArgs)
        #expect(Self.failure(Self.start(#","prompt":"oi""#)) == .badArgs)
    }

    @Test func theSharedMessagesPassOrAreRefusedLikeOnTheWindows() throws {
        let cases = try Self.shared("message-cases.json", as: [MessageCase].self)
        #expect(cases.count > 40)
        for one in cases {
            #expect((Elo.messageProblem(one.message) == nil) == one.ok, "\(one.message.unicodeScalars.prefix(12).map(\.value))")
            let line = Self.start(#","message":\#(String(decoding: try JSONEncoder().encode(one.message), as: UTF8.self))"#)
            guard one.ok else {
                #expect(Self.refusal(line) == Elo.Failure(.badArgs, try #require(Elo.messageProblem(one.message))))
                continue
            }
            guard case .sessionStart(let start)? = Self.command(line), let message = start.message else {
                Issue.record("recusou uma mensagem boa")
                continue
            }
            #expect(Array(message.utf8) == Array(one.message.utf8))
        }
    }

    @Test func theRefusedCharactersAreTheSharedList() throws {
        let shared = try Self.shared("message-refused.json", as: [[String]].self)
        #expect(Elo.refusedInMessage.map { [$0.lowerBound, $0.upperBound] } == shared.map { $0.compactMap { UInt32($0, radix: 16) } })
    }

    @Test func anOldWindowsIsToldToUpdateInTheStartAndInTheChallenge() {
        #expect(Self.refusal(Self.start(#","join":\#(Self.old)"#)) == Elo.oldWindows)
        let challenge = Self.request(
            "elo.challenge", #"{"action":"session.start","args":{"preset":"builder","project":"side-project","join":\#(Self.old)}}"#)
        #expect(Self.refusal(challenge) == Elo.oldWindows)
        #expect(Elo.oldWindows.message.contains("desatualizada"))
    }

    @Test func aStartNamesTheProjectAndNeverCarriesAMacPath() {
        let folder = Self.request(
            "session.start", #"{"preset":"builder","folder":"/Users/dev/code/side-project"}"#, extra: Self.approval)
        #expect(Self.failure(folder) == .badArgs)
        for project in ["/Users/dev/code/x", "../x", "work/../x", "work//x", "work/", ".hidden", "-rf", "x y", ""] {
            #expect(!Elo.isProject(project))
            let line = Self.request("session.start", #"{"preset":"builder","project":"\#(project)"}"#, extra: Self.approval)
            #expect(Self.failure(line) == .badArgs)
        }
        #expect(Self.failure(Self.request("session.start", #"{"preset":"builder","project":null}"#, extra: Self.approval)) == .badArgs)
        #expect(Self.command(Self.request("session.start", #"{"preset":"builder"}"#, extra: Self.approval)) == .sessionStart(Elo.Start(preset: "builder")))
        for project in ["side-project", "work/web-server", "a.b_c"] {
            #expect(Elo.isProject(project))
        }
    }

    @Test func foldersAndNamesAreChecked() {
        for folder in ["code/x", "/Users/dev/../root", "/Users/dev/./x", "/Users/dev/x\ny", ""] {
            #expect(!Elo.isFolder(folder))
        }
        #expect(Elo.isFolder("/Users/dev/code/side project"))
        for name in ["-x", ".x", "a b", "", String(repeating: "a", count: 65), "a;b"] {
            #expect(!Elo.isName(name))
        }
        #expect(Elo.isName("side-project-b1"))
    }

    @Test func aReadNeverCarriesAnApproval() {
        #expect(Self.failure(Self.request("mac.status", "{}", extra: Self.approval)) == .badArgs)
    }

    @Test func aChangeCarriesItsApproval() throws {
        let line = Self.request("mac.park", "{}", extra: Self.approval)
        guard case .request(let request) = Elo.parse(line) else {
            Issue.record("não leu o pedido")
            return
        }
        #expect(request.command == .macPark(now: nil))
        #expect(request.approval?.key == "windows-hello")
        let badNonce = Self.request("mac.park", "{}", extra: #""approval":{"key":"windows-hello","nonce":"short","signature":"c2ln"}"#)
        #expect(Self.failure(badNonce) == .badArgs)
    }

    @Test func parkTakesAnOptionalNowAndNothingElse() {
        func command(_ args: String) -> Elo.Command? {
            guard case .request(let request) = Elo.parse(Self.request("mac.park", args, extra: Self.approval)) else { return nil }
            return request.command
        }
        #expect(command("{}") == .macPark(now: nil))
        #expect(command(#"{"now":true}"#) == .macPark(now: true))
        #expect(command(#"{"now":false}"#) == .macPark(now: false))
        for wrong in [#"{"now":"yes"}"#, #"{"now":1}"#, #"{"now":0}"#, #"{"now":null}"#] {
            #expect(Self.failure(Self.request("mac.park", wrong, extra: Self.approval)) == .badArgs)
        }
        #expect(Self.failure(Self.request("mac.park", #"{"now":true,"all":true}"#, extra: Self.approval)) == .badArgs)
    }

    @Test func aChallengeNamesAChangeWithItsArgs() {
        let line = Self.request("elo.challenge", #"{"action":"session.stop","args":{"session":"\#(Self.session)"}}"#)
        #expect(Self.command(line) == .eloChallenge(.sessionStop(session: Self.session)))
        #expect(Self.failure(Self.request("elo.challenge", #"{"action":"mac.status","args":{}}"#)) == .badArgs)
        #expect(Self.failure(Self.request("elo.challenge", #"{"action":"session.stop","args":{"session":"x"}}"#)) == .badArgs)
    }
}

@Suite struct EloConversationTests {
    static let hello = #"{"elo":1,"type":"hello","side":"windows","bridge":"0.1.0"}"#

    struct Answer: Decodable {
        struct Failure: Decodable { var code: String }
        var id: String?
        var ok: Bool
        var error: Failure?
    }

    static func answer(_ line: String?) throws -> Answer {
        try JSONDecoder().decode(Answer.self, from: Data(try #require(line).utf8))
    }

    @Test func theMacSaysHelloWithWhatItServes() {
        let hello = EloConversation(mac: FakeEloMac()).opening()
        #expect(
            hello
                == #"{"actions":["mac.status","mac.sessions","mac.seats","mac.history","mac.stuck","mac.settings","elo.ping"],"bridge":"0.1.0","elo":1,"side":"mac","type":"hello"}"#
        )
    }

    @Test func thePingIsAnsweredAtOnceWithNothing() async throws {
        let talk = EloConversation(mac: FakeEloMac())
        _ = await talk.receive(Self.hello)
        let reply = await talk.receive(EloProtocolTests.request("elo.ping", "{}"))
        #expect(reply == .init([#"{"elo":1,"id":"r-1","ok":true,"result":{},"type":"response"}"#]))
    }

    @Test func nothingIsAnsweredBeforeTheWindowsHello() async throws {
        let talk = EloConversation(mac: FakeEloMac())
        let reply = await talk.receive(EloProtocolTests.request("mac.status", "{}"))
        let answer = try Self.answer(reply.lines.first)
        #expect(answer.ok == false)
        #expect(answer.error?.code == "bad_message")
        #expect(await talk.receive(Self.hello) == .init([]))
        #expect(await talk.windowsBridge == "0.1.0")
    }

    @Test func readsAnswerWithTheMacData() async throws {
        let talk = EloConversation(mac: FakeEloMac())
        _ = await talk.receive(Self.hello)
        let status = try #require(await talk.receive(EloProtocolTests.request("mac.status", "{}")).lines.first)
        #expect(
            status
                == #"{"elo":1,"id":"r-1","ok":true,"result":{"availableBytes":10000,"bridge":"0.1.0","externalDisplay":false,"lidOpen":true,"memoryTotalBytes":16000,"memoryUsedBytes":6000,"onPower":true,"parkWaitSeconds":180},"type":"response"}"#
        )
        let sessions = try #require(await talk.receive(EloProtocolTests.request("mac.sessions", "{}")).lines.first)
        #expect(sessions.contains(#""kind":"background""#))
        #expect(sessions.contains(#""kind":"terminal""#))
        #expect(sessions.contains(#""startedAt":"2026-12-14T"#))
    }

    @Test func seatsNeverCarryTheLinkOrTheFolder() async throws {
        let talk = EloConversation(mac: FakeEloMac())
        _ = await talk.receive(Self.hello)
        let seats = try #require(await talk.receive(EloProtocolTests.request("mac.seats", "{}")).lines.first)
        #expect(seats.contains(#""handle":"warm-koala""#))
        #expect(seats.contains(#""needsPerson":true"#))
        #expect(!seats.contains("kiwi://"))
        #expect(!seats.contains("/Users/dev"))
        var noChannels = FakeEloMac()
        noChannels.channelSeats = nil
        let other = EloConversation(mac: noChannels)
        _ = await other.receive(Self.hello)
        let none = try #require(await other.receive(EloProtocolTests.request("mac.seats", "{}")).lines.first)
        #expect(none.contains(#""channels":false"#))
    }

    static func noKeys() -> EloKeyStore {
        EloKeyStore(url: FileManager.default.temporaryDirectory.appending(path: "elo-no-keys-\(UUID().uuidString).json"))
    }

    @Test func settingsCarryOnlyFolderNamesNeverAPath() async throws {
        let talk = EloConversation(mac: FakeEloMac(), keys: Self.noKeys())
        _ = await talk.receive(Self.hello)
        let settings = try #require(await talk.receive(EloProtocolTests.request("mac.settings", "{}")).lines.first)
        #expect(
            settings
                == #"{"elo":1,"id":"r-1","ok":true,"result":{"liveCrossing":true,"projectFolders":[{"folder":"side-project","project":"side-project"},{"folder":"web-server","project":"work/web-server"}],"stayHere":["private-notes","taxes"],"windowsHello":{"registered":false}},"type":"response"}"#
        )
        #expect(!settings.contains("/Users"))
        #expect(!settings.contains("Documents"))
    }

    @Test func anUnreadableStayHereListIsLeftOutNotEmpty() async throws {
        var mac = FakeEloMac()
        mac.macSettings = MacSettings(liveCrossing: false, stayHere: nil, projectFolders: [:], defaultFolder: "/Users/dev/Bridge")
        let talk = EloConversation(mac: mac, keys: Self.noKeys())
        _ = await talk.receive(Self.hello)
        let settings = try #require(await talk.receive(EloProtocolTests.request("mac.settings", "{}")).lines.first)
        #expect(settings.contains(#""result":{"defaultFolder":"Bridge","liveCrossing":false,"projectFolders":[],"windowsHello":{"registered":false}}"#))
    }

    @Test func aChangeWithoutApprovalIsRefused() async throws {
        let talk = EloConversation(mac: FakeEloMac())
        _ = await talk.receive(Self.hello)
        let answer = try Self.answer(await talk.receive(EloProtocolTests.request("mac.park", "{}")).lines.first)
        #expect(answer.error?.code == "not_allowed")
    }

    @Test func actionsNotYetServedSaySo() async throws {
        let talk = EloConversation(mac: FakeEloMac())
        _ = await talk.receive(Self.hello)
        let answer = try Self.answer(await talk.receive(EloProtocolTests.request("mac.presets", "{}")).lines.first)
        #expect(answer.id == "r-1")
        #expect(answer.error?.code == "unknown_action")
    }

    @Test func threeBadLinesInARowCloseTheLink() async {
        let talk = EloConversation(mac: FakeEloMac())
        _ = await talk.receive(Self.hello)
        #expect(await talk.receive("x").close == false)
        #expect(await talk.receive("y").close == false)
        _ = await talk.receive(EloProtocolTests.request("mac.status", "{}"))
        #expect(await talk.receive("x").close == false)
        #expect(await talk.receive("y").close == false)
        let third = await talk.receive("z")
        #expect(third.close)
        #expect(third.lines.last == #"{"elo":1,"reason":"bad_messages","type":"bye"}"#)
    }

    @Test func anotherVersionClosesAtOnce() async {
        let talk = EloConversation(mac: FakeEloMac())
        let reply = await talk.receive(#"{"elo":2,"type":"hello","side":"windows","bridge":"9"}"#)
        #expect(reply == .init([#"{"elo":1,"reason":"version","type":"bye"}"#], close: true))
    }

    @Test func aSecondHelloIsABadLine() async throws {
        let talk = EloConversation(mac: FakeEloMac())
        _ = await talk.receive(Self.hello)
        let answer = try Self.answer(await talk.receive(Self.hello).lines.first)
        #expect(answer.error?.code == "bad_message")
    }
}

@Suite struct ParkWaitTests {
    @Test func theTurnNoteSaysTheMacsOwnWait() {
        #expect(MacParker.turnNote(waitSeconds: 180).hasPrefix("Quem está no meio de um turno tem até 3 min pra terminar;"))
        #expect(MacParker.turnNote(waitSeconds: 300).contains("até 5 min pra"))
        #expect(MacParker.turnNote(waitSeconds: 90).contains("até 1 min e 30 s pra"))
        #expect(MacParker.turnNote(waitSeconds: 45).contains("até 45 s pra"))
        #expect(MacParker().waitLimit == MacParker.defaultWaitLimit)
    }

    @Test func macStatusSaysHowLongTheParkWaits() async throws {
        var mac = FakeEloMac()
        mac.parkWait = .seconds(300)
        let talk = EloConversation(mac: mac)
        _ = await talk.receive(EloConversationTests.hello)
        let line = try #require(await talk.receive(EloProtocolTests.request("mac.status", "{}")).lines.first)
        #expect(line.contains(#""parkWaitSeconds":300"#))
    }
}
