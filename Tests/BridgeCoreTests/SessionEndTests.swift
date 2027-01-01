import Foundation
import Testing
@testable import BridgeCore

@Suite struct SessionEndTests {
    let b1 = SimSession.alive("aa11bb22", "side-project-b1")
    let sleepy = SimSession.asleep("ee55ff66", "web-server-b2")

    static func session(pid: Int? = 4242, kind: BackgroundSession.Kind = .background, shortID: String? = "4c86d518") -> BackgroundSession {
        BackgroundSession(
            shortID: shortID, sessionID: "4c86d518-b982-4015-a022-6f47f914e501", name: "side-project-b1", cwd: "/Users/dev/code/side-project",
            kind: kind, state: pid == nil ? .done : .working, pid: pid, status: pid == nil ? nil : .busy, startedAt: Date())
    }

    func end(_ id: String, on runner: some CommandRunner, device: SessionDevice = .windows, states: [String: String] = [:]) async throws -> SessionEnd.Outcome {
        let jobs = FileManager.default.temporaryDirectory.appending(path: "kb-jobs-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: jobs) }
        for (shortID, state) in states {
            try FileManager.default.createDirectory(at: jobs.appending(path: shortID), withIntermediateDirectories: true)
            try Data(state.utf8).write(to: jobs.appending(path: "\(shortID)/state.json"))
        }
        var config = BackgroundSessionsConfig()
        config.macJobs = jobs
        let bg = BackgroundSessions(device: device, config: config, runner: runner)
        let session = try #require(await bg.list().sessions.first { $0.shortID == id })
        return await bg.end(session)
    }

    static func steps(_ log: [String]) -> [String] {
        log.filter { !$0.hasPrefix("claude agents") }
    }

    @Test(arguments: [SessionDevice.mac, .windows])
    func theSessionStopsAndLeavesTheListWithoutAskingTheChannel(device: SessionDevice) async throws {
        let (mac, windows) = (MacSim(sessions: [b1], seats: ["aa11bb22": "b1"]), WindowsSim(sessions: [b1], seats: ["aa11bb22": "b1"]))
        let runner: any CommandRunner = device == .mac ? mac : windows
        #expect(try await end("aa11bb22", on: runner, device: device) == .removed)
        #expect(Self.steps(device == .mac ? mac.log : windows.log) == ["claude stop aa11bb22", "claude rm aa11bb22"])
    }

    @Test func whenTheStopFailsNothingElseRuns() async throws {
        let sim = WindowsSim(sessions: [b1])
        sim.set { $0.failStop = true }
        #expect(try await end("aa11bb22", on: sim) == .failed(.failed("Parar o agente saiu com erro 1: stop refused")))
        #expect(Self.steps(sim.log) == ["claude stop aa11bb22"])
    }

    @Test func whenTheRemovalIsRefusedTheStoppedSessionStaysListed() async throws {
        let why = "Tirar o agente da lista saiu com erro 1: worktree has unpushed commits"
        let sim = WindowsSim(sessions: [b1, sleepy])
        sim.set { $0.refuseRm = true }
        #expect(try await end("aa11bb22", on: sim) == SessionEnd.Outcome(.stoppedButListed(why)))
        #expect(try await end("ee55ff66", on: sim) == .failed(.failed(why)))
    }

    @Test func whoeverWorksInAClaudeWorktreeNeverLeavesTheList() async throws {
        let listed = SessionEnd.Outcome(.stoppedButListed(BackgroundSessions.inWorktree))
        var inWorktree = b1
        inWorktree.worktree = "/x"
        let windows = WindowsSim(sessions: [inWorktree])
        #expect(try await end("aa11bb22", on: windows) == listed)
        let unread = WindowsSim(sessions: [b1])
        unread.set { $0.statesFail = true }
        #expect(try await end("aa11bb22", on: unread) == listed)
        var byFolder = b1
        byFolder.cwd = #"C:\Users\dev\app\.claude\worktrees\b1"#
        let folder = WindowsSim(sessions: [byFolder])
        #expect(try await end("aa11bb22", on: folder) == listed)
        let macs = [#"{"worktreePath":"/x"}"#, "{"].map { (MacSim(sessions: [b1]), $0) }
        for (mac, state) in macs { #expect(try await end("aa11bb22", on: mac, device: .mac, states: ["aa11bb22": state]) == listed) }
        var asleep = sleepy
        asleep.worktree = "/x"
        let stopped = (MacSim(sessions: [asleep]), WindowsSim(sessions: [asleep]))
        let stays = SessionEnd.Outcome.failed(.failed(BackgroundSessions.inWorktree))
        #expect(try await end("ee55ff66", on: stopped.0, device: .mac, states: ["ee55ff66": #"{"worktreePath":"/x"}"#]) == stays)
        #expect(try await end("ee55ff66", on: stopped.1) == stays)
        #expect(Self.steps(stopped.0.log).isEmpty && Self.steps(stopped.1.log).isEmpty)
        for log in [windows.log, unread.log, folder.log] + macs.map(\.0.log) {
            #expect(log.contains("claude stop aa11bb22") && !log.contains { $0.hasPrefix("claude rm") })
        }
    }

    @Test func aSessionThatNoLongerRunsIsOnlyTakenOffTheList() async throws {
        let sim = WindowsSim(sessions: [sleepy])
        #expect(try await end("ee55ff66", on: sim) == .removed)
        #expect(Self.steps(sim.log) == ["claude rm ee55ff66"])
    }

    @Test(arguments: [
        session(kind: .interactive), session(shortID: nil), session(shortID: "x;rm"), session(shortID: "-h"),
    ])
    func aSessionWithoutABackgroundIdNeverRuns(session: BackgroundSession) async {
        let (bg, runner) = sessions(.mac) { _ in CommandResult(exitCode: 0) }
        #expect(!SessionEnd.canEnd(session))
        #expect(await bg.end(session) == .failed(.invalid("Esse agente não tem um id que a Bridge reconheça.")))
        #expect(runner.recorded.isEmpty)
    }

    @Test(arguments: ["", "-h", "a b", "x;rm", "--any"])
    func badIDsAreNeverRemoved(id: String) async {
        let (bg, runner) = sessions(.mac) { _ in CommandResult(exitCode: 0) }
        #expect(await bg.remove(Self.session(shortID: id)) == .invalid("Agente inválido: \(id)"))
        #expect(runner.recorded.isEmpty)
    }

    @Test func aSeatIsFoundByPidThenBySession() {
        let byPid = ChannelSeat(channel: "side-project", handle: "wren", folder: "/Users/dev/code/side-project", pid: 4242)
        let bySession = ChannelSeat(
            channel: "side-project", handle: "owl", folder: "/Users/dev/code/side-project", session: "4c86d518-b982-4015-a022-6f47f914e501")
        #expect(ChannelSeats(seats: [bySession, byPid]).seat(of: Self.session())?.handle == "wren")
        #expect(ChannelSeats(seats: [bySession, byPid]).seat(of: Self.session(pid: nil))?.handle == "owl")
        #expect(ChannelSeats(seats: [byPid]).seat(of: Self.session(pid: nil)) == nil)
    }

    @Test func theConfirmationSaysWhatStopsAndWhatStays() {
        let asked = SessionEnd.confirmation(Self.session(), on: .windows)
        #expect(asked.title == "Parar o agente side-project-b1?")
        #expect(asked.action == "Parar")
        #expect(asked.message.contains("para no Windows"))
        #expect(asked.message.contains("worktree do Claude, continua na lista, parado"))
        #expect(!asked.message.contains("assento") && !asked.message.contains("canal"))
    }

    @Test func theConfirmationOfASessionThatNoLongerRunsSaysSo() {
        let asked = SessionEnd.confirmation(Self.session(pid: nil), on: .mac)
        #expect(asked.title == "Tirar da lista o agente side-project-b1?")
        #expect(asked.action == "Tirar da lista")
        #expect(asked.message.contains("não está mais rodando no Mac"))
    }

    @Test func theNoticeTellsWhatHappened() {
        let session = Self.session()
        #expect(SessionEnd.notice(.removed, session: session, on: .mac) == "O agente side-project-b1 saiu da lista do Mac.")
        #expect(
            SessionEnd.notice(SessionEnd.Outcome(.stoppedButListed("x")), session: session, on: .mac)
                == "O agente side-project-b1 parou, mas continua na lista: x")
        #expect(SessionEnd.notice(.failed(.unreachable), session: session, on: .windows).hasPrefix("Não parei o agente side-project-b1: Não alcancei"))
    }
}
