import CryptoKit
import Foundation
import Synchronization
import Testing

@testable import BridgeCore

enum EloSessionFixture {
    static let room = "r0000000000000000000000000000001"
    static let code = "mc2-sideproject0000000000000000000000000000"
    static let folder = "/Users/dev/code/side-project"
    static let running = "5af853de-38d0-483b-94c0-0f58eb87dc79"
    static let terminal = "0b1c2d3e-38d0-483b-94c0-0f58eb87dc79"

    static func invite(what: String = "kiwi-invite", room: String = room) -> String {
        let json = #"{"what":"\#(what)","room":"\#(room)","nonce":"n","exp":1,"nick":"b1"}"#
        return Data(json.utf8).base64EncodedString().replacing("+", with: "-").replacing("/", with: "_").replacing("=", with: "")
    }

    static var openPreset: Preset {
        var builder = Preset.builtIns[1]
        builder.openFromOutside = true
        return builder
    }

    static func facts(sessions: BackgroundSessionList? = nil, presets: [Preset]? = nil) -> EloSessionFacts {
        EloSessionFacts(
            presets: presets ?? [Preset.builtIns[0], openPreset],
            projects: ["side-project": folder + "/", "work/web-server": "/Users/dev/work/web-server"],
            channels: [code: KnownChannel(roomId: room, title: "side-project")],
            sessions: sessions
                ?? BackgroundSessionList(
                    device: .mac,
                    sessions: [
                        BackgroundSession(
                            shortID: "5af853de", sessionID: running, name: "b-side-project", cwd: folder, kind: .background, pid: 42,
                            startedAt: Date(timeIntervalSince1970: 0)),
                        BackgroundSession(
                            sessionID: terminal, name: "aba", cwd: folder, kind: .interactive, pid: 43, startedAt: Date(timeIntervalSince1970: 0)),
                    ]))
    }

    static func start(
        preset: String = "builder", project: String = "side-project", name: String? = nil, code: String = code, invite: String? = nil
    )
        -> Elo.Start
    {
        Elo.Start(preset: preset, project: project, name: name, join: Elo.Join(code: code, nick: "b3", invite: invite ?? self.invite()))
    }
}

struct EloSessionsTests {
    typealias F = EloSessionFixture

    @Test func everyPresetStartsClosedToTheWindowsEvenFromAnOldFile() throws {
        #expect(Preset.builtIns.allSatisfy { !$0.openFromOutside })
        #expect(!Preset.blank().openFromOutside)
        let old = Data(
            #"{"version":1,"presets":[{"id":"x","name":"X","shortcut":"","program":"claude","model":"claude-opus-5-5","effort":"high","contextWindow":200000,"tools":"lean","extraInstructions":"","skipPermissions":false,"builtIn":false}]}"#
                .utf8)
        let dir = FileManager.default.temporaryDirectory.appending(path: "elo-presets-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: dir) }
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let store = PresetStore(url: dir.appending(path: "presets.json"))
        try old.write(to: store.url)
        let loaded = try store.load()
        #expect(loaded.allSatisfy { !$0.openFromOutside })
        var opened = try #require(loaded.first { $0.id == "x" })
        opened.openFromOutside = true
        try store.save(opened)
        #expect(try store.load().first { $0.id == "x" }?.openFromOutside == true)
        #expect(try !store.duplicate(id: "x").openFromOutside)
        #expect(try !store.reset(id: "builder").contains { $0.openFromOutside && $0.builtIn })
    }

    @Test func thePresetsReadSaysWhichOnesTheWindowsMayOpen() throws {
        let line = String(decoding: try JSONEncoder().encode(EloOut.Presets(presets: [EloOut.Preset(F.openPreset)])), as: UTF8.self)
        #expect(line.contains(#""openFromOutside":true"#))
        #expect(line.contains(#""id":"builder""#))
        #expect(!line.contains("extraInstructions"))
    }

    @Test func theInviteRoomComesFromInsideTheInvite() {
        #expect(EloSessionRules.inviteRoom(F.invite()) == F.room)
        #expect(EloSessionRules.inviteRoom(F.invite(what: "other")) == nil)
        #expect(EloSessionRules.inviteRoom(F.invite(room: "-bad")) == nil)
        #expect(EloSessionRules.inviteRoom("not-base64-json") == nil)
    }

    @Test func aGoodStartBuildsTheJoinLineAndASummary() throws {
        let planned = try EloSessionRules.start(F.start(), facts: F.facts()).get()
        #expect(planned.new.invite == "kiwi join \(F.code) --nick b3 --invite \(F.invite())")
        #expect(planned.new.folder == F.folder + "/")
        #expect(planned.new.device == .mac)
        #expect(planned.new.preset.id == "builder")
        #expect(planned.new.name == "b-side-project-2")
        #expect(planned.checked.signed == [Elo.Line("mac.name", "b-side-project-2")])
        #expect(try EloSessionRules.start(F.start(name: "outra"), facts: F.facts()).get().checked.signed.isEmpty)
        #expect(
            planned.checked.summary == [
                "Abrir uma sessão no Mac", "Preset: Builder (age sem pedir confirmação)", "Pasta do projeto: side-project", "Nome: b-side-project-2",
                "Canal: side-project, como @b3",
            ])
    }

