import Foundation
import Testing
@testable import BridgeCore

@Suite struct ClaudeModelsTests {
    static let secret = "pessoa@example.com"

    static func entry(_ value: String, _ id: String, _ name: String, overflow: Bool = false, efforts: String = #"["low","medium","high"]"#) -> String {
        #"{"value":"\#(value)","resolvedModel":"\#(id)","displayName":"\#(name)","overflow":\#(overflow),"supportedEffortLevels":\#(efforts)}"#
    }

    static func reply(_ entries: [String], id: String = ModelList.requestID, subtype: String = "success") -> String {
        #"{"type":"system","subtype":"init"}"# + "\n"
            + #"{"type":"control_response","response":{"subtype":"\#(subtype)","request_id":"\#(id)","response":{"account":{"email":"\#(secret)"},"models":[\#(entries.joined(separator: ","))]}}}"#
            + "\n"
    }

    static let newer = reply([
        entry("default", "claude-opus-6-0", "Default (recommended)"),
        entry("opus", "claude-opus-6-0", "Opus 6"),
        entry("saga", "claude-saga-1-0", "Saga 1"),
        entry("claude-opus-5-6", "claude-opus-5-6", "Opus 5.6", overflow: true),
    ])

    static func folder() -> URL { FileManager.default.temporaryDirectory.appending(path: "kiwibridge-models-\(UUID().uuidString)") }

    static func sessions(_ runner: CallRunner) -> BackgroundSessions { BackgroundSessions(device: .mac, runner: runner) }

    static func answering(_ out: String, exit: Int32 = 0) -> CallRunner { CallRunner { _ in CommandResult(exitCode: exit, stdout: out) } }

    @Test func aVersionAndAFamilyTheCodeDoesNotKnowReachThePickerAndTheSession() async throws {
        let models = ClaudeModels(url: Self.folder().appending(path: "models.json"))
        let runner = Self.answering(Self.newer)
        let list = await models.refresh(from: Self.sessions(runner))

        #expect(list.models.map(\.label) == ["Opus 6", "Saga 1"])
        #expect(list.efforts(.opus, keeping: .low) == [.low, .medium, .high])
        #expect(list.efforts(.opus, keeping: .max) == [.low, .medium, .high, .max])
        let saga = try #require(PresetModel(family: "saga"))
        var preset = Preset.blank()
        #expect(preset.arguments(models: list).contains("claude-opus-6-0"))
        #expect(preset.settingsJSON(models: list).contains(#""modelSettings":{"claude-opus-6-0""#))
        preset.model = saga
        #expect(preset.arguments(models: list).contains("claude-saga-1-0"))
        let call = try #require(runner.recorded.first)
        #expect(call.stdin == ModelList.question)
        #expect(call.arguments.suffix(ModelList.arguments.count) == ModelList.arguments[...])
    }

    @Test func aFullIDNextToItsFamilyNeverTakesTheFamilysPlace() {
        let old = [
            Self.entry("claude-opus-5-5", "claude-opus-5-5", "Opus 5.5"), Self.entry("claude-sonnet-5-5", "claude-sonnet-5-5", "Sonnet 5.5"),
        ]
        let short = [Self.entry("opus", "claude-opus-5-6", "Opus 5.6"), Self.entry("sonnet", "claude-sonnet-5-6", "Sonnet 5.6")]
        for entries in [old + short, short + old] {
            #expect(ModelList.answer(in: Self.reply(entries))?.models.map(\.id) == ["claude-opus-5-6", "claude-sonnet-5-6"])
        }
        #expect(ModelList.answer(in: Self.reply(old)) == nil)
    }

    @Test func aFamilyOutOfTheListIsRefusedWithAReasonAndNeverSwapped() async throws {
        let list = try #require(ModelList.answer(in: Self.newer))
        #expect(list.problem(.opus) == nil)
        let why = try #require(list.problem(.sonnet))
        var preset = Preset.blank()
        preset.model = .sonnet
        let new = NewSession(device: .mac, preset: preset, folder: "/Users/dev/code/side-project", name: "x", message: "convite")
        let refused = SessionLaunch.request(new, among: BackgroundSessionList(device: .mac), mcpConfig: nil, models: list)
        #expect(refused == .failure(.modelGone(why)))
        #expect(EloSessionRules.failure(.modelGone(why)).message == why)
        #expect(!preset.arguments(models: list).contains { $0.contains("opus") })
    }

    @Test func aCrossingWithTheFamilyOutOfTheListAsksForTheFamilyByName() throws {
        let list = try #require(ModelList.answer(in: Self.newer))
        var preset = Preset.blank()
        preset.model = .sonnet
        let options = SessionLaunch.options(for: preset, mcpConfig: nil, models: list, on: .windows)
        let flag = try #require(options.firstIndex(of: "--model"))
        #expect(options[flag + 1] == "sonnet")
        #expect(BackgroundSessions.optionsProblem(options) == nil)
    }

    @Test(arguments: [(SessionDevice.windows, "opus"), (.mac, "claude-opus-6-0")])
    func theClaudeOfWhereTheSessionOpensPicksTheVersion(device: SessionDevice, model: String) throws {
        let list = try #require(ModelList.answer(in: Self.newer))
        var preset = Preset.blank()
        preset.contextWindow = 300_000
        let new = NewSession(device: device, preset: preset, folder: "C:\\code", name: "x", message: "convite")
        let start = try SessionLaunch.request(new, among: BackgroundSessionList(device: device), mcpConfig: nil, models: list).get()
        let flag = try #require(start.options.firstIndex(of: "--model"))
        #expect(start.options[flag + 1] == model)
        #expect(start.options.contains(#"{"autoCompactWindow":300000,"modelSettings":{"\#(model)":{"autoCompactWindow":300000}}}"#))
        #expect(BackgroundSessions.optionsProblem(start.options) == nil)
    }

