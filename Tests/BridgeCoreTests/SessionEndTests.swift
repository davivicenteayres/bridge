import Foundation
import Testing
@testable import BridgeCore

@Suite struct SessionEndTests {
    static func session(pid: Int? = 4242, kind: BackgroundSession.Kind = .background, shortID: String? = "4c86d518") -> BackgroundSession {
        BackgroundSession(
            shortID: shortID, sessionID: "4c86d518-b982-4015-a022-6f47f914e501", name: "side-project-b1", cwd: "/Users/dev/code/side-project",
            kind: kind, state: pid == nil ? .done : .working, pid: pid, status: pid == nil ? nil : .busy, startedAt: Date())
    }

    static func verbs(_ runner: CallRunner) -> [[String]] {
        runner.recorded.map { Array($0.arguments.suffix(2)) }
    }

    @Test func aRunningSessionIsStoppedThenTakenOffTheList() async {
        let (bg, runner) = sessions(.mac) { _ in CommandResult(exitCode: 0) }
        #expect(await bg.end(Self.session()) == .removed)
        #expect(Self.verbs(runner) == [["stop", "4c86d518"], ["rm", "4c86d518"]])
    }

    @Test func aSessionThatNoLongerRunsIsOnlyTakenOffTheList() async throws {
        let (bg, runner) = sessions(.windows) { _ in CommandResult(exitCode: 0) }
        #expect(await bg.end(Self.session(pid: nil)) == .removed)
        #expect(runner.recorded.count == 1)
        #expect(try windowsArgv(windowsJob(runner.recorded[0]).cmdline) == ["rm", "4c86d518"])
    }

    @Test func whenTheStopFailsTheSessionStaysOnTheList() async {
        let (bg, runner) = sessions(.mac) { _ in CommandResult(exitCode: 1, stderr: "No session matching '4c86d518'\n") }
        #expect(await bg.end(Self.session()) == .failed(.failed("Parar a sessão saiu com erro 1: No session matching '4c86d518'")))
        #expect(Self.verbs(runner) == [["stop", "4c86d518"]])
    }

    @Test func whenTheRemovalIsRefusedTheStoppedSessionIsReported() async {
        let (bg, _) = sessions(.mac) { call in
            call.arguments.contains("rm") ? CommandResult(exitCode: 1, stderr: "worktree has unpushed commits\n") : CommandResult(exitCode: 0)
        }
        #expect(await bg.end(Self.session()) == .stoppedButListed("Tirar a sessão da lista saiu com erro 1: worktree has unpushed commits"))
    }

    @Test func whenTheRemovalOfAStoppedSessionFailsItIsAFailure() async {
        let (bg, _) = sessions(.windows) { _ in CommandResult(exitCode: 255) }
        #expect(await bg.end(Self.session(pid: nil)) == .failed(.unreachable))
    }

    @Test(arguments: [
        session(kind: .interactive), session(shortID: nil), session(shortID: "x;rm"), session(shortID: "-h"),
    ])
    func aSessionWithoutABackgroundIdNeverRuns(session: BackgroundSession) async {
        let (bg, runner) = sessions(.mac) { _ in CommandResult(exitCode: 0) }
        #expect(!SessionEnd.canEnd(session))
        #expect(await bg.end(session) == .failed(.invalid("Essa sessão não tem um id que a Bridge reconheça.")))
        #expect(runner.recorded.isEmpty)
    }

    @Test(arguments: ["", "-h", "a b", "x;rm", "--any"])
    func badIDsAreNeverRemoved(id: String) async {
        let (bg, runner) = sessions(.mac) { _ in CommandResult(exitCode: 0) }
        #expect(await bg.remove(id) == .invalid("Sessão inválida: \(id)"))
        #expect(runner.recorded.isEmpty)
    }

    @Test func theConfirmationSaysTheSeatIsFreed() {
        let seat = ChannelSeat(channel: "side-project", handle: "wren", folder: "/Users/dev/code/side-project", pid: 4242)
        let asked = SessionEnd.confirmation(Self.session(), on: .windows, seat: seat)
        #expect(asked.title == "Parar a sessão side-project-b1?")
        #expect(asked.action == "Parar")
        #expect(asked.message.contains("para no Windows"))
        #expect(asked.message.contains("O assento de @wren no canal side-project fica livre."))
    }

    @Test func withoutASeatTheConfirmationDoesNotTalkAboutOne() {
        let asked = SessionEnd.confirmation(Self.session(pid: nil), on: .mac)
        #expect(asked.title == "Tirar da lista a sessão side-project-b1?")
        #expect(asked.action == "Tirar da lista")
        #expect(asked.message.contains("já não está rodando no Mac"))
        #expect(!asked.message.contains("assento"))
    }

    @Test func theNoticeTellsWhatHappened() {
        let session = Self.session()
        #expect(SessionEnd.notice(.removed, session: session, on: .mac) == "A sessão side-project-b1 saiu da lista do Mac.")
        #expect(SessionEnd.notice(.stoppedButListed("x"), session: session, on: .mac) == "A sessão side-project-b1 parou, mas continua na lista: x")
        #expect(SessionEnd.notice(.failed(.unreachable), session: session, on: .windows).hasPrefix("Não parei a sessão side-project-b1: Não alcancei"))
    }
}
