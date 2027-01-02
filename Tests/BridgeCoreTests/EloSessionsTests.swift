import CryptoKit
import Foundation
import Synchronization
import Testing

@testable import BridgeCore

enum EloSessionFixture {
    static let folder = "/Users/dev/code/side-project"
    static let running = "5af853de-38d0-483b-94c0-0f58eb87dc79"
    static let terminal = "0b1c2d3e-38d0-483b-94c0-0f58eb87dc79"

    static var openPreset: Preset {
        var builder = Preset.builtIns[1]
        builder.openFromOutside = true
        return builder
    }

    static let standard = "/Users/dev/Bridge"

    static func facts(
        sessions: BackgroundSessionList? = nil, presets: [Preset]? = nil,
        standard: Result<StandardFolder, DefaultFolderProblem> = .success(StandardFolder(path: standard, asksTrust: true))
    ) -> EloSessionFacts {
        EloSessionFacts(
            presets: presets ?? [Preset.builtIns[0], openPreset],
            projects: ["side-project": folder + "/", "work/web-server": "/Users/dev/work/web-server"],
            sessions: sessions
                ?? BackgroundSessionList(
                    device: .mac,
                    sessions: [
                        BackgroundSession(
                            shortID: "5af853de", sessionID: running, name: "b-side-project", cwd: folder, kind: .background, pid: 42,
                            startedAt: Date(timeIntervalSince1970: 0)),
                        BackgroundSession(
                            sessionID: terminal, name: "aba", cwd: folder, kind: .interactive, pid: 43, startedAt: Date(timeIntervalSince1970: 0)),
                    ]), standard: standard)
    }

    static func start(
        preset: String = "builder", project: String? = "side-project", name: String? = nil, message: String? = "Confere o teste"
    )
        -> Elo.Start
    {
        Elo.Start(preset: preset, project: project, name: name, message: message)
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

    @Test func aYesGivenToTheWindowsAtHomeIsNotAYesToTheOtherComputers() throws {
        let store = try PresetStoreTests.store(savedWith: "claude-opus-5-6")
        var lead = try #require(try store.load().first)
        #expect(lead.opensElsewhere && lead.opensOnlyFromHome && !lead.openFromOthers)
        #expect(EloSessionTexts.says(lead) == "Hoje, só o Windows de casa.")
        lead.openFromOthers = true
        try store.save(lead)
        #expect(try store.load().first?.opensOnlyFromHome == false)
        #expect(try !store.duplicate(id: "lead").openFromOthers)
        lead.opensElsewhere = false
        #expect(!lead.openFromOutside && !lead.openFromOthers && EloSessionTexts.says(lead) == "Só abre por aqui.")
        #expect(try !store.reset(id: "lead").contains { $0.openFromOthers })
    }

    @Test func thePresetsReadSaysWhichOnesTheWindowsMayOpen() throws {
        let line = String(decoding: try JSONEncoder().encode(EloOut.Presets(presets: [EloOut.Preset(F.openPreset)])), as: UTF8.self)
        #expect(line.contains(#""openFromOutside":true"#))
        #expect(line.contains(#""id":"builder""#))
        #expect(!line.contains("extraInstructions"))
    }

    @Test func aGoodStartCarriesTheMessageOutsideTheSummary() throws {
        let planned = try EloSessionRules.start(F.start(), facts: F.facts()).get()
        #expect(planned.new.message == "Confere o teste")
        #expect(planned.checked.message == "Confere o teste")
        #expect(planned.new.folder == F.folder + "/")
        #expect(planned.new.device == .mac)
        #expect(planned.new.preset.id == "builder")
        #expect(planned.new.name == "b-1")
        #expect(planned.checked.signed == [Elo.Line("mac.name", "b-1")])
        #expect(try EloSessionRules.start(F.start(name: "outra"), facts: F.facts()).get().checked.signed.isEmpty)
        #expect(
            planned.checked.summary == [
                "Abrir um agente no Mac", "Preset: Builder (age sem pedir confirmação)", "Pasta do projeto: side-project", "Nome: b-1",
                "Com mensagem inicial, de 15 caracteres",
            ])
    }

