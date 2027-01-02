import Foundation
import Synchronization
import Testing
@testable import BridgeCore

final class MacSim: CommandRunner {
    let sim: WindowsSim
    let onHold: (@Sendable () async -> Void)?

    init(sessions: [SimSession], onHold: (@Sendable () async -> Void)? = nil) {
        sim = WindowsSim(
            sessions: sessions.map {
                var s = $0; s.cwd = "/Users/dev/code/\(s.name)"; return s
            })
        self.onHold = onHold
    }

    var log: [String] { sim.log }

    func run(
        _ executable: String, _ arguments: [String], stdin: Data?, timeout: Duration, onLine: (@Sendable (String) -> Void)?
    ) async -> CommandResult {
        var job: WindowsSim.Job
        var argv: [String]
        switch executable {
        case "/bin/zsh":
            guard arguments.count >= 6, arguments[3] == "kb-claude" else { return CommandResult(exitCode: 2, stderr: "zsh \(arguments)") }
            job = WindowsSim.Job(exe: "claude", cmdline: "", dir: arguments[4])
            argv = Array(arguments.dropFirst(6))
        case "/bin/sh":
            guard arguments.count >= 5, arguments[2] == "kb-kiwi" else { return CommandResult(exitCode: 2, stderr: "sh \(arguments)") }
            job = WindowsSim.Job(exe: "kiwi", cmdline: "", dir: arguments[3])
            argv = Array(arguments.dropFirst(4))
            if argv.first == "--token" {
                argv.removeFirst()
                job.token = stdin.map { String(decoding: $0, as: UTF8.self).trimmingCharacters(in: .newlines) }
            }
            argv.removeFirst()
        default:
            return CommandResult(exitCode: 2, stderr: "unexpected \(executable)")
        }
        if job.exe == "kiwi", argv.last == "hold", let onHold { await onHold() }
        let call = job
        let line = argv
        return sim.state.withLock { s in
            s.log.append(([call.exe] + line).joined(separator: " ") + (call.token.map { " [token \($0)]" } ?? ""))
            return sim.answer(call, line, &s)
        }
    }

    func parker(store: ParkedSessionsStore, wait: Duration = .seconds(5)) -> MacParker {
        var config = BackgroundSessionsConfig.lookingOnce
        config.macJobs = store.url.deletingLastPathComponent().appending(path: "jobs")
        for session in sim.sessions {
            let job = config.macJobs.appending(path: session.shortID)
            try? FileManager.default.createDirectory(at: job, withIntermediateDirectories: true)
            try? Data(base64Encoded: session.state64)?.write(to: job.appending(path: "state.json"))
        }
        return MacParker(store: store, waitLimit: wait, pollEvery: .milliseconds(5), clock: .stepped, config: config, runner: self)
    }

    func agents() async -> [Agent] {
        await BackgroundSessions(device: .mac, runner: self).list().sessions.compactMap { Agent(session: $0, on: .mac) }
    }
}

private func outcomes(_ parker: MacParker, _ agents: [Agent], now: Bool = false) async -> [String: ParkOutcome] {
    await parker.park(agents, now ? .now : .wait)
}

@Suite struct MacParkerTests {
    @Test func theSessionIsWrittenDownThenStoppedAndTakenOffTheList() async throws {
        let mac = MacSim(sessions: [.alive("aa11aa11", "b1-web-server")])
        let store = try tempParkedStore()
        let agents = await mac.agents()

        let result = await outcomes(mac.parker(store: store), agents)

        #expect(result == ["mac-bg:aa11aa11": .parked])
        let stop = try #require(mac.log.firstIndex { $0 == "claude stop aa11aa11" })
        let gone = try #require(mac.log.firstIndex { $0 == "claude rm aa11aa11" })
        #expect(stop < gone)
        let parked = try #require(try store.load()).sessions
        #expect(parked.map(\.sessionID) == [agents[0].claudeSessionID])
        #expect(parked[0].cwd == "/Users/dev/code/b1-web-server" && parked[0].options == ["--model", "haiku"])
        #expect(!mac.log.contains { $0.contains("daemon") || $0.hasPrefix("kiwi") })
    }

