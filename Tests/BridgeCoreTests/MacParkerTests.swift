import Foundation
import Synchronization
import Testing
@testable import BridgeCore

final class MacSim: CommandRunner {
    let sim: WindowsSim
    let onHold: (@Sendable () async -> Void)?

    init(sessions: [SimSession], seats: [String: String] = [:], onHold: (@Sendable () async -> Void)? = nil) {
        sim = WindowsSim(
            sessions: sessions.map {
                var s = $0; s.cwd = "/Users/dev/code/\(s.name)"; return s
            }, seats: seats)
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
        MacParker(store: store, waitLimit: wait, pollEvery: .milliseconds(5), clock: .stepped, runner: self)
    }

    func agents() async -> [Agent] {
        await BackgroundSessions(device: .mac, runner: self).list().sessions.compactMap { Agent(session: $0, on: .mac) }
    }
}

private func outcomes(_ parker: MacParker, _ agents: [Agent], now: Bool = false) async -> [String: ParkOutcome] {
    await parker.park(agents, now: now)
}

@Suite struct MacParkerTests {
    @Test func theSeatIsHeldAndWrittenDownBeforeTheSessionStops() async throws {
        let mac = MacSim(sessions: [.alive("aa11aa11", "b1-web-server")], seats: ["aa11aa11": "gentle-otter"])
        let store = try tempParkedStore()
        let agents = await mac.agents()

        let result = await outcomes(mac.parker(store: store), agents)

        #expect(result == ["mac-bg:aa11aa11": .parked])
        let hold = try #require(mac.log.firstIndex { $0.hasSuffix("seat hold") })
        let stop = try #require(mac.log.firstIndex { $0 == "claude stop aa11aa11" })
        #expect(hold < stop)
        #expect(mac.log[hold] == "kiwi -c side-project --as gentle-otter seat hold")
        let parked = try #require(try store.load()).sessions
        #expect(parked.map(\.sessionID) == [agents[0].claudeSessionID])
        #expect(parked[0].cwd == "/Users/dev/code/b1-web-server" && parked[0].seat?.token == "tok-gentle-otter-0123456789abcdef")
        #expect(!mac.log.contains { $0.contains("daemon") })
    }

    @Test func aSessionWithoutASeatIsStoppedWithoutAskingKiwi() async throws {
        let mac = MacSim(sessions: [.alive("bb22bb22", "rev-side-project")])
        let store = try tempParkedStore()

        let result = await outcomes(mac.parker(store: store), await mac.agents())

        #expect(result == ["mac-bg:bb22bb22": .parked])
        #expect(!mac.log.contains { $0.contains("hold") })
        #expect(try store.load()?.sessions.first?.seat == nil)
    }