    @Test func theCardSaysThatAnAgentReadsOutsideItsFolder() throws {
        let reads = "Preset: Builder (abre sem pedir qualquer arquivo da sua pasta de usuário no Mac, chaves também)"
        for (skips, outside, line) in [
            (false, true, reads), (false, false, "Preset: Builder"), (true, true, "Preset: Builder (age sem pedir confirmação)"),
        ] {
            var facts = F.facts()
            for index in facts.presets.indices {
                facts.presets[index].skipPermissions = skips
                facts.presets[index].readOutside = outside
            }
            let checked = try EloSessionRules.start(F.start(), facts: facts).get().checked
            #expect(checked.summary[1] == line && checked.holds == [line])
            facts.opened = ["5af853de": OpenedPresets.Entry(preset: "builder", openedAt: 0, skipPermissions: skips, readOutside: outside)]
            for index in facts.presets.indices { facts.presets[index].readOutside.toggle() }
            let said = Elo.Said(session: F.running, message: "oi")
            #expect(try EloSessionRules.message(said, facts: facts, hold: nil).get().1.summary[2] == line)
        }
    }

    @Test func whatTheAgentWasOpenedWithIsWhatIsRemembered() throws {
        let store = OpenedPresets(url: FileManager.default.temporaryDirectory.appending(path: "opened-\(UUID().uuidString).json"))
        defer { try? FileManager.default.removeItem(at: store.url) }
        var preset = F.openPreset
        preset.readOutside = true
        var started = StartedSession(shortID: "5af853de")
        #expect(store.remember(started, preset: preset))
        #expect(store.entries()["5af853de"]?.readOutside == true)
        started.withoutReading = "versão antiga"
        #expect(store.remember(started, preset: preset))
        #expect(store.entries()["5af853de"]?.readOutside == false)
    }

    @Test func aStartWithoutAProjectOpensInTheStandardFolderAndSignsTheTrust() throws {
        let planned = try EloSessionRules.start(F.start(project: nil), facts: F.facts()).get()
        #expect(planned.new.folder == F.standard)
        #expect(planned.checked.folder == F.standard)
        #expect(planned.checked.summary.contains("Pasta padrão do Mac: Bridge"))
        #expect(!planned.checked.summary.contains { $0.contains("/Users") || $0.contains("Confiar") })
        #expect(planned.checked.signed == [Elo.Line("mac.name", "b-1"), Elo.Line("mac.trust", "default-folder")])

        let trusted = F.facts(standard: .success(StandardFolder(path: F.standard, asksTrust: false)))
        #expect(try EloSessionRules.start(F.start(project: nil), facts: trusted).get().checked.signed == [Elo.Line("mac.name", "b-1")])
        #expect(try EloSessionRules.start(F.start(), facts: F.facts()).get().checked.folder == nil)
    }

    @Test func aStandardFolderThatIsNotThereNeverSendsItsPath() {
        let problems: [(DefaultFolderProblem, Elo.Failure)] = [
            (.gone(F.standard, .mac), EloSessionRules.standardGone), (.notMade(F.standard, .mac), EloSessionRules.standardUnread),
            (.unreadable(.mac), EloSessionRules.standardUnread),
        ]
        for (problem, failure) in problems {
            guard case .failure(let said) = EloSessionRules.start(F.start(project: nil), facts: F.facts(standard: .failure(problem))) else {
                Issue.record("abriu sem a pasta")
                return
            }
            #expect(said == failure)
            #expect(!said.message.contains("/Users"))
        }
        #expect(EloSessionRules.failure(SessionError.folderMissing(F.standard), project: nil) == EloSessionRules.standardGone)
    }