    @Test func parkingAgainReadsTheOptionsOfWhoIsBackOnTheList() async throws {
        var agent = SimSession.alive("aa11aa11", "b1-web-server")
        agent.flags = nil
        let mac = MacSim(sessions: [agent])
        let store = try tempParkedStore()
        try store.save(ParkedSessions(sessions: [ParkedSession(sessionID: agent.sessionID, cwd: "/Users/dev", options: ["--model", "haiku"])]))
        _ = await outcomes(mac.parker(store: store), await mac.agents())
        let parked = try #require(try store.load()).sessions
        #expect(parked.count == 1 && parked[0].options == nil && parked[0].cwd == "/Users/dev/code/b1-web-server")
        #expect(!mac.log.contains("claude rm aa11aa11"))
    }

    @Test func nobodyIsAwakeAfterParkingWheneverAnotherProgramWakesThem() async throws {
        let sessions = [SimSession.alive("aa11aa11", "b1-a"), .alive("bb22bb22", "b2-b")]
        let quiet = MacSim(sessions: sessions)
        let agents = await quiet.agents()
        _ = await outcomes(quiet.parker(store: try tempParkedStore()), agents, now: true)
        for call in 1...quiet.sim.state.withLock(\.claudeCalls) {
            let mac = MacSim(sessions: sessions)
            mac.sim.set { $0.wakes = .once(after: call) }
            let store = try tempParkedStore()
            let parker = mac.parker(store: store)
            let result = await outcomes(parker, agents, now: true)
            #expect(result.values.allSatisfy { $0 == .parked }, "chamada \(call): \(result)")
            #expect(mac.sim.sessions.filter(\.alive).isEmpty, "chamada \(call)")
            #expect(await parker.resume().failures.isEmpty)
            #expect(mac.sim.sessions.filter(\.alive).count == 2, "chamada \(call)")
        }
    }

    @Test func whoeverKeepsWakingIsSaidToBeOnAndLeavesTheJournal() async throws {
        let mac = MacSim(sessions: [.alive("aa11aa11", "b1-a")])
        let agents = await mac.agents()
        mac.sim.set {
            $0.wakes = .always
            $0.refuseRm = true
        }
        let store = try tempParkedStore()
        let result = await outcomes(mac.parker(store: store), agents, now: true)
        #expect(result == ["mac-bg:aa11aa11": .leftRunning("Outro programa voltou a ligar. Ficou ligado.")])
        #expect(try store.load() == nil)
    }

    @Test func whoeverCannotLeaveTheListIsParkedButMayWake() async throws {
        var odd = SimSession.alive("aa11aa11", "b1-a")
        odd.flags = ["--add-dir", "/x"]
        let mac = MacSim(sessions: [odd])
        let result = await outcomes(mac.parker(store: try tempParkedStore()), await mac.agents(), now: true)
        #expect(result == ["mac-bg:aa11aa11": .parkedButMayWake])
        #expect(!mac.log.contains { $0.hasPrefix("claude rm") })
    }

    @Test func aTurnThatEndsIsAwaitedThenStopped() async throws {
        let mac = MacSim(sessions: [.alive("cc33cc33", "b1-a", busyPolls: 3)])
        let store = try tempParkedStore()
        let agents = await mac.agents()
        let events = Mutex<[ParkEvent]>([])

        let result = await mac.parker(store: store, wait: .seconds(60)).park(agents, .wait) { event in
            events.withLock { $0.append(event) }
        }

        #expect(result == ["mac-bg:cc33cc33": .parked])
        let seen = events.withLock { $0 }
        #expect(
            seen.filter { if case .found = $0 { false } else { true } } == [
                .waiting(agents[0]), .turnEnded(agents[0]), .stopping(agents[0]), .done(agents[0], .parked),
            ])
        #expect(mac.log.contains("claude stop cc33cc33"))
        #expect(try store.load()?.sessions.compactMap(\.shortID) == ["cc33cc33"])
    }

    @Test func nowStopsABusySessionWithoutWaiting() async throws {
        let mac = MacSim(sessions: [.alive("dd44dd44", "b2-b", busy: true)])
        let store = try tempParkedStore()

        let result = await outcomes(mac.parker(store: store, wait: .seconds(30)), await mac.agents(), now: true)

        #expect(result == ["mac-bg:dd44dd44": .parked])
        #expect(mac.log.contains("claude stop dd44dd44"))
    }

    @Test func aListThatDiesAfterTheStopKeepsTheSessionInTheJournal() async throws {
        let mac = MacSim(sessions: [.alive("aa11aa11", "b1-web-server")])
        let store = try tempParkedStore()
        let agents = await mac.agents()
        mac.sim.set { $0.listFailsAfterStop = true }

        let result = await outcomes(mac.parker(store: store), agents)

        guard case .leftRunning(let why)? = result["mac-bg:aa11aa11"] else {
            Issue.record("não pode dizer que parou: \(result)")
            return
        }
        #expect(why.hasPrefix("Parei, mas não consegui conferir"))
        #expect(try store.load()?.sessions.count == 1)
    }

    @Test func anAgentWithoutItsSessionIsLeftAlone() async throws {
        let mac = MacSim(sessions: [.alive("aa11aa11", "b1-web-server")])
        let store = try tempParkedStore()
        var stranger = try #require(await mac.agents().first)
        stranger.claudeSessionID = "ee55ee55-1111-4222-8333-444455556666"

        let result = await outcomes(mac.parker(store: store), [stranger])

        #expect(result.values.allSatisfy { if case .leftRunning = $0 { true } else { false } })
        #expect(!mac.log.contains { $0.hasPrefix("claude stop") })
        #expect(try store.load() == nil)
    }

}

