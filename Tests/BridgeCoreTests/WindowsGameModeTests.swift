import Foundation
import Synchronization
import TestSupport
import Testing
@testable import BridgeCore

struct SimSession: Sendable {
    var shortID: String
    var name: String
    var cwd: String
    var kind = "background"
    var state = "done"
    var alive = true
    var busyPolls = 0
    var worktree: String?
    var flags: [String]? = ["--name", "x", "--model", "haiku"]
    var last: LastMoment?

    struct Saved: Encodable {
        var respawnFlags: [String]?
        var worktreePath: String?
        var state: String?
        var tempo: String?
        var needs: String?
    }

    var state64: String {
        let saved = Saved(respawnFlags: flags, worktreePath: worktree, state: last?.state, tempo: last?.tempo, needs: last?.needs)
        return ((try? JSONEncoder().encode(saved)) ?? Data()).base64EncodedString()
    }

    static func fallen(_ id: String, _ name: String, _ last: LastMoment?) -> SimSession {
        SimSession(shortID: id, name: name, cwd: #"C:\Users\dev\code\\#(name)"#, state: "failed", alive: false, last: last)
    }

    var sessionID: String { "\(shortID)-1111-4222-8333-444455556666" }

    static func alive(_ id: String, _ name: String, busy: Bool = false, busyPolls: Int = 0) -> SimSession {
        SimSession(shortID: id, name: name, cwd: #"C:\Users\dev\code\\#(name)"#, state: busy ? "working" : "done", busyPolls: busy ? Int.max : busyPolls)
    }

    static func asleep(_ id: String, _ name: String) -> SimSession {
        SimSession(shortID: id, name: name, cwd: #"C:\Users\dev\code\\#(name)"#, alive: false)
    }

    var json: String {
        var fields = [
            "\"id\":\"\(shortID)\"", "\"cwd\":\(Self.quote(cwd))", "\"kind\":\"\(kind)\"", "\"startedAt\":1797261269617",
            "\"sessionId\":\"\(sessionID)\"", "\"name\":\"\(name)\"", "\"state\":\"\(state)\"",
        ]
        if alive { fields += ["\"pid\":4242", "\"status\":\"\(busyPolls > 0 ? "busy" : "idle")\""] }
        return "{" + fields.joined(separator: ",") + "}"
    }

    static func quote(_ text: String) -> String {
        String(decoding: (try? JSONEncoder().encode(text)) ?? Data(), as: UTF8.self)
    }
}

final class WindowsSim: CommandRunner {
    struct State {
        var sessions: [SimSession]
        var log: [String] = []
        var kiwi = CommandResult(exitCode: 0)
        var failResume: Set<String> = []
        var fallsAfterResume: Set<String> = []
        var wakesBeforeResume: Set<String> = []
        var failBind = false
        var failDaemonStop = false
        var listFails = false
        var failStop = false
        var refuseRm = false
        var failRelease = false
        var kiwiSeesRunning = true
        var forgotten: [SimSession] = []
        var statesFail = false
        var wakes = Waker.nobody
        var claudeCalls = 0
        var listFailsAfterStop = false
        var lists = 0
        var failedLists = 0..<0
        var onList: [Int: SimSession] = [:]
    }

    enum Waker: Sendable, Equatable {
        case nobody
        case once(after: Int)
        case always
    }

    struct Job: Decodable {
        var exe: String
        var cmdline: String
        var dir: String?
        var token: String?
    }

    let state: Mutex<State>
    let onHold: (@Sendable () async -> Void)?

    init(sessions: [SimSession], onHold: (@Sendable () async -> Void)? = nil) {
        state = Mutex(State(sessions: sessions))
        self.onHold = onHold
    }

    var log: [String] { state.withLock { $0.log } }
    var sessions: [SimSession] { state.withLock { $0.sessions } }

    func set(_ change: (inout State) -> Void) { state.withLock { change(&$0) } }

    func bridge(store: ParkedSessionsStore?, _ tweak: (inout BridgeConfig) -> Void = { _ in }) -> WindowsBridge {
        var config = BridgeConfig()
        config.historyStore = nil
        config.parkedStore = store
        config.turnPollInterval = .milliseconds(5)
        config.turnWaitTimeout = .seconds(5)
        config.waitClock = .stepped
        config.settlesWithin = .zero
        tweak(&config)
        return WindowsBridge(config: config, runner: self)
    }

    func run(
        _ executable: String, _ arguments: [String], stdin: Data?, timeout: Duration, onLine: (@Sendable (String) -> Void)?
    ) async -> CommandResult {
        let command = arguments.last ?? ""
        if command == "exit" { return CommandResult(exitCode: 0) }
        if command == KeptOptions.windowsCommand, let stdin,
            let ids = Data(base64Encoded: String(decoding: stdin, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines))
        {
            if state.withLock(\.statesFail) { return CommandResult(exitCode: 1, stderr: "powershell broke") }
            let asked = String(decoding: ids, as: UTF8.self).split(separator: ",").map(String.init)
            let lines = sessions.filter { asked.contains($0.shortID) }.map { "\(KeptOptions.prefix)\($0.shortID) \($0.state64)\n" }
            return CommandResult(exitCode: 0, stdout: lines.joined())
        }
        guard command == BackgroundSessions.windowsCommand,
            let line = stdin.map({ String(decoding: $0, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines) }),
            let data = Data(base64Encoded: line), let job = try? JSONDecoder().decode(Job.self, from: data)
        else { return windowsOn }
        let argv = windowsArgv(job.cmdline)
        if job.exe == "kiwi", argv.last == "hold", let onHold { await onHold() }
        return state.withLock { s in
            s.log.append(([job.exe] + argv).joined(separator: " ") + (job.token.map { " [token \($0)]" } ?? ""))
            return answer(job, argv, &s)
        }
    }

    func answer(_ job: Job, _ argv: [String], _ s: inout State) -> CommandResult {
        if job.exe == "kiwi" {
            if s.kiwi != CommandResult(exitCode: 0) { return s.kiwi }
            if argv.contains("bind") { return s.failBind ? CommandResult(exitCode: 1, stderr: "bind refused") : CommandResult(exitCode: 0) }
            return CommandResult(exitCode: 2, stderr: "unexpected kiwi \(argv)")
        }
        let answered = claude(argv, &s)
        s.claudeCalls += 1
        if s.wakes == .always || s.wakes == .once(after: s.claudeCalls) {
            for i in s.sessions.indices { s.sessions[i].alive = true }
        }
        return answered
    }

    private func claude(_ argv: [String], _ s: inout State) -> CommandResult {
        switch argv.first {
        case "agents":
            s.lists += 1
            if let late = s.onList[s.lists] { s.sessions.removeAll { $0.shortID == late.shortID }; s.sessions.append(late) }
            if s.listFails || s.failedLists.contains(s.lists) || (s.listFailsAfterStop && !s.sessions.contains(where: \.alive)) {
                return CommandResult(exitCode: 1, stderr: "supervisor did not respond")
            }
            let out = "[" + s.sessions.map(\.json).joined(separator: ",") + "]"
            for i in s.sessions.indices where s.sessions[i].busyPolls > 0 && s.sessions[i].busyPolls != Int.max {
                s.sessions[i].busyPolls -= 1
            }
            return CommandResult(exitCode: 0, stdout: out)
        case "stop":
            if s.failStop { return CommandResult(exitCode: 1, stderr: "stop refused") }
            guard let i = s.sessions.firstIndex(where: { $0.shortID == argv[1] }) else { return CommandResult(exitCode: 1, stderr: "no session") }
            s.sessions[i].alive = false
            return CommandResult(exitCode: 0)
        case "rm":
            if s.refuseRm { return CommandResult(exitCode: 1, stderr: "worktree has unpushed commits") }
            s.forgotten += s.sessions.filter { $0.shortID == argv[1] }
            s.sessions.removeAll { $0.shortID == argv[1] }
            for i in s.forgotten.indices { s.forgotten[i].alive = false }
            return CommandResult(exitCode: 0)
        case "daemon":
            return s.failDaemonStop ? CommandResult(exitCode: 1, stderr: "daemon stuck") : CommandResult(exitCode: 0)
        case "--resume":
            let wasForgotten = s.forgotten.contains { $0.sessionID == argv[1] }
            s.sessions += s.forgotten.filter { $0.sessionID == argv[1] }
            s.forgotten.removeAll { $0.sessionID == argv[1] }
            guard let i = s.sessions.firstIndex(where: { $0.sessionID == argv[1] }) else { return CommandResult(exitCode: 1, stderr: "no conversation") }
            if s.failResume.contains(s.sessions[i].shortID) { return CommandResult(exitCode: 1, stderr: "resume failed") }
            if s.wakesBeforeResume.contains(s.sessions[i].shortID) { s.sessions[i].alive = true }
            let original = s.sessions[i]
            if original.alive || (argv.count > 4 && !wasForgotten) {
                let copy = SimSession.alive("c0" + original.shortID.dropFirst(2), original.name)
                s.sessions.append(copy)
                let why = original.alive ? "is already running in the background, so this" : "keeps its own saved options, so the flags you passed"
                return CommandResult(
                    exitCode: 0,
                    stdout: "note: session \(original.shortID) \(why) started a copy as \(copy.shortID).\nbackgrounded · \(copy.shortID) · \(copy.name)\n")
            }
            s.sessions[i].alive = !s.fallsAfterResume.contains(original.shortID)
            if s.sessions[i].alive, original.state == "failed" { s.sessions[i].state = "working" }
            s.sessions[i].busyPolls = 0
            return CommandResult(
                exitCode: 0,
                stdout: "note: woke session \(original.shortID) with its saved options (--name).\nbackgrounded · \(original.shortID) · \(original.name)\n")
        default:
            return CommandResult(exitCode: 2, stderr: "unexpected claude \(argv)")
        }
    }
}

func tempParkedStore() throws -> ParkedSessionsStore {
    let dir = FileManager.default.temporaryDirectory.appending(path: "kb-parked-\(UUID().uuidString)")
    return ParkedSessionsStore(url: dir.appending(path: "windows-parked.json"))
}

func position(_ log: [String], _ prefix: String) -> Int {
    log.firstIndex { $0.hasPrefix(prefix) } ?? Int.max
}

@Suite struct GameModeTests {
    let b1 = SimSession.alive("aa11bb22", "side-project-b1", busyPolls: 2)
    let rev = SimSession.alive("cc33dd44", "side-project-rev")
    let sleepy = SimSession.asleep("ee55ff66", "web-server-b2")

    @Test func parksEverythingAndFreesTheWindows() async throws {
        var terminal = SimSession.alive("99887766", "terminal")
        terminal.kind = "interactive"
        var failed = SimSession.asleep("12121212", "broken")
        failed.state = "failed"
        let sim = WindowsSim(sessions: [b1, rev, sleepy, terminal, failed])
        let store = try tempParkedStore()
        let events = await collect(sim.bridge(store: store).switchMode(to: .game(now: false)))

        #expect(events.first == .plan([.reachWindows, .listSessions, .waitTurns, .stopSessions, .stopSupervisor]))
        let states = finalStates(events)
        #expect(states[.listSessions] == .done("2 rodando, 1 dormindo"))
        #expect(states[.waitTurns] == .done(nil))
        #expect(states[.stopSessions] == .done("3 parados"))
        #expect(states[.stopSupervisor] == .done(nil))
        guard case .finished(true, let message)? = events.last else { Issue.record("should finish ok"); return }
        #expect(message.hasPrefix("O Windows está livre · 3 agente(s) guardados"))
        #expect(events.contains(.output(.waitTurns, "ainda trabalhando: side-project-b1")))

        let parked = try #require(try store.load())
        #expect(parked.sessions.map(\.name) == ["side-project-b1", "side-project-rev", "web-server-b2"])
        #expect(parked.sessions.allSatisfy { $0.seat == nil && $0.options == ["--model", "haiku"] })
        #expect(try FileManager.default.attributesOfItem(atPath: store.url.path)[.posixPermissions] as? Int == 0o600)
        #expect(sim.sessions.filter(\.alive).map(\.name) == ["terminal"])

        let log = sim.log
        #expect(log.last == "claude daemon stop --any")
        #expect(["aa11bb22", "cc33dd44", "ee55ff66"].allSatisfy { log.contains("claude rm \($0)") })
        #expect(!log.contains { $0.hasPrefix("kiwi") })
        #expect(!log.contains("claude stop 99887766") && !log.contains("claude stop 12121212"))
        #expect(store.exists)
    }

    @Test(arguments: [(["--model", "opus"], ["--model", "opus"]), (["--add-dir", "/x"], nil), (nil, nil)] as [([String]?, [String]?)])
    func freeingAgainReadsTheOptionsOfWhoIsBackOnTheList(flags: [String]?, kept: [String]?) async throws {
        let store = try tempParkedStore()
        var agent = SimSession.alive("aa11bb22", "side-project-b1")
        agent.flags = flags
        let seat = ParkedSeat(channel: "side-project", handle: "b1", token: "tok-b1-0123456789abcdef")
        try store.save(
            ParkedSessions(sessions: [
                ParkedSession(sessionID: agent.sessionID, shortID: "old", name: "old", cwd: agent.cwd, seat: seat, options: ["--model", "haiku"])
            ]))
        let sim = WindowsSim(sessions: [agent])
        _ = await collect(sim.bridge(store: store).switchMode(to: .game(now: true)))
        let parked = try #require(try store.load()).sessions
        #expect(
            parked == [
                ParkedSession(sessionID: agent.sessionID, shortID: "aa11bb22", name: agent.name, cwd: agent.cwd, seat: seat, options: kept, left: .going)
            ])
        #expect(sim.log.contains("claude rm aa11bb22") == (kept != nil))
    }

    @Test func nobodyIsAwakeAfterFreeingWheneverAnotherProgramWakesThem() async throws {
        let quiet = WindowsSim(sessions: [rev, sleepy])
        _ = await collect(quiet.bridge(store: try tempParkedStore()).switchMode(to: .game(now: true)))
        for call in 1...quiet.state.withLock(\.claudeCalls) {
            let sim = WindowsSim(sessions: [rev, sleepy])
            sim.set { $0.wakes = .once(after: call) }
            let store = try tempParkedStore()
            let events = await collect(sim.bridge(store: store).switchMode(to: .game(now: true)))
            guard case .finished(true, _)? = events.last else {
                Issue.record("acordou depois da chamada \(call): \(events)")
                continue
            }
            #expect(sim.sessions.filter(\.alive).isEmpty, "chamada \(call)")
            _ = await collect(sim.bridge(store: store).switchMode(to: .code))
            #expect(sim.sessions.filter(\.alive).count == 2, "chamada \(call)")
        }
    }

    @Test func whoeverStaysListedIsStoppedAgainWhenAnotherProgramWakesThem() async throws {
        var odd = rev
        odd.flags = ["--add-dir", "/x"]
        let quiet = WindowsSim(sessions: [odd])
        _ = await collect(quiet.bridge(store: try tempParkedStore()).switchMode(to: .game(now: true)))
        let stop = try #require(quiet.log.firstIndex(of: "claude stop cc33dd44")) + 1
        let sim = WindowsSim(sessions: [odd])
        sim.set { $0.wakes = .once(after: stop) }
        let events = await collect(sim.bridge(store: try tempParkedStore()).switchMode(to: .game(now: true)))
        guard case .finished(true, _)? = events.last else { Issue.record("devia ter parado de novo: \(events)"); return }
        #expect(sim.log.filter { $0 == "claude stop cc33dd44" }.count == 2)
        #expect(sim.sessions.filter(\.alive).isEmpty)
    }

    @Test func aWindowsWhereSomeoneKeepsWakingIsNotCalledFree() async throws {
        let sim = WindowsSim(sessions: [rev, sleepy])
        sim.set {
            $0.wakes = .always
            $0.refuseRm = true
        }
        let store = try tempParkedStore()
        let events = await collect(sim.bridge(store: store).switchMode(to: .game(now: true)))
        let message = "O Windows não ficou livre: outro programa voltou a ligar side-project-rev, web-server-b2"
        #expect(events.last == .finished(ok: false, message: message))
        #expect(try store.load()?.sessions.count == 2)
    }

    @Test func whoeverHasUnknownOptionsOrAWorktreeStaysListedAndIsNamed() async throws {
        var odd = rev
        odd.flags = ["--add-dir", "/x"]
        var inWorktree = sleepy
        inWorktree.cwd = #"C:\Users\dev\code\app\.claude\worktrees\b2"#
        var silent = b1
        silent.flags = nil
        let sim = WindowsSim(sessions: [odd, inWorktree, silent])
        let events = await collect(sim.bridge(store: try tempParkedStore()).switchMode(to: .game(now: true)))
        #expect(!sim.log.contains { $0.hasPrefix("claude rm") })
        #expect(
            finalStates(events)[.stopSessions]
                == .warning("side-project-rev, web-server-b2, side-project-b1 na lista do Claude: outro programa ainda pode acordar"))
        guard case .finished(true, _)? = events.last else { Issue.record("parou todos: \(events)"); return }
    }

    @Test func aListThatDiesAfterTheStopIsNotReadAsEveryoneAsleep() async throws {
        let sim = WindowsSim(sessions: [rev])
        sim.set { $0.listFailsAfterStop = true }
        let store = try tempParkedStore()
        let events = await collect(sim.bridge(store: store).switchMode(to: .game(now: true)))
        guard case .finished(false, let why)? = events.last else { Issue.record("não pode dizer livre: \(events)"); return }
        #expect(why.hasPrefix("Parei os agentes, mas não consegui conferir"))
        #expect(try store.load()?.sessions.count == 1)
    }

    @Test func journalComesBeforeAnyStop() async throws {
        let sim = WindowsSim(sessions: [rev])
        sim.set { $0.failDaemonStop = true }
        let store = try tempParkedStore()
        let events = await collect(sim.bridge(store: store).switchMode(to: .game(now: true)))
        #expect(finalStates(events)[.stopSupervisor] == .failed("Desligar os agentes saiu com erro 1: daemon stuck"))
        #expect(events.last == .finished(ok: false, message: "Desligar os agentes saiu com erro 1: daemon stuck"))
        #expect(try store.load()?.sessions.map(\.name) == ["side-project-rev"])
    }

    @Test func cancelBeforeTheStopKeepsTheEarlierJournal() async throws {
        let store = try tempParkedStore()
        let old = ParkedSession(sessionID: "old-session", name: "web-server-b2", cwd: sleepy.cwd)
        try store.save(ParkedSessions(sessions: [old]))
        let sim = WindowsSim(sessions: [SimSession.alive("aa11bb22", "side-project-b1", busy: true)])
        let run = ModeRun(bridge: sim.bridge(store: store) { $0.waitClock = .stopped }, emit: { _ in })
        let task = Task { await run.toGame(.wait) }
        while !sim.log.contains("claude agents --json --all") { await Task.yield() }
        task.cancel()
        #expect(await task.value == (false, "Cancelado: nenhum agente foi parado"))
        #expect(try store.load()?.sessions == [old])
        #expect(!sim.log.contains { $0.hasPrefix("kiwi") || $0.hasPrefix("claude stop") })
    }

    @Test func anOldJournalThatWasOpenBecomesPrivate() throws {
        let store = try tempParkedStore()
        let manager = FileManager.default
        defer { try? manager.removeItem(at: store.url.deletingLastPathComponent()) }
        try manager.createDirectory(at: store.url.deletingLastPathComponent(), withIntermediateDirectories: true)
        #expect(manager.createFile(atPath: store.url.path, contents: Data("{}".utf8), attributes: [.posixPermissions: 0o644]))
        try store.save(ParkedSessions(sessions: []))
        #expect(try manager.attributesOfItem(atPath: store.url.path)[.posixPermissions] as? Int == 0o600)
    }

    @Test func journalFolderIsPrivateEvenIfItExisted() throws {
        let store = try tempParkedStore()
        let dir = store.url.deletingLastPathComponent()
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o755])
        try store.save(ParkedSessions(sessions: []))
        #expect(try FileManager.default.attributesOfItem(atPath: dir.path)[.posixPermissions] as? Int == 0o700)
        #expect(ParkedSessionsStore.defaultURL.path.hasSuffix("KiwiBridge/game-mode/windows-parked.json"))
    }

    @Test func nowSkipsTheWait() async throws {
        let sim = WindowsSim(sessions: [SimSession.alive("aa11bb22", "side-project-b1", busy: true)])
        let events = await collect(sim.bridge(store: try tempParkedStore()).switchMode(to: .game(now: true)))
        #expect(finalStates(events)[.waitTurns] == .skipped("Desligando agora, sem esperar"))
        #expect(sim.log.prefix(2) == ["claude agents --json --all", "claude stop aa11bb22"])
    }

    @Test func theTurnWaitCountsTheClockNotTheRunnerSpeed() async throws {
        let sim = WindowsSim(sessions: [SimSession.alive("aa11bb22", "side-project-b1", busy: true)])
        let time = SteppedClock()
        let b = sim.bridge(store: try tempParkedStore()) {
            $0.turnWaitTimeout = .seconds(180)
            $0.turnPollInterval = .seconds(5)
            $0.waitClock = time.clock
        }
        let events = await collect(b.switchMode(to: .game(now: false)))
        #expect(finalStates(events)[.waitTurns] == .skipped("Ninguém foi parado"))
        #expect(time.passed == .seconds(180))
        #expect(time.slept == 36)
        #expect(events.filter { $0 == .output(.waitTurns, "ainda trabalhando: side-project-b1") }.count == 36)
    }

    @Test func theTurnWaitInMinutesFollowsTheConfig() {
        var config = BridgeConfig()
        #expect(config.turnWaitMinutes == 3)
        config.turnWaitTimeout = .seconds(300)
        #expect(config.turnWaitMinutes == 5)
    }

    @Test func gameModeHasNoWarningStep() {
        #expect(ModeStep.plan(for: .game(now: false)).map(\.title).allSatisfy { !$0.contains("Avisar") })
        #expect(ModeStep.plan(for: .game(now: true)) == ModeStep.plan(for: .game(now: false)))
    }

    @Test func anAgentThatNeverGotAMessageIsParkedAndComesBack() async throws {
        var empty = SimSession.alive("dd77ee88", "vazio")
        empty.state = "blocked"
        empty.last = LastMoment(state: "working", tempo: "blocked", needs: BackgroundSessions.firstNeed)
        let sim = WindowsSim(sessions: [empty])
        let store = try tempParkedStore()
        _ = await collect(sim.bridge(store: store).switchMode(to: .game(now: false)))
        #expect(try store.load()?.sessions.map(\.left) == [.new])
        #expect(sim.sessions.filter(\.alive).isEmpty)
        let events = await collect(sim.bridge(store: store).switchMode(to: .code))
        #expect(finalStates(events)[.resumeSessions] == .done("1 de 1"))
        #expect(sim.sessions.filter(\.alive).count == 1 && !store.exists)
    }

    @Test func nothingOpenStillParksAnEmptyJournal() async throws {
        let sim = WindowsSim(sessions: [])
        let store = try tempParkedStore()
        let events = await collect(sim.bridge(store: store).switchMode(to: .game(now: false)))
        let states = finalStates(events)
        #expect(states[.waitTurns] == .skipped("Nenhum agente rodando"))
        #expect(states[.stopSessions] == .skipped("Nenhum agente aberto"))
        #expect(try store.load()?.sessions == [])
        #expect(sim.log == ["claude agents --json --all", "claude daemon stop --any"])
    }

    @Test func listFailureStopsNothing() async throws {
        let sim = WindowsSim(sessions: [rev])
        sim.set { $0.listFails = true }
        let store = try tempParkedStore()
        let events = await collect(sim.bridge(store: store).switchMode(to: .game(now: false)))
        #expect(finalStates(events)[.listSessions] == .failed("A lista de agentes saiu com erro 1: supervisor did not respond"))
        #expect(sim.log == ["claude agents --json --all"])
        #expect(!store.exists)
    }

    @Test func noStoreRefuses() async {
        let sim = WindowsSim(sessions: [rev])
        let events = await collect(sim.bridge(store: nil).switchMode(to: .game(now: false)))
        #expect(events.last == .finished(ok: false, message: "Esta Bridge não tem onde guardar os agentes estacionados"))
        #expect(sim.log.isEmpty)
    }

    @Test func secondGameKeepsTheFirstJournal() async throws {
        let store = try tempParkedStore()
        try store.save(
            ParkedSessions(sessions: [
                ParkedSession(
                    sessionID: sleepy.sessionID, name: "web-server-b2", cwd: sleepy.cwd,
                    seat: ParkedSeat(channel: "x", handle: "b2", token: "tok-old-0123456789abcdef"))
            ]))
        let sim = WindowsSim(sessions: [sleepy, rev])
        _ = await collect(sim.bridge(store: store).switchMode(to: .game(now: true)))
        let parked = try #require(try store.load())
        #expect(parked.sessions.map(\.name) == ["web-server-b2", "side-project-rev"])
        #expect(parked.sessions[0].seat?.token == "tok-old-0123456789abcdef")
        #expect(!sim.log.contains { $0.contains("--as b2 seat hold") })
    }
}