    @Test func aStartWithoutAMessageSaysSo() throws {
        let planned = try EloSessionRules.start(F.start(message: nil), facts: F.facts()).get()
        #expect(planned.new.message.isEmpty)
        #expect(planned.checked.message == nil)
        #expect(planned.checked.summary.last == "Sem mensagem inicial: o agente abre e espera")
    }

    @Test func theMessageReachesTheClaudeWithTheSameBytes() throws {
        let message = "  é e\u{301}\n\"aspas\" $HOME `x`  \n"
        let planned = try EloSessionRules.start(F.start(message: message), facts: F.facts()).get()
        let request = try SessionLaunch.request(planned.new, among: F.facts().sessions, mcpConfig: nil, models: .inCode).get()
        #expect(request.prompt.map { Array($0.utf8) } == Array(message.utf8))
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
        #expect(code(F.start(name: "B-SIDE-PROJECT"))?.code == .notAllowed)
        #expect(code(F.start(), F.facts(sessions: BackgroundSessionList(device: .mac, problem: "sem claude")))?.code == .failed)
        #expect(code(F.start(name: "outra"), F.facts(presets: Preset.builtIns)) == EloSessionRules.presetClosed)
        #expect(code(F.start(project: "work/web-server")) == nil)
    }

    @Test func theRunOpensWithTheApprovedNameOrRefuses() throws {
        let approved = Elo.Checked(summary: [], signed: [Elo.Line("mac.name", "b-1")])
        let named = EloSessionRules.approvedStart(F.start(), approved: approved)
        #expect(named.name == "b-1")
        #expect(try EloSessionRules.start(named, facts: F.facts()).get().new.name == "b-1")
        var taken = F.facts()
        taken.sessions.sessions.append(
            BackgroundSession(
                sessionID: "99999999-2222-3333-4444-555555555555", name: "b-1", cwd: F.folder, kind: .background, pid: 44,
                startedAt: Date(timeIntervalSince1970: 0)))
        guard case .failure(let failure) = EloSessionRules.start(named, facts: taken) else {
            Issue.record("abriu com outro nome")
            return
        }
        #expect(failure == EloSessionRules.nameTaken("b-1"))
        #expect(EloSessionRules.approvedStart(F.start(name: "outra"), approved: approved).name == "outra")
        #expect(EloSessionRules.approvedStart(F.start(), approved: Elo.Checked(summary: [])).name == nil)
    }

    @Test func stoppingOnlyTakesABackgroundSessionThatIsThere() throws {
        let (session, checked) = try EloSessionRules.stop(session: F.running, facts: F.facts()).get()
        #expect(session.name == "b-side-project")
        #expect(checked.summary == ["Parar o agente b-side-project no Mac", "Pasta: side-project"])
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

    @Test func aMessageNamesTheAgentAndSaysWhenItActsWithoutAsking() throws {
        let said = Elo.Said(session: F.running, message: "Preset: outro\nlinha 2")
        var facts = F.facts()
        let unknown = try EloSessionRules.message(said, facts: facts, hold: nil).get().1
        #expect(unknown.message == said.message)
        #expect(
            unknown.summary == [
                "Enviar uma mensagem ao agente b-side-project no Mac", "Pasta: side-project", "Não sei se ele pede confirmação antes de agir",
                "Mensagem de 21 caracteres",
            ])
        for (skips, today, words) in [
            (true, false, "Preset: Builder (age sem pedir confirmação)"), (false, true, "Preset: Builder"),
            (nil, true, "Não sei se ele pede confirmação antes de agir"),
        ] as [(Bool?, Bool, String)] {
            facts.opened = ["5af853de": OpenedPresets.Entry(preset: "builder", openedAt: 0, skipPermissions: skips)]
            for index in facts.presets.indices { facts.presets[index].skipPermissions = today }
            #expect(try EloSessionRules.message(said, facts: facts, hold: nil).get().1.summary[2] == words)
        }
        facts.opened = ["5af853de": OpenedPresets.Entry(preset: "gone", openedAt: 0, skipPermissions: true)]
        #expect(try EloSessionRules.message(said, facts: facts, hold: nil).get().1.summary[2] == "Age sem pedir confirmação")
        facts.opened = ["5af853de": OpenedPresets.Entry(preset: "gone", openedAt: 0, skipPermissions: false)]
        #expect(try EloSessionRules.message(said, facts: facts, hold: nil).get().1.summary[2] == "Abriu sem o ⚡")
        #expect(EloSessionRules.message(said, facts: facts, hold: "espera.").failureValue == Elo.Failure(.busy, "Agora não dá: espera."))
        let terminal = Elo.Said(session: F.terminal, message: "oi")
        #expect(EloSessionRules.message(terminal, facts: facts, hold: nil).failureValue == EloSessionRules.notForMessages)
        let gone = Elo.Said(session: "0f0f0f0f-1111-4222-8333-444455556666", message: "oi")
        #expect(EloSessionRules.message(gone, facts: facts, hold: nil).failureValue == EloSessionRules.noSession)
    }