@Suite struct MacResumeTests {
    @Test func theSessionComesBackWithItsOptionsAndItsId() async throws {
        let mac = MacSim(sessions: [.alive("aa11aa11", "b1-web-server")])
        let store = try tempParkedStore()
        let parker = mac.parker(store: store)
        _ = await parker.park(await mac.agents(), .wait)

        #expect(await parker.resume().failures.isEmpty)

        let resume = try #require(mac.log.first { $0.hasPrefix("claude --resume") })
        #expect(resume.contains("--name b1-web-server --model haiku "))
        #expect(mac.sim.sessions.map(\.shortID) == ["aa11aa11"])
        #expect(try store.load() == nil)
    }

    @Test func aSessionAlreadyRunningIsNotResumedTwice() async throws {
        let mac = MacSim(sessions: [.alive("aa11aa11", "b1-web-server")])
        let store = try tempParkedStore()
        let parker = mac.parker(store: store)
        _ = await parker.park(await mac.agents(), .wait)
        mac.sim.set {
            $0.sessions = $0.forgotten
            $0.sessions[0].alive = true
        }

        let failures = await parker.resume().failures

        #expect(failures.isEmpty)
        #expect(!mac.log.contains { $0.hasPrefix("claude --resume") })
        #expect(try store.load() == nil)
    }

    @Test func aSessionThatWokeUpMeanwhileHasItsCopyStopped() async throws {
        let mac = MacSim(sessions: [.alive("aa11aa11", "b1-web-server")])
        let store = try tempParkedStore()
        let parker = mac.parker(store: store)
        _ = await parker.park(await mac.agents(), .wait)
        mac.sim.set { $0.wakesBeforeResume = ["aa11aa11"] }

        let failures = await parker.resume().failures

        #expect(failures.isEmpty)
        let resume = try #require(mac.log.firstIndex { $0.hasPrefix("claude --resume") })
        #expect(mac.log[resume...].filter { $0.hasPrefix("claude stop ") } == ["claude stop c011aa11"])
        #expect(mac.sim.sessions.map(\.alive) == [true, false])
        #expect(try store.load() == nil)
    }

    @Test func aCopyThatWillNotStopIsAFailureAndTheSessionStaysInTheJournal() async throws {
        let mac = MacSim(sessions: [.alive("aa11aa11", "b1-web-server")])
        let store = try tempParkedStore()
        let parker = mac.parker(store: store)
        _ = await parker.park(await mac.agents(), .wait)
        mac.sim.set {
            $0.wakesBeforeResume = ["aa11aa11"]
            $0.failStop = true
        }

        let failures = await parker.resume().failures

        let why = try #require(failures["aa11aa11-1111-4222-8333-444455556666"])
        #expect(why.contains("cópia (c011aa11)") && why.contains("não parou"))
        #expect(try store.load()?.sessions.compactMap(\.shortID) == ["aa11aa11"])
    }