    @Test func aStartWithoutAChannelSaysSoAndOpensWithoutAMessage() throws {
        var start = F.start()
        start.join = nil
        let planned = try EloSessionRules.start(start, facts: F.facts()).get()
        #expect(planned.new.invite.isEmpty)
        #expect(planned.checked.summary.last == "Canal: nenhum, a sessão abre sem mensagem")
        start.preset = "nenhum"
        #expect(throws: Elo.Failure.self) { try EloSessionRules.start(start, facts: F.facts()).get() }
    }

    @Test func eachDoorRefusesWithItsOwnReason() {
        func code(_ start: Elo.Start, _ facts: EloSessionFacts = F.facts()) -> Elo.Failure? {
            guard case .failure(let failure) = EloSessionRules.start(start, facts: facts) else { return nil }
            return failure
        }
        #expect(code(F.start(preset: "nope")) == EloSessionRules.unknownPreset)
        #expect(code(F.start(preset: "lead")) == EloSessionRules.presetClosed)
        #expect(code(F.start(project: "other")) == EloSessionRules.projectOutside)
        #expect(code(F.start(project: "work")) == EloSessionRules.projectOutside)
        var relative = F.facts()
        relative.projects["side-project"] = "code/side-project"
        #expect(code(F.start(), relative) == EloSessionRules.projectOutside)
        #expect(code(F.start(code: "mc2-unknown")) == EloSessionRules.unknownChannel)
        #expect(code(F.start(invite: "e30")) == EloSessionRules.badInvite)
        #expect(code(F.start(invite: F.invite(room: "r0000000000000000000000000000002"))) == EloSessionRules.otherRoom)
        #expect(code(F.start(name: "B-SIDE-PROJECT"))?.code == .notAllowed)
        #expect(code(F.start(), F.facts(sessions: BackgroundSessionList(device: .mac, problem: "sem claude")))?.code == .failed)
        #expect(code(F.start(name: "outra"), F.facts(presets: Preset.builtIns)) == EloSessionRules.presetClosed)
        #expect(code(F.start(project: "work/web-server")) == nil)
    }

    @Test func theRunOpensWithTheApprovedNameOrRefuses() throws {
        let approved = Elo.Checked(summary: [], signed: [Elo.Line("mac.name", "b-side-project-2")])
        let named = EloSessionRules.approvedStart(F.start(), approved: approved)
        #expect(named.name == "b-side-project-2")
        #expect(try EloSessionRules.start(named, facts: F.facts()).get().new.name == "b-side-project-2")
        var taken = F.facts()
        taken.sessions.sessions.append(
            BackgroundSession(
                sessionID: "99999999-2222-3333-4444-555555555555", name: "b-side-project-2", cwd: F.folder, kind: .background, pid: 44,
                startedAt: Date(timeIntervalSince1970: 0)))
        guard case .failure(let failure) = EloSessionRules.start(named, facts: taken) else {
            Issue.record("abriu com outro nome")
            return
        }
        #expect(failure == EloSessionRules.nameTaken("b-side-project-2"))
        #expect(EloSessionRules.approvedStart(F.start(name: "outra"), approved: approved).name == "outra")
        #expect(EloSessionRules.approvedStart(F.start(), approved: Elo.Checked(summary: [])).name == nil)
    }

