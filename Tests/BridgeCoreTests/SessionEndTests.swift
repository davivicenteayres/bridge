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

    func end(_ id: String, on runner: some CommandRunner, device: SessionDevice = .windows) async throws -> SessionEnd.Outcome {
        let bg = BackgroundSessions(device: device, runner: runner)
        let session = try #require(await bg.list().sessions.first { $0.shortID == id })
        return await bg.end(session)
    }

    static func steps(_ log: [String]) -> [String] {
        log.filter { !$0.hasPrefix("claude agents") }
    }

    @Test func theSeatIsHeldBeforeTheStopAndReleasedAfterTheRemoval() async throws {
        let sim = WindowsSim(sessions: [b1], seats: ["aa11bb22": "b1"])
        #expect(try await end("aa11bb22", on: sim) == SessionEnd.Outcome(.removed, freedSeat: "b1"))
        #expect(
            Self.steps(sim.log) == [
                "kiwi seat list --all --json",
                "kiwi -c side-project --as b1 seat hold",
                "claude stop aa11bb22",
                "claude rm aa11bb22",
                "kiwi -c side-project --as b1 seat release [token tok-b1-0123456789abcdef]",
            ])
        #expect(sim.sessions.isEmpty)
    }

    @Test func onWindowsASeatKiwiCallsStoppedIsStillFoundByItsSession() async throws {
        let sim = WindowsSim(sessions: [b1], seats: ["aa11bb22": "b1"])
        sim.set {
            $0.kiwiSeesRunning = false
            $0.otherSeats = [#"{"channel":"side-project","handle":"old","pid":4242,"session":"0f0f0f0f-1111-4222-8333-444455556666","running":false}"#]
        }
        #expect(try await end("aa11bb22", on: sim) == SessionEnd.Outcome(.removed, freedSeat: "b1"))
        #expect(
            Self.steps(sim.log) == [
                "kiwi seat list --all --json",
                "kiwi -c side-project --as b1 seat hold",
                "claude stop aa11bb22",
                "claude rm aa11bb22",
                "kiwi -c side-project --as b1 seat release [token tok-b1-0123456789abcdef]",
            ])
    }

    @Test func onTheMacTheTokenGoesInOnStdinNeverOnTheLine() async throws {
        let mac = MacSim(sessions: [b1], seats: ["aa11bb22": "b1"])
        #expect(try await end("aa11bb22", on: mac, device: .mac) == SessionEnd.Outcome(.removed, freedSeat: "b1"))
        #expect(
            Self.steps(mac.log) == [
                "kiwi seat list --all --json",
                "kiwi -c side-project --as b1 seat hold",
                "claude stop aa11bb22",
                "claude rm aa11bb22",
                "kiwi -c side-project --as b1 seat release [token tok-b1-0123456789abcdef]",
            ])
    }

    @Test func whenTheSeatCannotBeHeldNothingStops() async throws {
        let sim = WindowsSim(sessions: [b1], seats: ["aa11bb22": "b1"])
        sim.set { $0.failHold = true }
        let outcome = try await end("aa11bb22", on: sim)
        guard case .failed(.failed(let why)) = outcome.state else { Issue.record("should fail: \(outcome)"); return }
        #expect(why.hasPrefix("Não consegui segurar o assento de @b1"))
        #expect(why.hasSuffix("O agente não parou."))
        #expect(!sim.log.contains { $0.hasPrefix("claude stop") || $0.hasPrefix("claude rm") })
        #expect(sim.sessions.first?.alive == true)
    }

    @Test func whenTheSeatsCannotBeReadNothingStops() async throws {
        let sim = WindowsSim(sessions: [b1], seats: ["aa11bb22": "b1"])
        sim.set { $0.kiwi = CommandResult(exitCode: 1, stderr: "daemon down") }
        let outcome = try await end("aa11bb22", on: sim)
        guard case .failed(.failed(let why)) = outcome.state else { Issue.record("should fail: \(outcome)"); return }
        #expect(why.hasPrefix("Não li os assentos do canal"))
        #expect(Self.steps(sim.log) == ["kiwi seat list --all --json"])
    }

    @Test func withoutKiwiOnTheComputerTheSessionStillStops() async throws {
        let sim = WindowsSim(sessions: [b1], seats: ["aa11bb22": "b1"])
        sim.set { $0.kiwi = CommandResult(exitCode: 127) }
        #expect(try await end("aa11bb22", on: sim) == .removed)
        #expect(Self.steps(sim.log) == ["kiwi seat list --all --json", "claude stop aa11bb22", "claude rm aa11bb22"])
    }

    @Test func aSessionWithoutASeatIsNeitherHeldNorReleased() async throws {
        let sim = WindowsSim(sessions: [b1])
        #expect(try await end("aa11bb22", on: sim) == .removed)
        #expect(Self.steps(sim.log) == ["kiwi seat list --all --json", "claude stop aa11bb22", "claude rm aa11bb22"])
    }

    @Test func whenTheStopFailsTheSeatGoesBackToTheSession() async throws {
        let sim = WindowsSim(sessions: [b1], seats: ["aa11bb22": "b1"])
        sim.set { $0.failStop = true }
        #expect(try await end("aa11bb22", on: sim) == .failed(.failed("Parar o agente saiu com erro 1: stop refused")))
        #expect(
            Array(Self.steps(sim.log).suffix(2)) == [
                "claude stop aa11bb22",
                "kiwi -c side-project --as b1 seat bind --harness claude --session aa11bb22-1111-4222-8333-444455556666 [token tok-b1-0123456789abcdef]",
            ])
    }

    @Test func whenTheRemovalIsRefusedTheStoppedSessionStaysListedAndTheSeatIsFreed() async throws {
        let sim = WindowsSim(sessions: [b1], seats: ["aa11bb22": "b1"])
        sim.set { $0.refuseRm = true }
        #expect(
            try await end("aa11bb22", on: sim)
                == SessionEnd.Outcome(.stoppedButListed("Tirar o agente da lista saiu com erro 1: worktree has unpushed commits"), freedSeat: "b1"))
        #expect(Self.steps(sim.log).last == "kiwi -c side-project --as b1 seat release [token tok-b1-0123456789abcdef]")
    }

    @Test func whenTheRemovalOfAStoppedSessionFailsTheSeatGoesBack() async throws {
        let sim = WindowsSim(sessions: [sleepy], seats: ["ee55ff66": "b2"])
        sim.set { $0.refuseRm = true }
        #expect(
            try await end("ee55ff66", on: sim) == .failed(.failed("Tirar o agente da lista saiu com erro 1: worktree has unpushed commits")))
        #expect(!sim.log.contains { $0.hasPrefix("claude stop") || $0.contains("seat release") })
        #expect(Self.steps(sim.log).last?.hasPrefix("kiwi -c side-project --as b2 seat bind") == true)
    }

    @Test func aSessionThatNoLongerRunsIsOnlyTakenOffTheList() async throws {
        let sim = WindowsSim(sessions: [sleepy], seats: ["ee55ff66": "b2"])
        #expect(try await end("ee55ff66", on: sim) == SessionEnd.Outcome(.removed, freedSeat: "b2"))
        #expect(!sim.log.contains { $0.hasPrefix("claude stop") })
        #expect(Self.steps(sim.log).contains("claude rm ee55ff66"))
    }

    @Test func whenTheReleaseFailsTheSeatStaysHeldAndTheScreenSaysSo() async throws {
        let sim = WindowsSim(sessions: [b1], seats: ["aa11bb22": "b1"])
        sim.set { $0.failRelease = true }
        let outcome = try await end("aa11bb22", on: sim)
        #expect(outcome.state == .removed)
        #expect(outcome.freedSeat == nil)
        #expect(
            outcome.seatProblem
                == "O assento de @b1 ficou segurado, sem agente (Soltar o assento de @b1 saiu com erro 1: release refused). "
                + #"Pra soltar, rode no PowerShell do Windows: & "$env:USERPROFILE\.kiwi\bin\kiwi.exe" -c side-project --as b1 seat release --stale --force"#)
    }

    @Test func onTheMacTheStuckSeatSaysToReleaseItThere() async throws {
        let mac = MacSim(sessions: [b1], seats: ["aa11bb22": "b1"])
        mac.sim.set { $0.failRelease = true }
        let outcome = try await end("aa11bb22", on: mac, device: .mac)
        #expect(outcome.seatProblem?.hasSuffix("Pra soltar, rode no terminal do Mac: kiwi -c side-project --as b1 seat release --stale --force") == true)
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
        #expect(await bg.remove(id) == .invalid("Agente inválido: \(id)"))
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

    @Test func theConfirmationSaysTheSeatIsFreedAndNotWoken() {
        let seat = ChannelSeat(channel: "side-project", handle: "wren", folder: "/Users/dev/code/side-project", pid: 4242)
        let asked = SessionEnd.confirmation(Self.session(), on: .windows, seat: seat)
        #expect(asked.title == "Parar o agente side-project-b1?")
        #expect(asked.action == "Parar")
        #expect(asked.message.contains("para no Windows"))
        #expect(asked.message.contains("o worktree sai junto"))
        #expect(asked.message.contains("O assento de @wren no canal side-project fica livre, e o canal não acorda o agente."))
    }

    @Test func withoutASeatTheConfirmationDoesNotTalkAboutOne() {
        let asked = SessionEnd.confirmation(Self.session(pid: nil), on: .mac)
        #expect(asked.title == "Tirar da lista o agente side-project-b1?")
        #expect(asked.action == "Tirar da lista")
        #expect(asked.message.contains("não está mais rodando no Mac"))
        #expect(!asked.message.contains("assento"))
    }

    @Test func theNoticeTellsWhatHappened() {
        let session = Self.session()
        #expect(SessionEnd.notice(.removed, session: session, on: .mac) == "O agente side-project-b1 saiu da lista do Mac.")
        #expect(
            SessionEnd.notice(SessionEnd.Outcome(.removed, freedSeat: "wren"), session: session, on: .mac)
                == "O agente side-project-b1 saiu da lista do Mac. O assento de @wren ficou livre.")
        #expect(
            SessionEnd.notice(SessionEnd.Outcome(.stoppedButListed("x")), session: session, on: .mac)
                == "O agente side-project-b1 parou, mas continua na lista: x")
        #expect(SessionEnd.notice(.failed(.unreachable), session: session, on: .windows).hasPrefix("Não parei o agente side-project-b1: Não alcancei"))
    }
}
