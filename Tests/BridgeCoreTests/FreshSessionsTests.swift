import Foundation
import Testing

@testable import BridgeCore

@Suite struct FreshSessionsTests {
    static let idle =
        #"{"pid":13196,"id":"4c86d518","cwd":"/x","kind":"background","startedAt":1797261269617,"sessionId":"4c86d518-b982-4015-a022-6f47f914e501","name":"side-project-b1","status":"idle","state":"blocked"}"#
    static let asking = idle.replacing(#""status":"idle""#, with: #""status":"waiting","waitingFor":"input needed""#)

    func jobs(needs: String?) throws -> URL {
        let folder = FileManager.default.temporaryDirectory.appending(path: "kb-jobs-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: folder.appending(path: "4c86d518"), withIntermediateDirectories: true)
        if let needs {
            let job = #"{"state":"working","detail":"segredo","needs":"\#(needs)","inFlight":"outro formato"}"#
            try Data(job.utf8).write(to: folder.appending(path: "4c86d518/state.json"))
        }
        return folder
    }

    func shown(_ device: SessionDevice, _ session: String, jobs: URL, before: String = "") async -> BackgroundSession.Shown? {
        var config = BackgroundSessionsConfig.lookingOnce
        config.macJobs = jobs
        let runner = CallRunner { _ in CommandResult(exitCode: 0, stdout: before + "[\(session)]") }
        return await BackgroundSessions(device: device, config: config, runner: runner).list().sessions.first?.shown
    }

    @Test func onTheMacOnlyTheClaudeOwnWordsMakeAnAgentReady() async throws {
        #expect(await shown(.mac, Self.idle, jobs: try jobs(needs: "send a prompt to start")) == .ready)
        #expect(await shown(.mac, Self.idle, jobs: try jobs(needs: "Qual pasta?")) == .needsYou)
        #expect(await shown(.mac, Self.idle, jobs: try jobs(needs: nil)) == .needsYou)
        #expect(await shown(.mac, Self.asking, jobs: try jobs(needs: "send a prompt to start")) == .needsYou)
    }

    static let gone = idle.replacing(#""pid":13196,"#, with: "").replacing(#""status":"idle","#, with: "")

    @Test func withoutAProcessOnlyAQuestionWaitsForThePerson() async throws {
        #expect(await shown(.mac, Self.gone, jobs: try jobs(needs: "Qual pasta?")) == .leftWaiting)
        #expect(await shown(.mac, Self.gone, jobs: try jobs(needs: "send a prompt to start")) == .asleep)
        #expect(await shown(.windows, Self.gone, jobs: try jobs(needs: nil), before: "kb-first:4c86d518\n") == .asleep)
        #expect(await shown(.windows, Self.gone, jobs: try jobs(needs: nil), before: "kb-first:\n") == .leftWaiting)
    }

    @Test func theWindowsSaysWhichOnesAreReadyInTheSameAnswer() async throws {
        let none = try jobs(needs: nil)
        #expect(await shown(.windows, Self.idle, jobs: none, before: "kb-first:0a1b2c3d,4c86d518\n") == .ready)
        #expect(await shown(.windows, Self.idle, jobs: none, before: "kb-first:\n") == .needsYou)
        #expect(await shown(.windows, Self.idle, jobs: none) == .needsYou)
        #expect(await shown(.windows, Self.asking, jobs: none, before: "kb-first:4c86d518\n") == .needsYou)
    }

    struct Finished: Decodable {
        struct Job: Codable {
            struct InFlight: Codable {
                var tasks, queued, drainableMonitors: Int?
                var kinds: [String]
            }

            var state, tempo: String
            var inFlight: InFlight?
            var children: [[String: String]]?
        }

        var name: String
        var over: Bool
        var job: Job
    }

    @Test(arguments: [SessionDevice.mac, .windows])
    func whoeverHasAProcessDidNotFallEvenIfTheServiceMarkedIt(device: SessionDevice) async throws {
        let none = try jobs(needs: nil)
        let marked = Self.idle.replacing(#""state":"blocked""#, with: #""state":"failed""#)
        #expect(await shown(device, marked, jobs: none) == .waiting)
        #expect(await shown(device, marked.replacing(#""status":"idle""#, with: #""status":"busy""#), jobs: none) == .working)
        #expect(await shown(device, marked.replacing(#""pid":13196,"#, with: ""), jobs: none) == .failed)
    }

    static let working = idle.replacing(#""state":"blocked""#, with: #""state":"working""#)

    @Test func anAgentWithNothingLeftToDoIsNotWorking() async throws {
        let file = URL(filePath: #filePath).deletingLastPathComponent().appending(path: "../shared/finished-agents.json")
        let cases = try JSONDecoder().decode([Finished].self, from: Data(contentsOf: file))
        let folder = try jobs(needs: nil)
        #expect(await shown(.mac, Self.working, jobs: folder) == .working)
        for one in cases {
            try JSONEncoder().encode(one.job).write(to: folder.appending(path: "4c86d518/state.json"))
            #expect(await shown(.mac, Self.working, jobs: folder) == (one.over ? .waiting : .working), "\(one.name)")
            let busy = Self.working.replacing(#""status":"idle""#, with: #""status":"busy""#)
            #expect(await shown(.mac, busy, jobs: folder) == .working, "\(one.name)")
        }
    }

    @Test func theWindowsSaysWhichOnesAreOverInTheSameAnswer() async throws {
        let none = try jobs(needs: nil)
        let over = "kb-first:\nkb-over:0a1b2c3d,4c86d518\n"
        #expect(await shown(.windows, Self.working, jobs: none, before: over) == .waiting)
        #expect(await shown(.windows, Self.working, jobs: none, before: "kb-first:4c86d518\nkb-over:\n") == .working)
        #expect(await shown(.windows, Self.working, jobs: none) == .working)
        #expect(await shown(.windows, Self.idle, jobs: none, before: over) == .needsYou)
        #expect(await shown(.windows, Self.working.replacing(#""status":"idle""#, with: #""status":"busy""#), jobs: none, before: over) == .working)
    }

    struct Kept: Decodable {
        var answer: String
        var shown: [String]
    }

    @Test func whatTheRealClaudeCodeAnsweredOnWindowsIsShownLikeTheWindowsWindowDid() async throws {
        let file = URL(filePath: #filePath).deletingLastPathComponent().appending(path: "../shared/windows-list.json")
        let kept = try JSONDecoder().decode(Kept.self, from: Data(contentsOf: file))
        let runner = CallRunner { _ in CommandResult(exitCode: 0, stdout: kept.answer) }
        let list = await BackgroundSessions(device: .windows, config: .lookingOnce, runner: runner).list()
        #expect(list.problem == nil)
        let lines = list.sessions.map { "\($0.name ?? "?"): \($0.shown.title)" }
        #expect(lines.sorted() == kept.shown.sorted())
        #expect(Set(list.sessions.map(\.shown)) == [.working, .waiting, .needsYou, .stopped])
    }

    @Test func onlyTheListAsksForTheReadyOnes() throws {
        #expect(!String(decoding: try #require(BackgroundSessions.windowsJob(commandLine: "stop x", folder: nil)), as: UTF8.self).isEmpty)
        #expect(BackgroundSession.Shown.ready.title == "pronto")
        #expect(PowerShell.commandLine(BackgroundSessions.windowsScript).count < 8191)
    }

    @Test func theClaudeOnTheMacReceivesTheExactBytes() async throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: "kb-bytes-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let claude = folder.appending(path: "claude")
        try Data("#!/bin/sh\n[ \"$1\" = --bg ] || exit 1\nfor last; do :; done\nprintf %s \"$last\" > got\necho 'backgrounded · 0a1b2c3d · x'\n".utf8).write(
            to: claude)
        try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: claude.path)
        var config = BackgroundSessionsConfig.lookingOnce
        config.macClaudePath = claude.path
        config.accepts = []
        for message in ["é e\u{301} 👋\n$HOME `ls` \"x\"\n\n", "kb64:oi", "texto simples"] {
            let sent = SessionStart(name: "x", folder: folder.path, prompt: message)
            #expect(await BackgroundSessions(device: .mac, config: config).start(sent) == .success(unseen("0a1b2c3d", "x")))
            #expect(try Data(contentsOf: folder.appending(path: "got")) == Data(message.utf8))
        }
    }
}