    @Test func stoppingOnlyTakesABackgroundSessionThatIsThere() throws {
        let (session, checked) = try EloSessionRules.stop(session: F.running, facts: F.facts()).get()
        #expect(session.name == "b-side-project")
        #expect(checked.summary == ["Parar a sessão b-side-project no Mac", "Pasta: side-project"])
        func failure(_ id: String) -> Elo.Failure? {
            guard case .failure(let failure) = EloSessionRules.stop(session: id, facts: F.facts()) else { return nil }
            return failure
        }
        #expect(failure(F.terminal) == EloSessionRules.notBackground)
        #expect(failure("11111111-2222-3333-4444-555555555555") == EloSessionRules.noSession)
    }

    @Test func theClaudeCodeWarningsBecomeNeedsPerson() {
        #expect(EloSessionRules.failure(SessionError.failed("Workspace not trusted"), project: "x") == EloSessionRules.needsPerson)
        #expect(
            EloSessionRules.failure(SessionError.failed("bypassPermissions disclaimer not accepted"), project: "x") == EloSessionRules.needsPerson)
        #expect(EloSessionRules.failure(SessionError.claudeMissing, project: "x").code == .failed)
        #expect(EloSessionRules.failure(SessionLaunch.Refusal.nameTaken("x")).code == .notAllowed)
    }

    @Test func aSessionThatDoesNotOpenNeverSendsAMacPathBack() {
        let path = "/Users/dev/code/side-project"
        let gone = EloSessionRules.failure(SessionError.folderMissing(path), project: "work/side-project")
        #expect(gone == Elo.Failure(.failed, "A pasta do projeto work/side-project não existe no Mac."))
        for error in [
            SessionError.failed("Error: ENOENT \(path)/.claude/settings.json"), .invalid("A pasta \(path) não serve."),
            .timedOut("Abrir \(path)"), .stillRunning(path), .notFound(path), .unreachable,
        ] {
            let failure = EloSessionRules.failure(error, project: "work/side-project")
            #expect(failure == EloSessionRules.notOpened)
            #expect(!failure.message.contains("/Users"))
        }
    }

    @Test func theMacKnowsAChannelOnlyByACodeInItsKiwiConfig() {
        let config = Data(
            #"""
            {"channels":{
              "side":{"code":"mc2-side","roomId":"r1","title":"Side"},
              "untitled":{"code":"mc2-plain","roomId":"r2"},
              "nocode":{"roomId":"r3"},
              "weird":{"code":"-x","roomId":"r4"},
              "broken":7
            }}
            """#.utf8)
        let known = LiveEloSessions.channels(in: config)
        #expect(known == ["mc2-side": KnownChannel(roomId: "r1", title: "Side"), "mc2-plain": KnownChannel(roomId: "r2", title: "untitled")])
        #expect(LiveEloSessions.channels(in: nil).isEmpty)
    }

    @Test func theSwitchTextsAreShort() {
        #expect(EloSessionTexts.presetSwitch == "Pode abrir pelo Windows")
        #expect(EloSessionTexts.presetOn.count < 160)
        #expect(EloSessionTexts.presetOff.count < 160)
    }
}

final class FakeEloSessions: EloSessions {
    let facts: Mutex<EloSessionFacts>
    let ran = Mutex<[Elo.Action]>([])
    let approved = Mutex<[Elo.Checked]>([])

    init(facts: EloSessionFacts = EloSessionFixture.facts()) { self.facts = Mutex(facts) }

    func presets() async -> [Preset] { facts.withLock { $0.presets } }

    func check(_ command: Elo.Command) async -> Result<Elo.Checked, Elo.Failure> {
        let facts = facts.withLock { $0 }
        return switch command {
        case .sessionStart(let start): EloSessionRules.start(start, facts: facts).map(\.checked)
        case .sessionStop(let id): EloSessionRules.stop(session: id, facts: facts).map(\.1)
        default: .failure(.notServed)
        }
    }

    func run(_ command: Elo.Command, approved: Elo.Checked) async -> Result<EloOut.SessionDone, Elo.Failure> {
        ran.withLock { $0.append(command.action) }
        self.approved.withLock { $0.append(approved) }
        return .success(EloOut.SessionDone(shortID: "abcd1234", name: "b-side-project-2", note: "A sessão abriu."))
    }
}

@Suite struct EloSessionsConversationTests {
    typealias F = EloSessionFixture

    struct Challenged: Decodable {
        struct Result: Decodable {
            var nonce: String
            var summary: [String]
            var signed: [String]
        }
        var result: Result?
        var error: EloConversationTests.Answer.Failure?
    }

    let folder = FileManager.default.temporaryDirectory.appending(path: "elo-sessions-\(UUID().uuidString)")

    func talk(_ sessions: FakeEloSessions?, key: TestHelloKey?) async throws -> EloConversation {
        let store = EloKeyStore(url: folder.appending(path: "elo-keys.json"))
        if let key { try store.add(EloKey(name: "windows-hello", publicKey: key.spki.base64EncodedString(), addedAt: Date())) }
        let talk = EloConversation(mac: FakeEloMac(), sessions: sessions, keys: store)
        _ = await talk.receive(EloConversationTests.hello)
        return talk
    }

    static func startArgs(preset: String = "builder") -> String {
        #"{"preset":"\#(preset)","project":"side-project","join":{"code":"\#(F.code)","nick":"b3","invite":"\#(F.invite())"}}"#
    }

    static func command(_ action: String, _ args: String) throws -> Elo.Command {
        guard case .request(let request) = Elo.parse(#"{"elo":1,"type":"request","id":"x","action":"\#(action)","args":\#(args)}"#) else {
            throw CocoaError(.coderInvalidValue)
        }
        return request.command
    }

    func challenge(_ talk: EloConversation, _ action: String, _ args: String) async throws -> Challenged {
        let line = #"{"elo":1,"type":"request","id":"c-1","action":"elo.challenge","args":{"action":"\#(action)","args":\#(args)}}"#
        return try JSONDecoder().decode(Challenged.self, from: Data(try #require(await talk.receive(line).lines.first).utf8))
    }

    func approved(_ action: String, _ args: String, nonce: String, signature: String) -> String {
        #"{"elo":1,"type":"request","id":"r-2","action":"\#(action)","args":\#(args),"approval":{"key":"windows-hello","nonce":"\#(nonce)","signature":"\#(signature)"}}"#
    }

    @Test func theMacOnlySaysItOpensSessionsWhenTheAreaIsThere() {
        #expect(EloConversation(mac: FakeEloMac(), sessions: FakeEloSessions()).opening().contains(#""mac.presets","session.start","session.stop""#))
        #expect(!EloConversation(mac: FakeEloMac()).opening().contains("session.start"))
    }

    @Test func thePresetsAreAReadWithoutHello() async throws {
        let talk = try await talk(FakeEloSessions(), key: nil)
        let line = try #require(await talk.receive(#"{"elo":1,"type":"request","id":"p-1","action":"mac.presets","args":{}}"#).lines.first)
        #expect(line.contains(#""ok":true"#))
        #expect(line.contains(#""id":"builder""#) && line.contains(#""openFromOutside":true"#))
        let without = try await self.talk(nil, key: nil)
        let refused = await without.receive(#"{"elo":1,"type":"request","id":"p-1","action":"mac.presets","args":{}}"#).lines.first
        #expect(try EloConversationTests.answer(refused).error?.code == "unknown_action")
    }

    static func windowsText(_ result: Challenged.Result) -> String {
        let invite = SHA256.hash(data: Data(F.invite().utf8)).map { String(format: "%02x", $0) }.joined()
        let args = ["join.code:\(F.code)", "join.invite.sha256:\(invite)", "join.nick:b3", "preset:builder", "project:side-project"]
        let lines = ["kiwibridge-elo-action-v1", "action:session.start"] + args + result.signed + ["nonce:\(result.nonce)"]
        return lines.map { $0 + "\n" }.joined()
    }

    @Test func aSignedStartOpensTheSessionOnce() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let key = try TestHelloKey()
        let sessions = FakeEloSessions()
        let talk = try await talk(sessions, key: key)
        let args = Self.startArgs()
        let result = try #require(try await challenge(talk, "session.start", args).result)
        #expect(result.summary.first == "Abrir uma sessão no Mac")
        #expect(result.summary.last == "Canal: side-project, como @b3")
        #expect(result.summary.contains("Nome: b-side-project-2"))
        #expect(result.signed == ["mac.name:b-side-project-2"])
        let line = approved("session.start", args, nonce: result.nonce, signature: try key.sign(Self.windowsText(result)))
        let answer = try #require(await talk.receive(line).lines.first)
        #expect(answer.contains(#""ok":true"#) && answer.contains(#""shortID":"abcd1234""#))
        #expect(sessions.ran.withLock { $0 } == [.sessionStart])
        #expect(sessions.approved.withLock { $0.map(\.signed) } == [[Elo.Line("mac.name", "b-side-project-2")]])
        let again = await talk.receive(line).lines.first
        #expect(try EloConversationTests.answer(again).error?.code == "not_allowed")
        #expect(sessions.ran.withLock { $0 } == [.sessionStart])
    }

    @Test func aNameTheMacChoseThatChangesBeforeTheRequestIsRefused() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let key = try TestHelloKey()
        let sessions = FakeEloSessions()
        let talk = try await talk(sessions, key: key)
        let args = Self.startArgs()
        let result = try #require(try await challenge(talk, "session.start", args).result)
        #expect(result.signed == ["mac.name:b-side-project-2"])
        sessions.facts.withLock { facts in
            facts.sessions.sessions.append(
                BackgroundSession(
                    sessionID: "99999999-2222-3333-4444-555555555555", name: "b-side-project-2", cwd: F.folder, kind: .background, pid: 44,
                    startedAt: Date(timeIntervalSince1970: 0)))
        }
        let line = approved("session.start", args, nonce: result.nonce, signature: try key.sign(Self.windowsText(result)))
        #expect(try EloConversationTests.answer(await talk.receive(line).lines.first).error?.code == "not_allowed")
        #expect(sessions.ran.withLock { $0 }.isEmpty)
    }

    @Test func aNameTheWindowsChoseAddsNoMacLine() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let talk = try await talk(FakeEloSessions(), key: try TestHelloKey())
        let named = #"{"preset":"builder","project":"side-project","name":"outra","join":{"code":"\#(F.code)","nick":"b3","invite":"\#(F.invite())"}}"#
        let result = try #require(try await challenge(talk, "session.start", named).result)
        #expect(result.signed.isEmpty)
        #expect(result.summary.contains("Nome: outra"))
    }

    @Test func aClosedPresetGetsNoNonceAndNothingRuns() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let sessions = FakeEloSessions()
        let talk = try await talk(sessions, key: try TestHelloKey())
        let challenged = try await challenge(talk, "session.start", Self.startArgs(preset: "lead"))
        #expect(challenged.result == nil)
        #expect(challenged.error?.code == "not_allowed")
        let unsigned = await talk.receive(#"{"elo":1,"type":"request","id":"r-1","action":"session.start","args":\#(Self.startArgs())}"#).lines.first
        #expect(try EloConversationTests.answer(unsigned).error?.code == "not_allowed")
        #expect(sessions.ran.withLock { $0 }.isEmpty)
    }

    @Test func aSignedStopGoesThroughTheSameGate() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let key = try TestHelloKey()
        let sessions = FakeEloSessions()
        let talk = try await talk(sessions, key: key)
        let args = #"{"session":"\#(F.running)"}"#
        let result = try #require(try await challenge(talk, "session.stop", args).result)
        #expect(result.summary == ["Parar a sessão b-side-project no Mac", "Pasta: side-project"])
        let text = "kiwibridge-elo-action-v1\naction:session.stop\nsession:\(F.running)\nnonce:\(result.nonce)\n"
        let answer = await talk.receive(approved("session.stop", args, nonce: result.nonce, signature: try key.sign(text))).lines.first
        #expect(try EloConversationTests.answer(answer).ok)
        #expect(sessions.ran.withLock { $0 } == [.sessionStop])
        let terminal = try await challenge(talk, "session.stop", #"{"session":"\#(F.terminal)"}"#)
        #expect(terminal.error?.code == "not_allowed")
    }
}