    @Test func aTurnThatEndsIsAwaitedThenStopped() async throws {
        let mac = MacSim(sessions: [.alive("cc33cc33", "b1-a", busyPolls: 3)])
        let store = try tempParkedStore()
        let agents = await mac.agents()
        let events = Mutex<[ParkEvent]>([])

        let result = await mac.parker(store: store, wait: .seconds(60)).park(agents, now: false) { event in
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

    @Test func aTurnThatDoesNotEndKeepsTheSessionOnWhileTheOthersPark() async throws {
        let mac = MacSim(sessions: [.alive("aa11aa11", "b1-a"), .alive("dd44dd44", "b2-b", busy: true)])
        let store = try tempParkedStore()

        let result = await outcomes(mac.parker(store: store, wait: .milliseconds(50)), await mac.agents())

        #expect(result["mac-bg:aa11aa11"] == .parked)
        #expect(result["mac-bg:dd44dd44"] == .leftRunning(MacParker.stillWorking))
        #expect(mac.log.contains("claude stop aa11aa11") && !mac.log.contains("claude stop dd44dd44"))
        #expect(try store.load()?.sessions.compactMap(\.shortID) == ["aa11aa11"])
    }

    @Test func nowStopsABusySessionWithoutWaiting() async throws {
        let mac = MacSim(sessions: [.alive("dd44dd44", "b2-b", busy: true)])
        let store = try tempParkedStore()

        let result = await outcomes(mac.parker(store: store, wait: .seconds(30)), await mac.agents(), now: true)

        #expect(result == ["mac-bg:dd44dd44": .parked])
        #expect(mac.log.contains("claude stop dd44dd44"))
    }

    @Test func aSeatThatCannotBeHeldKeepsTheSessionOn() async throws {
        let mac = MacSim(sessions: [.alive("aa11aa11", "b1-web-server")], seats: ["aa11aa11": "gentle-otter"])
        let store = try tempParkedStore()
        let agents = await mac.agents()
        mac.sim.set { $0.seats = [:] }
        mac.sim.set { $0.kiwi = CommandResult(exitCode: 1, stderr: "server down") }

        let result = await outcomes(mac.parker(store: store), agents)

        guard case .leftRunning(let why)? = result["mac-bg:aa11aa11"] else {
            Issue.record("deveria ter ficado ligado: \(result)")
            return
        }
        #expect(why.contains("assentos"))
        #expect(!mac.log.contains { $0.hasPrefix("claude stop") })
        #expect(try store.load()?.sessions.isEmpty ?? true)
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

    @Test func cancellingWhileHoldingGivesTheSeatsBackAndStopsNobody() async throws {
        let entered = AsyncStream<Void>.makeStream()
        let mac = MacSim(sessions: [.alive("aa11aa11", "b1-web-server")], seats: ["aa11aa11": "gentle-otter"]) {
            entered.continuation.yield()
            try? await Task.sleep(for: .milliseconds(100))
        }
        let store = try tempParkedStore()
        let agents = await mac.agents()
        let parker = mac.parker(store: store)

        let run = Task { await parker.park(agents, now: true) }
        for await _ in entered.stream { break }
        run.cancel()
        let result = await run.value

        guard case .leftRunning? = result["mac-bg:aa11aa11"] else {
            Issue.record("deveria ter ficado ligado: \(result)")
            return
        }
        #expect(!mac.log.contains { $0.hasPrefix("claude stop") })
        #expect(mac.log.contains { $0.contains("seat bind") && $0.contains("[token tok-gentle-otter-0123456789abcdef]") })
        #expect(try store.load() == nil)
    }
}

@Suite struct MacResumeTests {
    @Test func theSessionComesBackAndOnlyThenGetsItsSeat() async throws {
        let mac = MacSim(sessions: [.alive("aa11aa11", "b1-web-server")], seats: ["aa11aa11": "gentle-otter"])
        let store = try tempParkedStore()
        let parker = mac.parker(store: store)
        _ = await parker.park(await mac.agents(), now: false)

        let failures = await parker.resume()

        #expect(failures.isEmpty)
        let resume = try #require(mac.log.firstIndex { $0.hasPrefix("claude --resume") })
        let bind = try #require(mac.log.firstIndex { $0.contains("seat bind") })
        #expect(resume < bind)
        #expect(mac.log[resume].contains("--bg O Mac voltou do \"Desligar tudo\". O seu assento no canal volta em instantes"))
        #expect(mac.sim.sessions.map(\.shortID) == ["aa11aa11"])
        #expect(mac.log[bind].hasSuffix("--session aa11aa11-1111-4222-8333-444455556666 [token tok-gentle-otter-0123456789abcdef]"))
        #expect(try store.load() == nil)
    }

    @Test func aSessionAlreadyRunningIsNotResumedTwiceButGetsItsSeat() async throws {
        let mac = MacSim(sessions: [.alive("aa11aa11", "b1-web-server")], seats: ["aa11aa11": "gentle-otter"])
        let store = try tempParkedStore()
        let parker = mac.parker(store: store)
        _ = await parker.park(await mac.agents(), now: false)
        mac.sim.set { $0.sessions[0].alive = true }

        let failures = await parker.resume()

        #expect(failures.isEmpty)
        #expect(!mac.log.contains { $0.hasPrefix("claude --resume") })
        #expect(mac.log.last?.contains("seat bind") == true)
        #expect(try store.load() == nil)
    }

    @Test func aSessionThatWokeUpMeanwhileHasItsCopyStoppedAndKeepsItsSeat() async throws {
        let mac = MacSim(sessions: [.alive("aa11aa11", "b1-web-server")], seats: ["aa11aa11": "gentle-otter"])
        let store = try tempParkedStore()
        let parker = mac.parker(store: store)
        _ = await parker.park(await mac.agents(), now: false)
        mac.sim.set { $0.wakesBeforeResume = ["aa11aa11"] }

        let failures = await parker.resume()

        #expect(failures.isEmpty)
        let resume = try #require(mac.log.firstIndex { $0.hasPrefix("claude --resume") })
        #expect(mac.log[resume...].filter { $0.hasPrefix("claude stop ") } == ["claude stop c011aa11"])
        #expect(mac.sim.sessions.map(\.alive) == [true, false])
        let binds = mac.log.filter { $0.contains("seat bind") }
        #expect(binds.count == 1 && binds[0].contains("--session aa11aa11-1111-4222-8333-444455556666"))
        #expect(try store.load() == nil)
    }

    @Test func aCopyThatWillNotStopIsAFailureAndTheSessionStaysInTheJournal() async throws {
        let mac = MacSim(sessions: [.alive("aa11aa11", "b1-web-server")], seats: ["aa11aa11": "gentle-otter"])
        let store = try tempParkedStore()
        let parker = mac.parker(store: store)
        _ = await parker.park(await mac.agents(), now: false)
        mac.sim.set {
            $0.wakesBeforeResume = ["aa11aa11"]
            $0.failStop = true
        }

        let failures = await parker.resume()

        let why = try #require(failures["aa11aa11-1111-4222-8333-444455556666"])
        #expect(why.contains("cópia (c011aa11)") && why.contains("não parou"))
        #expect(!mac.log.contains { $0.contains("seat bind") })
        #expect(try store.load()?.sessions.compactMap(\.shortID) == ["aa11aa11"])
    }

    @Test func whatDidNotComeBackStaysInTheJournal() async throws {
        let mac = MacSim(sessions: [.alive("aa11aa11", "b1-a"), .alive("bb22bb22", "b2-b")], seats: ["bb22bb22": "gentle-otter"])
        let store = try tempParkedStore()
        let parker = mac.parker(store: store)
        _ = await parker.park(await mac.agents(), now: false)
        mac.sim.set {
            $0.failResume = ["aa11aa11"]; $0.failBind = true
        }

        let failures = await parker.resume()

        #expect(Set(failures.keys) == ["aa11aa11-1111-4222-8333-444455556666", "bb22bb22-1111-4222-8333-444455556666"])
        #expect(try store.load()?.sessions.compactMap(\.shortID).sorted() == ["aa11aa11", "bb22bb22"])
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
        var config = BackgroundSessionsConfig()
        config.macKiwiPath = fake.path
        let mac = BackgroundSessions(device: .mac, config: config, runner: LimitedRunner())
        let seat = ParkedSeat(channel: "side-project", handle: "gentle-otter", token: "tok-side-project-0123456789abcdef")

        let error = await mac.bindSeat(seat, sessionID: "aa11aa11-1111-4222-8333-444455556666", in: project.path)

        #expect(error == nil, "\(String(describing: error))")
        let args = try String(contentsOf: dir.appending(path: "args"), encoding: .utf8)
        #expect(args == "-c\nside-project\n--as\ngentle-otter\nseat\nbind\n--harness\nclaude\n--session\naa11aa11-1111-4222-8333-444455556666\n")
        #expect(try String(contentsOf: dir.appending(path: "token"), encoding: .utf8) == "tok-side-project-0123456789abcdef")
        #expect(try String(contentsOf: dir.appending(path: "cwd"), encoding: .utf8).hasSuffix("/\(dir.lastPathComponent)/side project\n"))

        let list = await mac.run(.kiwi, ["seat", "list", "--json"], in: nil, timeout: .seconds(10))
        #expect(list.succeeded)
        #expect(try String(contentsOf: dir.appending(path: "token"), encoding: .utf8) == "unset")

        config.macKiwiPath = dir.appending(path: "nao-existe").path
        let missing = await BackgroundSessions(device: .mac, config: config, runner: LimitedRunner()).seats()
        #expect(missing == .failure(.claudeMissing))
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

        let result = await mac.parker(store: store).park(groups.agents + groups.inTerminal, now: true)

        #expect(result["mac-bg:bb22bb22"] == .parked)
        guard case .leftRunning? = result["mac-term:aa11aa11"] else {
            Issue.record("a sessão do terminal não podia ser estacionada: \(result)")
            return
        }
        #expect(!mac.log.contains("claude stop aa11aa11"))
        #expect(try store.load()?.sessions.compactMap(\.shortID) == ["bb22bb22"])
    }

    @Test func theCardCountsTheSessionsLeftOpenInATerminal() {
        #expect(MacParker.leftOpenNote(0) == nil)
        #expect(MacParker.leftOpenNote(1) == "1 sessão aberta num terminal ficou ligada.")
        #expect(MacParker.leftOpenNote(3) == "3 sessões abertas num terminal ficaram ligadas.")
    }
}