    @Test func whoHasNoProcessAfterResumingDidNotComeBack() async throws {
        let mac = MacSim(sessions: [.alive("aa11aa11", "b1-a"), .alive("bb22bb22", "b2-b")])
        let store = try tempParkedStore()
        let parker = mac.parker(store: store)
        _ = await parker.park(await mac.agents(), .wait)
        mac.sim.set { $0.fallsAfterResume = ["aa11aa11"] }

        let failures = await parker.resume().failures

        #expect(failures.mapValues(\.description) == ["aa11aa11-1111-4222-8333-444455556666": "O agente não voltou: ele não ficou de pé depois de retomar."])
        #expect(try store.load()?.sessions.compactMap(\.shortID) == ["aa11aa11"])
    }

    @Test func afterACrashEveryoneComesBackAndOnlyWhoMayHaveAskedNeedsThePerson() async throws {
        let mac = MacSim(sessions: crashed)
        let store = try tempParkedStore()
        let parker = mac.parker(store: store)
        try store.save(ParkedSessions(sessions: mac.sim.sessions.map { ParkedSession(sessionID: $0.sessionID, name: $0.name, cwd: $0.cwd) }))
        mac.sim.set { $0.failResume = ["bb22bb22"] }

        let back = await parker.resume()

        #expect(Array(back.failures.keys) == [crashed[1].sessionID])
        #expect(back.needs.count == 2)
        #expect(back.needs[crashed[2].sessionID]?.contains("O agente b3 voltou a rodar, mas o Claude Code não repete a pergunta") == true)
        #expect(back.needs[crashed[3].sessionID]?.contains("Não deu pra saber se ele tinha uma pergunta") == true)
        let resumes = mac.log.filter { $0.hasPrefix("claude --resume") }
        #expect(resumes.map { $0.hasSuffix("--bg") } == [false, false, true, true])
        #expect(mac.sim.sessions.map(\.alive) == [true, false, true, true])
        #expect(try store.load()?.sessions.map(\.sessionID) == [crashed[1].sessionID])
    }

    @Test func whoWasParkedWhileAskingComesBackWithoutAWord() async throws {
        var (works, asks) = (SimSession.alive("aa11aa11", "b1"), SimSession.alive("bb22bb22", "b2"))
        works.last = LastMoment(state: "working", tempo: "idle")
        asks.last = LastMoment(state: "working", tempo: "blocked", needs: "answer: Qual?")
        let mac = MacSim(sessions: [works, asks])
        let store = try tempParkedStore()
        let parker = mac.parker(store: store)
        _ = await parker.park(await mac.agents(), .now)
        #expect(try store.load()?.sessions.map(\.left) == [.going, .asking])

        let back = await parker.resume()

        #expect(back.failures.isEmpty && Array(back.needs.keys) == [asks.sessionID])
        let spoken = mac.log.filter { $0.hasPrefix("claude --resume") }.map { $0.contains(" kb64:") }
        #expect(spoken == [true, false])
    }

    @Test func whatDidNotComeBackStaysInTheJournal() async throws {
        let mac = MacSim(sessions: [.alive("aa11aa11", "b1-a"), .alive("bb22bb22", "b2-b")])
        let store = try tempParkedStore()
        let parker = mac.parker(store: store)
        _ = await parker.park(await mac.agents(), .wait)
        mac.sim.set { $0.failResume = ["aa11aa11"] }

        let failures = await parker.resume().failures

        #expect(Array(failures.keys) == ["aa11aa11-1111-4222-8333-444455556666"])
        #expect(try store.load()?.sessions.compactMap(\.shortID) == ["aa11aa11"])
    }
}