@Suite struct BackToCodeTests {
    func parkedSim() throws -> (WindowsSim, ParkedSessionsStore) {
        let b1 = SimSession.asleep("aa11bb22", "side-project-b1")
        let sleepy = SimSession.asleep("ee55ff66", "web-server-b2")
        let store = try tempParkedStore()
        try store.save(
            ParkedSessions(sessions: [
                ParkedSession(
                    sessionID: b1.sessionID, shortID: b1.shortID, name: b1.name, cwd: b1.cwd,
                    seat: ParkedSeat(channel: "side-project", handle: "b1", token: "tok-b1-0123456789abcdef"), left: .going),
                ParkedSession(sessionID: sleepy.sessionID, shortID: sleepy.shortID, name: sleepy.name, cwd: sleepy.cwd, left: .going),
            ]))
        return (WindowsSim(sessions: [b1, sleepy]), store)
    }

    @Test func anOldJournalGivesItsSeatBackOnceAfterResuming() async throws {
        let (sim, store) = try parkedSim()
        let events = await collect(sim.bridge(store: store).switchMode(to: .code))
        #expect(events.first == .plan([.reachWindows, .resumeSessions]))
        let states = finalStates(events)
        #expect(states[.resumeSessions] == .done("2 de 2"))
        #expect(events.last == .finished(ok: true, message: "O Windows voltou ao trabalho: 2 agente(s) retomados"))
        #expect(!store.exists)
        #expect(sim.sessions.filter(\.alive).count == 2)

        let log = sim.log
        let resumeB1 = position(log, "claude --resume aa11bb22-")
        let bind = position(log, "kiwi -c side-project --as b1 seat bind --harness claude --session aa11bb22-1111-4222-8333-444455556666")
        #expect(resumeB1 < bind && bind < Int.max)
        #expect(log[bind].hasSuffix("[token tok-b1-0123456789abcdef]"))
        #expect(log.filter { $0.contains("seat bind") }.count == 1)
    }