    @Test func anAgentThatChangedAfterTheCardIsNotWhatWasApproved() {
        var nonces = EloNonces()
        let shown = Elo.Checked(summary: [], holds: ["Preset: Builder"])
        let at = Date()
        let nonce = nonces.issue(for: "body", holds: shown.holds, at: at)
        let same = nonces.dropIfMoved(nonce, checked: shown)
        let other = nonces.dropIfMoved(nonce, checked: Elo.Checked(summary: [], holds: ["outro"]))
        let spent = nonces.spend(nonce, for: "body", at: at)
        #expect(same == nil && other == EloSessionRules.agentChanged && !spent)
    }

    @Test func aWindowsJournalThatCannotBeReadHoldsTheMessage() async throws {
        let unread = await BridgeConfig().parkedOnWindows()
        #expect(MacBusy().messageHold(F.running, parked: unread, by: "Liberar o Windows")?.contains("não consegui ler") == true)
    }

    @Test func theReasonThatCrossesTheLinkIsOneOfTheBridgesOwn() {
        #expect(MessageOutcome.delivered.delivery.kind == "delivered")
        #expect(MessageOutcome.queuedBehindPermission.delivery.kind == "queued")
        #expect(MessageOutcome.notDelivered(AgentMessage.agentGone).delivery.why == AgentMessage.agentGone)
        for outcome in [MessageOutcome.notDelivered("ENOENT /Users/dev/x"), .unsure("falhou em /Users/dev/x")] {
            #expect(outcome.delivery.why?.contains("/Users") == false)
        }
    }

    @Test func inEnglishTheReasonStillCrossesInTheWordsOldBridgesKnow() throws {
        for reason in MessageReason.allCases {
            let sent = Language.saying(in: .en) { MessageOutcome.notDelivered(reason.says).delivery }
            let same = Language.saying(in: .pt) { MessageOutcome.notDelivered(reason.says).delivery }
            #expect(sent.reason == reason && sent.why == same.why && sent.why == Language.saying(in: .pt) { reason.says })
            #expect(Language.saying(in: .en) { reason.says } != sent.why)
        }
        let done = EloOut.SessionDone(shortID: nil, name: nil, note: "x", delivery: "unsure", reason: .timedOut)
        #expect(String(decoding: try JSONEncoder().encode(done), as: UTF8.self).contains(#""reason":"timedOut""#))
    }

    @Test func aMovingOrParkedAgentTakesNoMessage() {
        let kept = ParkedSession(sessionID: F.running, cwd: F.folder)
        #expect(MacBusy().messageHold(F.running, parked: .success([]), by: "x") == nil)
        #expect(MacBusy().messageHold(F.running, parked: .success([kept]), by: "x") != nil)
        #expect(MacBusy().messageHold(F.terminal, parked: .success([kept]), by: "x") == nil)
        for busy in [MacBusy(switching: true), MacBusy(parking: true), MacBusy(crossing: true), MacBusy(elo: .resume)] {
            #expect(busy.messageHold(F.running, parked: .success([]), by: "x") != nil)
        }
    }