@Suite struct MacKiwiScriptTests {
    @Test func theSeatTokenGoesThroughTheEnvironmentNeverTheArguments() async throws {
        let dir = FileManager.default.temporaryDirectory.appending(path: "kb-mac-kiwi-\(UUID().uuidString)")
        let project = dir.appending(path: "side project")
        try FileManager.default.createDirectory(at: project, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        let fake = dir.appending(path: "kiwi")
        let script = """
            #!/bin/sh
            printf '%s\\n' "$@" > "\(dir.path)/args"
            pwd -P > "\(dir.path)/cwd"
            printf '%s' "${KIWI_SEAT_TOKEN-unset}" > "\(dir.path)/token"
            """
        try script.write(to: fake, atomically: true, encoding: .utf8)
        try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: fake.path)
        var config = BackgroundSessionsConfig.lookingOnce
        config.macKiwiPath = fake.path
        let mac = BackgroundSessions(device: .mac, config: config, runner: LimitedRunner())
        let seat = ParkedSeat(channel: "side-project", handle: "gentle-otter", token: "tok-side-project-0123456789abcdef")

        let error = await mac.bindSeat(seat, sessionID: "aa11aa11-1111-4222-8333-444455556666", in: project.path)

        #expect(error == nil, "\(String(describing: error))")
        let args = try String(contentsOf: dir.appending(path: "args"), encoding: .utf8)
        #expect(args == "-c\nside-project\n--as\ngentle-otter\nseat\nbind\n--harness\nclaude\n--session\naa11aa11-1111-4222-8333-444455556666\n")
        #expect(try String(contentsOf: dir.appending(path: "token"), encoding: .utf8) == "tok-side-project-0123456789abcdef")
        #expect(try String(contentsOf: dir.appending(path: "cwd"), encoding: .utf8).hasSuffix("/\(dir.lastPathComponent)/side project\n"))

        let list = await mac.run(.kiwi, ["version"], in: nil, timeout: .seconds(10))
        #expect(list.succeeded)
        #expect(try String(contentsOf: dir.appending(path: "token"), encoding: .utf8) == "unset")

        config.macKiwiPath = dir.appending(path: "nao-existe").path
        let missing = await BackgroundSessions(device: .mac, config: config, runner: LimitedRunner())
            .bindSeat(seat, sessionID: "aa11aa11-1111-4222-8333-444455556666", in: project.path)
        #expect(missing == .claudeMissing)
    }
}

@Suite struct MacTerminalSessionsTests {
    static func session(_ id: String, _ kind: BackgroundSession.Kind, pid: Int? = 901, state: BackgroundSession.State = .working) -> BackgroundSession {
        BackgroundSession(
            shortID: id, sessionID: "\(id)-1111-4222-8333-444455556666", name: "b1-side-project", cwd: "/Users/dev/code/side-project", kind: kind,
            state: state, pid: pid, startedAt: Date(timeIntervalSinceNow: -60))
    }

    @Test func aSessionOpenInATerminalIsShownButIsNotAnAgentToPark() throws {
        let sessions = [Self.session("aa11aa11", .interactive), Self.session("bb22bb22", .background), Self.session("cc33cc33", .interactive, pid: nil)]

        let mac = SessionGroups(sessions, on: .mac)

        #expect(mac.agents.map(\.block) == ["mac-bg:bb22bb22"])
        let open = try #require(mac.inTerminal.first)
        #expect(mac.inTerminal.count == 1 && open.block == "mac-term:aa11aa11" && open.isInTerminal)
        #expect(open.pid == 901 && open.project == "side-project" && open.sessionName == "b1-side-project")
        #expect(mac.agents.allSatisfy { !$0.isInTerminal })
        #expect(SessionGroups(sessions, on: .windows).inTerminal.isEmpty)
        #expect(SessionGroups([Self.session("dd44dd44", .interactive, state: .stopped)], on: .mac).inTerminal.isEmpty)
    }

    @Test func theParkLeavesASessionOpenInATerminalAlone() async throws {
        var open = SimSession.alive("aa11aa11", "b1-web-server")
        open.kind = "interactive"
        let mac = MacSim(sessions: [open, .alive("bb22bb22", "b2-web-server")])
        let store = try tempParkedStore()
        let list = await BackgroundSessions(device: .mac, runner: mac).list().sessions
        let groups = SessionGroups(list, on: .mac)
        #expect(groups.inTerminal.count == 1)

        let result = await mac.parker(store: store).park(groups.agents + groups.inTerminal, .now)

        #expect(result["mac-bg:bb22bb22"] == .parked)
        guard case .leftRunning? = result["mac-term:aa11aa11"] else {
            Issue.record("o agente do terminal não podia ser estacionada: \(result)")
            return
        }
        #expect(!mac.log.contains("claude stop aa11aa11"))
        #expect(try store.load()?.sessions.compactMap(\.shortID) == ["bb22bb22"])
    }

    @Test func theCardCountsTheSessionsLeftOpenInATerminal() {
        #expect(MacParker.leftOpenNote(0) == nil)
        #expect(MacParker.leftOpenNote(1) == "1 agente aberto num terminal ficou ligado.")
        #expect(MacParker.leftOpenNote(3) == "3 agentes abertos num terminal ficaram ligados.")
    }
}