    @Test func whoComesBackHearsNothingAboutTheChannel() async throws {
        let (sim, store) = try parkedSim()
        _ = await collect(sim.bridge(store: store).switchMode(to: .code))
        let resumed = sim.log.filter { $0.hasPrefix("claude --resume ") }
        #expect(resumed.count == 2 && resumed.allSatisfy { $0.contains("--bg O Windows voltou ao trabalho. ") })
        #expect(!resumed.contains { $0.contains("assento") || $0.contains("kiwi") || $0.contains("canal") })
    }

    @Test func whoeverTheClaudeForgotComesBackWithItsOptionsOrTheScreenSaysSo() async throws {
        let (sim, store) = try parkedSim()
        var parked = try #require(try store.load())
        parked.sessions[0].options = ["--model", "haiku"]
        try store.save(parked)
        sim.set {
            $0.forgotten = $0.sessions
            $0.sessions = []
        }
        let events = await collect(sim.bridge(store: store).switchMode(to: .code))
        #expect(sim.log.contains { $0.hasPrefix("claude --resume aa11bb22-") && $0.contains("--name side-project-b1 --model haiku") })
        #expect(
            finalStates(events)[.resumeSessions]
                == .warning("web-server-b2 voltou sem as opções dele: confira o modelo e as permissões"))
    }

    @Test func aNameTheResumeWouldRefuseStaysOutAndTheSessionStillComesBack() async throws {
        let (sim, store) = try parkedSim()
        var parked = try #require(try store.load())
        parked.sessions[1].name = "web server!"
        try store.save(parked)

        let events = await collect(sim.bridge(store: store).switchMode(to: .code))

        #expect(finalStates(events)[.resumeSessions] == .done("2 de 2"))
        let odd = try #require(sim.log.first { $0.hasPrefix("claude --resume ee55ff66-") })
        #expect(!odd.contains("--name"))
        #expect(sim.log.contains { $0.hasPrefix("claude --resume aa11bb22-") && $0.contains("--bg O Windows voltou") })
    }

    @Test func aKnownSessionComesBackUnderItsOwnIdWithNoFlags() async throws {
        let (sim, store) = try parkedSim()
        let before = sim.sessions.map(\.shortID)
        let events = await collect(sim.bridge(store: store).switchMode(to: .code))
        #expect(finalStates(events)[.resumeSessions] == .done("2 de 2"))
        #expect(sim.sessions.map(\.shortID) == before)
        let resumes = sim.log.filter { $0.hasPrefix("claude --resume ") }
        #expect(resumes.count == 2 && resumes.allSatisfy { !$0.contains("--name") && !$0.contains("--model") })
        #expect(events.contains(.output(.resumeSessions, "retomado: side-project-b1")))
    }

    @Test func aSessionThatWokeUpMeanwhileHasItsCopyStoppedAndKeepsItsSeat() async throws {
        let (sim, store) = try parkedSim()
        sim.set { $0.wakesBeforeResume = ["aa11bb22"] }
        let events = await collect(sim.bridge(store: store).switchMode(to: .code))
        #expect(finalStates(events)[.resumeSessions] == .done("2 de 2"))
        #expect(events.contains(.output(.resumeSessions, "já estava rodando: side-project-b1")))
        let stops = sim.log.filter { $0.hasPrefix("claude stop ") }
        #expect(stops == ["claude stop c011bb22"])
        #expect(sim.sessions.first { $0.shortID == "c011bb22" }?.alive == false)
        #expect(sim.sessions.first { $0.shortID == "aa11bb22" }?.alive == true)
        let binds = sim.log.filter { $0.contains("seat bind") }
        #expect(binds.count == 1 && binds[0].contains("--session aa11bb22-1111-4222-8333-444455556666"))
        #expect(!store.exists)
    }

    @Test func aCopyThatWillNotStopIsAProblemAndTheSessionStaysInTheJournal() async throws {
        let (sim, store) = try parkedSim()
        sim.set {
            $0.wakesBeforeResume = ["aa11bb22"]
            $0.failStop = true
        }
        let events = await collect(sim.bridge(store: store).switchMode(to: .code))
        guard case .warning(let why)? = finalStates(events)[.resumeSessions] else {
            Issue.record("a cópia de pé tem que aparecer")
            return
        }
        #expect(why.contains("side-project-b1") && why.contains("cópia (c011bb22)") && why.contains("não parou"))
        #expect(!events.contains(.output(.resumeSessions, "já estava rodando: side-project-b1")))
        #expect(!sim.log.contains { $0.contains("seat bind") && $0.contains("aa11bb22") })
        #expect(try store.load()?.sessions.map(\.sessionID) == ["aa11bb22-1111-4222-8333-444455556666"])
    }

    @Test func failedResumeStaysInTheJournal() async throws {
        let (sim, store) = try parkedSim()
        sim.set { $0.failResume = ["ee55ff66"] }
        let events = await collect(sim.bridge(store: store).switchMode(to: .code))
        guard case .warning(let why)? = finalStates(events)[.resumeSessions] else { Issue.record("should warn"); return }
        #expect(why.contains("web-server-b2"))
        #expect(events.last == .finished(ok: false, message: "1 agente(s) não voltaram; ficam guardados pra tentar de novo"))
        #expect(try store.load()?.sessions.map(\.name) == ["web-server-b2"])
    }

    @Test func whoHasNoProcessAfterResumingDidNotComeBack() async throws {
        let (sim, store) = try parkedSim()
        sim.set { $0.fallsAfterResume = ["ee55ff66"] }
        let events = await collect(sim.bridge(store: store) { $0.backWithin = .zero }.switchMode(to: .code))
        guard case .warning(let why)? = finalStates(events)[.resumeSessions] else { Issue.record("should warn"); return }
        #expect(why.contains("web-server-b2") && why.contains("não ficou de pé"))
        #expect(try store.load()?.sessions.map(\.name) == ["web-server-b2"])
    }

    @Test func afterACrashEveryoneComesBackAndOnlyWhoMayHaveAskedNeedsThePerson() async throws {
        let sim = WindowsSim(sessions: crashed)
        let store = try tempParkedStore()
        try store.save(ParkedSessions(sessions: crashed.map { ParkedSession(sessionID: $0.sessionID, name: $0.name, cwd: $0.cwd) }))
        let events = await collect(sim.bridge(store: store).switchMode(to: .code))
        guard case .warning(let why)? = finalStates(events)[.resumeSessions] else { Issue.record("should warn"); return }
        #expect(why.contains("O agente b3 voltou a rodar, mas o Claude Code não repete a pergunta"))
        #expect(why.contains("O agente b4 voltou a rodar. Não deu pra saber se ele tinha uma pergunta"))
        #expect(!why.contains("b1") && !why.contains("b2"))
        #expect(sim.log.filter { $0.hasPrefix("claude --resume") }.map { $0.hasSuffix("--bg") } == [false, false, true, true])
        #expect(sim.sessions.map(\.alive) == [true, true, true, true])
        #expect(try store.load() == nil)
    }

    @Test func whoWasParkedWhileAskingComesBackWithoutAWord() async throws {
        var (works, asks) = (SimSession.alive("aa11aa11", "b1"), SimSession.alive("bb22bb22", "b2"))
        works.last = LastMoment(state: "working", tempo: "idle")
        asks.last = LastMoment(state: "working", tempo: "blocked", needs: "answer: Qual?")
        let sim = WindowsSim(sessions: [works, asks])
        let store = try tempParkedStore()
        _ = await collect(sim.bridge(store: store).switchMode(to: .game(now: true)))
        #expect(try store.load()?.sessions.map(\.left) == [.going, .asking])
        let events = await collect(sim.bridge(store: store).switchMode(to: .code))
        guard case .warning(let why)? = finalStates(events)[.resumeSessions] else { Issue.record("should warn"); return }
        #expect(why.contains("O agente b2 voltou a rodar, mas o Claude Code não repete a pergunta") && !why.contains("b1"))
        let spoken = sim.log.filter { $0.hasPrefix("claude --resume") }.map { $0.contains(ModeRun.resumeOpening) }
        #expect(spoken == [true, false])
    }

    @Test func turningEveryoneBackOnRightAfterTheFallWaitsOnceForAll() async throws {
        let falling = ["ab01ab01", "ab02ab02", "ab03ab03"].map {
            SimSession(shortID: $0, name: $0, cwd: #"C:\Users\dev\code\web"#, state: "blocked", alive: false)
        }
        let sim = WindowsSim(sessions: falling)
        let store = try tempParkedStore()
        try store.save(ParkedSessions(sessions: falling.map { ParkedSession(sessionID: $0.sessionID, name: $0.name, cwd: $0.cwd) }))
        _ = await collect(sim.bridge(store: store) { $0.settlesWithin = .seconds(2) }.switchMode(to: .code))
        let claude = sim.log.filter { $0.hasPrefix("claude ") }
        let resumed = claude.indices.filter { claude[$0].hasPrefix("claude --resume") }
        #expect(resumed.count == 3)
        #expect(try #require(resumed.first) >= 3)
        #expect(try #require(resumed.last) - resumed[0] <= 6)
    }

    @Test func failedBindKeepsTheTokenForLater() async throws {
        let (sim, store) = try parkedSim()
        sim.set { $0.failBind = true }
        _ = await collect(sim.bridge(store: store).switchMode(to: .code))
        #expect(try store.load()?.sessions.map(\.seat?.token) == ["tok-b1-0123456789abcdef"])
    }

    @Test func aliveSessionIsNotResumedAgain() async throws {
        let (sim, store) = try parkedSim()
        sim.set { $0.sessions[0].alive = true }
        let events = await collect(sim.bridge(store: store).switchMode(to: .code))
        #expect(events.contains(.output(.resumeSessions, "já estava rodando: side-project-b1")))
        #expect(!sim.log.contains { $0.hasPrefix("claude --resume aa11bb22-") })
        #expect(sim.log.contains { $0.contains("--as b1 seat bind") })
    }

    @Test func nothingParked() async throws {
        let sim = WindowsSim(sessions: [])
        let events = await collect(sim.bridge(store: try tempParkedStore()).switchMode(to: .code))
        #expect(finalStates(events)[.resumeSessions] == .skipped("Nenhum agente estava estacionado"))
        #expect(events.last == .finished(ok: true, message: "O Windows voltou ao trabalho"))
    }

    @Test func unreadableJournalResumesNothing() async throws {
        let store = try tempParkedStore()
        try FileManager.default.createDirectory(at: store.url.deletingLastPathComponent(), withIntermediateDirectories: true)
        try Data("nope".utf8).write(to: store.url)
        let sim = WindowsSim(sessions: [])
        let events = await collect(sim.bridge(store: store).switchMode(to: .code))
        guard case .failed(let why)? = finalStates(events)[.resumeSessions] else { Issue.record("should fail"); return }
        #expect(why.hasPrefix("Não consegui ler o diário de quem está estacionado"))
        #expect(sim.log.isEmpty)
        #expect(store.exists)
    }
}

let crashed: [SimSession] = [
    .fallen("aa11aa11", "b1", LastMoment(state: "working", tempo: "active")),
    .fallen("bb22bb22", "b2", LastMoment(state: "working", tempo: "active")),
    .fallen("cc33cc33", "b3", LastMoment(state: "working", tempo: "blocked", needs: "approve Read: a.txt")),
    .fallen("dd44dd44", "b4", nil),
]