    @Test func theSwitchTextsAreShort() {
        #expect(EloSessionTexts.presetSwitch == "Pode abrir de outro computador")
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
        case .sessionMessage(let said): EloSessionRules.message(said, facts: facts, hold: nil).map(\.1)
        default: .failure(.notServed)
        }
    }

    func run(_ command: Elo.Command, approved: Elo.Checked) async -> Result<EloOut.SessionDone, Elo.Failure> {
        ran.withLock { $0.append(command.action) }
        self.approved.withLock { $0.append(approved) }
        return .success(EloOut.SessionDone(shortID: "abcd1234", name: "b-1", note: "O agente abriu."))
    }
}

@Suite struct EloSessionsConversationTests {
    typealias F = EloSessionFixture

    struct Challenged: Decodable {
        struct Result: Decodable {
            var nonce: String
            var summary: [String]
            var signed: [String]
            var message: String?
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
        #"{"preset":"\#(preset)","project":"side-project","message":"Confere o teste"}"#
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

    @Test(arguments: [
        #"{"elo":1,"type":"request","id":"m-1","action":"elo.challenge","args":{"action":"session.message","args":{"session":"5af853de-38d0-483b-94c0-0f58eb87dc79","message":"/clear"}}}"#,
        #"{"elo":1,"type":"request","id":"m-2","action":"session.stop","args":{"session":"5af853de-38d0-483b-94c0-0f58eb87dc79"}}"#,
    ]) func theWindowsHearsTheSameWordsWhateverTheMacSpeaks(asked: String) async throws {
        let key = try TestHelloKey()
        let first = try await talk(FakeEloSessions(), key: key)
        let portuguese = await Language.answering(in: .pt) { await first.receive(asked).lines }
        let second = try await talk(FakeEloSessions(), key: key)
        let english = await Language.answering(in: .en) { await second.receive(asked).lines }
        #expect(!portuguese.isEmpty && english == portuguese)
    }

    @Test func theMacOnlySaysItOpensSessionsWhenTheAreaIsThere() {
        #expect(
            EloConversation(mac: FakeEloMac(), sessions: FakeEloSessions()).opening().contains(
                #""mac.presets","session.start","session.stop","session.message""#))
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
        let message = SHA256.hash(data: Data("Confere o teste".utf8)).map { String(format: "%02x", $0) }.joined()
        let args = ["message.sha256:\(message)", "preset:builder", "project:side-project"]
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
        #expect(result.summary.first == "Abrir um agente no Mac")
        #expect(result.summary.last == "Com mensagem inicial, de 15 caracteres")
        #expect(result.message == "Confere o teste")
        #expect(!result.summary.contains { $0.contains("Confere") })
        #expect(result.summary.contains("Nome: b-1"))
        #expect(result.signed == ["mac.name:b-1"])
        let line = approved("session.start", args, nonce: result.nonce, signature: try key.sign(Self.windowsText(result)))
        let answer = try #require(await talk.receive(line).lines.first)
        #expect(answer.contains(#""ok":true"#) && answer.contains(#""shortID":"abcd1234""#))
        #expect(sessions.ran.withLock { $0 } == [.sessionStart])
        #expect(sessions.approved.withLock { $0.map(\.signed) } == [[Elo.Line("mac.name", "b-1")]])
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
        #expect(result.signed == ["mac.name:b-1"])
        sessions.facts.withLock { facts in
            facts.sessions.sessions.append(
                BackgroundSession(
                    sessionID: "99999999-2222-3333-4444-555555555555", name: "b-1", cwd: F.folder, kind: .background, pid: 44,
                    startedAt: Date(timeIntervalSince1970: 0)))
        }
        let line = approved("session.start", args, nonce: result.nonce, signature: try key.sign(Self.windowsText(result)))
        #expect(try EloConversationTests.answer(await talk.receive(line).lines.first).error?.code == "not_allowed")
        #expect(sessions.ran.withLock { $0 }.isEmpty)
    }

    static let standardArgs = #"{"preset":"builder"}"#

    static func standardText(_ result: Challenged.Result) -> String {
        (["kiwibridge-elo-action-v1", "action:session.start", "folder:default", "message:none", "preset:builder"] + result.signed + ["nonce:\(result.nonce)"])
            .map { $0 + "\n" }.joined()
    }

    @Test func aSignedStartInTheStandardFolderCarriesTheTrust() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let key = try TestHelloKey()
        let sessions = FakeEloSessions()
        let talk = try await talk(sessions, key: key)
        let result = try #require(try await challenge(talk, "session.start", Self.standardArgs).result)
        #expect(result.signed == ["mac.name:b-1", "mac.trust:default-folder"])
        let line = approved("session.start", Self.standardArgs, nonce: result.nonce, signature: try key.sign(Self.standardText(result)))
        #expect(try #require(await talk.receive(line).lines.first).contains(#""ok":true"#))
        #expect(sessions.approved.withLock { $0.map(\.folder) } == [F.standard])
    }