    @Test func theMacListDoesNotRefuseWhatOnlyTheWindowsMayKnow() throws {
        let list = try #require(ModelList.answer(in: Self.newer))
        #expect(list.problem(.sonnet) != nil)
        #expect(list.opening(on: .windows).problem(.sonnet) == nil)
        #expect(list.opening(on: .windows).label(.opus) == "Opus")
        #expect(list.opening(on: .mac) == list)
    }

    @Test func readingThePresetsOverTheLinkRenewsTheList() async {
        let (renewed, renew) = AsyncStream.makeStream(of: Void.self)
        let sessions = LiveEloSessions(
            presetStore: PresetStore(url: Self.folder().appending(path: "presets.json")), renewModels: { renew.yield() })
        #expect(await sessions.presets() == Preset.builtIns)
        var waiting = renewed.makeAsyncIterator()
        #expect(await waiting.next() != nil)
    }

    @Test(arguments: [
        "", "not json", #"{"type":"control_response"}"#, reply([]), reply([entry("opus", "claude-opus-6-0", "Opus 6")], id: "outro"),
        reply([entry("opus", "claude-opus-6-0", "Opus 6")], subtype: "error"), reply([entry("opus", "--flag x", "Opus 6")]),
        reply([entry("opus", "claude-opus-6-0", "")]), reply([#"{"value":"opus"}"#]),
    ])
    func aStrangeAnswerKeepsWhatWasThere(out: String) async {
        let models = ClaudeModels(url: Self.folder().appending(path: "models.json"))
        #expect(await models.refresh(from: Self.sessions(Self.answering(out))) == .inCode)
    }

    @Test func aFailureKeepsTheLastGoodListAndAsksAgainNextTime() async {
        let models = ClaudeModels(url: Self.folder().appending(path: "models.json"))
        let start = Date(timeIntervalSince1970: 1_000_000)
        let good = await models.refresh(from: Self.sessions(Self.answering(Self.newer)), now: start)
        let quiet = Self.answering(Self.newer)
        await models.refresh(from: Self.sessions(quiet), now: start + 3599)
        #expect(quiet.recorded.isEmpty)
        let broken = Self.answering(Self.newer, exit: 1)
        #expect(await models.refresh(from: Self.sessions(broken), now: start + 3600) == good)
        #expect(await models.refresh(from: Self.sessions(broken), now: start + 3601) == good)
        #expect(broken.recorded.count == 2)
    }

    @Test func afterAFailureTheLinkWaitsAndThePersonDoesNot() async {
        let models = ClaudeModels(url: Self.folder().appending(path: "models.json"))
        let start = Date(timeIntervalSince1970: 1_000_000)
        let broken = Self.answering("", exit: 1)
        for second in stride(from: 0.0, to: 600, by: 15) {
            await models.refresh(from: Self.sessions(broken), for: .link, now: start + second)
        }
        #expect(broken.recorded.count == 1)
        await models.refresh(from: Self.sessions(broken), for: .link, now: start + 600)
        #expect(broken.recorded.count == 2)
        await models.refresh(from: Self.sessions(broken), for: .person, now: start + 601)
        #expect(broken.recorded.count == 3)
        await models.refresh(from: Self.sessions(broken), for: .link, now: start + 1200)
        #expect(broken.recorded.count == 3)
    }

    @Test func theSavedListComesBackWithoutGoingBelowTheCode() async throws {
        let folder = Self.folder()
        defer { try? FileManager.default.removeItem(at: folder) }
        let url = folder.appending(path: "models.json")
        let answer = Self.reply([
            Self.entry("opus", "claude-opus-5-5", "Opus 5.5"), Self.entry("sonnet", "claude-sonnet-5-10", "Sonnet 5.10"),
        ])
        let live = await ClaudeModels(url: url).refresh(from: Self.sessions(Self.answering(answer)))
        #expect(live.models.map(\.id) == ["claude-opus-5-5", "claude-sonnet-5-10"])
        let next = ClaudeModels(url: url)
        next.restore()
        #expect(next.list.models.map(\.id) == ["claude-opus-5-6", "claude-sonnet-5-10"])
        try Data("lixo".utf8).write(to: url)
        let broken = ClaudeModels(url: url)
        broken.restore()
        #expect(broken.list == .inCode)
    }

    @Test(arguments: [Int32(0), 1])
    func theAccountNeverReachesTheLogNorTheDisk(exit: Int32) async throws {
        let folder = Self.folder()
        defer { try? FileManager.default.removeItem(at: folder) }
        let log = BridgeLog(file: LogFile(folder: folder.appending(path: "log")), toSystem: false, home: "/Users/dev")
        let sessions = BackgroundSessions(device: .mac, runner: LoggedRunner(Self.answering(Self.newer, exit: exit), log: log))
        await ClaudeModels(url: folder.appending(path: "models.json")).refresh(from: sessions)
        var written = ""
        for file in try FileManager.default.subpathsOfDirectory(atPath: folder.path) {
            written += (try? String(contentsOf: folder.appending(path: file), encoding: .utf8)) ?? ""
        }
        #expect(written.contains("--no-session-persistence"))
        #expect(written.contains("Saga 1") == (exit == 0))
        #expect(!written.contains(Self.secret) && !written.contains("account"))
    }
}