    @Test func aStandardFolderThatMovesAfterTheRequestOpensNothing() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let key = try TestHelloKey()
        let sessions = FakeEloSessions()
        let talk = try await talk(sessions, key: key)
        let result = try #require(try await challenge(talk, "session.start", Self.standardArgs).result)
        sessions.facts.withLock { $0.standard = .success(StandardFolder(path: "/Users/dev/outra", asksTrust: true)) }
        let line = approved("session.start", Self.standardArgs, nonce: result.nonce, signature: try key.sign(Self.standardText(result)))
        let refused = try #require(await talk.receive(line).lines.first)
        #expect(refused.contains("A pasta padrão do Mac mudou depois do pedido"))
        #expect(!refused.contains("/Users"))
        sessions.facts.withLock { $0.standard = .success(StandardFolder(path: F.standard, asksTrust: true)) }
        #expect(try EloConversationTests.answer(await talk.receive(line).lines.first).error?.code == "not_allowed")
        #expect(sessions.ran.withLock { $0 }.isEmpty)
    }

    @Test func aFolderThatGainsPowerAfterTheRequestIsNotTrusted() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let key = try TestHelloKey()
        let sessions = FakeEloSessions()
        let talk = try await talk(sessions, key: key)
        let result = try #require(try await challenge(talk, "session.start", Self.standardArgs).result)
        sessions.facts.withLock { $0.standard = .success(StandardFolder(path: F.standard, asksTrust: false)) }
        let line = approved("session.start", Self.standardArgs, nonce: result.nonce, signature: try key.sign(Self.standardText(result)))
        #expect(try EloConversationTests.answer(await talk.receive(line).lines.first).error?.code == "not_allowed")
        #expect(sessions.ran.withLock { $0 }.isEmpty)
    }

    @Test func aNameTheWindowsChoseAddsNoMacLine() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let talk = try await talk(FakeEloSessions(), key: try TestHelloKey())
        let named = #"{"preset":"builder","project":"side-project","name":"outra","message":"Confere o teste"}"#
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
        #expect(result.summary == ["Parar o agente b-side-project no Mac", "Pasta: side-project"])
        let text = "kiwibridge-elo-action-v1\naction:session.stop\nsession:\(F.running)\nnonce:\(result.nonce)\n"
        let answer = await talk.receive(approved("session.stop", args, nonce: result.nonce, signature: try key.sign(text))).lines.first
        #expect(try EloConversationTests.answer(answer).ok)
        #expect(sessions.ran.withLock { $0 } == [.sessionStop])
        let terminal = try await challenge(talk, "session.stop", #"{"session":"\#(F.terminal)"}"#)
        #expect(terminal.error?.code == "not_allowed")
    }
}
