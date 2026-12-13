import Foundation

// "Desligar tudo" on the Mac (T1062, spec #689 item 10): parks every Claude Code agent of this Mac at a
// safe point and brings them back later with `--resume`, like `win down`/`win up` do in the WSL.
//
// - The safe point is Claude Code's own `idle` (in `~/.claude/sessions/<pid>.json`). A busy agent gets a
//   one-line warning in its Rex tab, and the Bridge waits for it to go idle.
// - An agent whose conversation can't be found is never stopped: it couldn't come back.
// - The snapshot (`parked.json`, 600) is written before the agent stops, and the entry is dropped
//   again if it doesn't stop, so there are never two copies of one conversation.

/// What Claude Code writes about a running session in `~/.claude/sessions/<pid>.json`. Not a public
/// format: anything missing just means "don't know".
public struct ClaudeSessionInfo: Sendable, Equatable, Decodable {
    public var pid: Int?
    public var sessionId: String?
    public var cwd: String?
    /// `busy` or `idle`.
    public var status: String?
    public var name: String?

    public init(pid: Int? = nil, sessionId: String? = nil, cwd: String? = nil, status: String? = nil, name: String? = nil) {
        self.pid = pid
        self.sessionId = sessionId
        self.cwd = cwd
        self.status = status
        self.name = name
    }

    public var isIdle: Bool { status == "idle" }

    public static var defaultFolder: URL {
        FileManager.default.homeDirectoryForCurrentUser.appending(path: ".claude/sessions")
    }

    /// The record of this process, if it is about this process.
    public static func read(pid: Int, in folder: URL = defaultFolder) -> ClaudeSessionInfo? {
        guard let data = try? Data(contentsOf: folder.appending(path: "\(pid).json")),
            let info = try? JSONDecoder().decode(ClaudeSessionInfo.self, from: data),
            info.pid == nil || info.pid == pid
        else { return nil }
        return info
    }

    /// Every record in the folder, by pid. Records of processes that ended may be among them.
    public static func all(in folder: URL = defaultFolder) -> [Int: ClaudeSessionInfo] {
        let names = (try? FileManager.default.contentsOfDirectory(atPath: folder.path)) ?? []
        var out: [Int: ClaudeSessionInfo] = [:]
        for name in names where name.hasSuffix(".json") {
            guard let pid = Int(name.dropLast(5)), let info = read(pid: pid, in: folder) else { continue }
            out[pid] = info
        }
        return out
    }
}

/// One agent in the Mac's snapshot.
public struct ParkedAgent: Sendable, Equatable, Codable, Identifiable {
    /// Claude Code's session, the one `--resume` takes.
    public var claudeSessionID: String
    public var folder: String
    /// The Rex session's name, to go back to the same one.
    public var rexSession: String?
    public var tab: String?
    /// The preset it was started with, when the Bridge started it.
    public var presetID: String?
    /// Claude Code's name for the conversation, for the screen.
    public var name: String?
    public var parkedAt: Date

    public var id: String { claudeSessionID }

    public init(
        claudeSessionID: String, folder: String, rexSession: String? = nil, tab: String? = nil,
        presetID: String? = nil, name: String? = nil, parkedAt: Date = Date()
    ) {
        self.claudeSessionID = claudeSessionID
        self.folder = folder
        self.rexSession = rexSession
        self.tab = tab
        self.presetID = presetID
        self.name = name
        self.parkedAt = parkedAt
    }
}

/// `parked.json` in Application Support, readable only by you (it names sessions and folders).
public struct ParkedStore: Sendable {
    public let url: URL

    public init(url: URL = ParkedStore.defaultURL) { self.url = url }

    public static var defaultURL: URL {
        URL.applicationSupportDirectory.appending(path: "KiwiBridge/parked.json")
    }

    public struct LoadError: Error, Equatable, CustomStringConvertible {
        public var why: String
        public var description: String { "Não consegui ler os agentes estacionados do Mac (\(why))." }
    }

    public func load() throws(LoadError) -> [ParkedAgent] {
        guard FileManager.default.fileExists(atPath: url.path) else { return [] }
        do {
            let decoder = JSONDecoder()
            decoder.dateDecodingStrategy = .iso8601
            return try decoder.decode([ParkedAgent].self, from: Data(contentsOf: url))
        } catch {
            throw LoadError(why: error.localizedDescription)
        }
    }

    public func save(_ agents: [ParkedAgent]) throws {
        let fm = FileManager.default
        try fm.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        encoder.dateEncodingStrategy = .iso8601
        let data = try encoder.encode(agents)
        // Created 600 from the start, so the content is never readable by others, not even for a moment.
        let tmp = url.deletingLastPathComponent().appending(path: ".parked-\(UUID().uuidString).json")
        guard fm.createFile(atPath: tmp.path, contents: data, attributes: [.posixPermissions: 0o600]) else {
            throw CocoaError(.fileWriteUnknown)
        }
        do {
            _ = try fm.replaceItemAt(url, withItemAt: tmp)
        } catch {
            try? fm.removeItem(at: tmp)
            throw error
        }
        try fm.setAttributes([.posixPermissions: 0o600], ofItemAtPath: url.path)
    }

    /// Adds or replaces one (by session).
    public func upsert(_ agent: ParkedAgent) throws {
        var all = (try? load()) ?? []
        all.removeAll { $0.claudeSessionID == agent.claudeSessionID }
        all.append(agent)
        try save(all)
    }

    public func remove(sessionIDs: Set<String>) throws {
        guard !sessionIDs.isEmpty else { return }
        let all = try load()
        try save(all.filter { !sessionIDs.contains($0.claudeSessionID) })
    }
}

// MARK: - Parking

/// How one agent ended up.
public enum ParkOutcome: Sendable, Equatable {
    /// Stopped, and in the snapshot.
    case parked
    /// Still running: the reason, in Portuguese.
    case leftRunning(String)
}

public enum ParkEvent: Sendable, Equatable {
    /// The agents found, before anything changes.
    case found([Agent])
    /// It was busy: warned in its tab, the Bridge is waiting for it to stop.
    case waiting(Agent)
    case stopping(Agent)
    case done(Agent, ParkOutcome)
}

public struct MacParker: Sendable {
    public var rexPath: String?
    public var sessionsFolder: URL
    public var store: ParkedStore
    public var launched: LaunchedAgentsStore
    /// How long a busy agent gets to finish before it's left running.
    public var waitLimit: Duration
    public var pollEvery: Duration
    /// How long a stopped `claude` gets to exit.
    public var exitLimit: Duration
    let runner: any CommandRunner

    public init(
        rexPath: String? = BridgeConfig.findRex(),
        sessionsFolder: URL = ClaudeSessionInfo.defaultFolder,
        store: ParkedStore = ParkedStore(),
        launched: LaunchedAgentsStore = LaunchedAgentsStore(),
        waitLimit: Duration = .seconds(180),
        pollEvery: Duration = .seconds(2),
        exitLimit: Duration = .seconds(15),
        runner: any CommandRunner = ProcessRunner()
    ) {
        self.rexPath = rexPath
        self.sessionsFolder = sessionsFolder
        self.store = store
        self.launched = launched
        self.waitLimit = waitLimit
        self.pollEvery = pollEvery
        self.exitLimit = exitLimit
        self.runner = runner
    }

    /// The line a busy agent gets in its tab. One line, short (#1075).
    public static let warning = "[Kiwi Bridge] Desligar tudo: termine o passo atual, salve o checkpoint e pare. Você volta depois com --resume."

    /// Parks every agent in `agents` (the Mac's list). `now`: no warning, no waiting, busy ones stop too.
    public func park(_ agents: [Agent], now: Bool, onEvent: @Sendable (ParkEvent) -> Void = { _ in }) async -> [String: ParkOutcome] {
        onEvent(.found(agents))
        let presets = launched.load()
        var outcomes: [String: ParkOutcome] = [:]

        // Warn every busy one first, so they all finish in parallel; then stop each one when it's idle.
        var pending: [(Agent, ClaudeSessionInfo)] = []
        for agent in agents {
            guard let info = ClaudeSessionInfo.read(pid: agent.pid, in: sessionsFolder),
                let sid = info.sessionId, !sid.isEmpty
            else {
                let outcome = ParkOutcome.leftRunning("Não achei a conversa dele, então não daria pra retomar. Ficou ligado.")
                outcomes[agent.block] = outcome
                onEvent(.done(agent, outcome))
                continue
            }
            if !now, !info.isIdle {
                if await warn(agent) {
                    onEvent(.waiting(agent))
                } else {
                    let outcome = ParkOutcome.leftRunning("Estava trabalhando e não consegui avisar pelo Rex. Ficou ligado.")
                    outcomes[agent.block] = outcome
                    onEvent(.done(agent, outcome))
                    continue
                }
            }
            pending.append((agent, info))
        }

        let clock = ContinuousClock()
        let deadline = clock.now + waitLimit
        while !pending.isEmpty {
            if Task.isCancelled { break }
            var still: [(Agent, ClaudeSessionInfo)] = []
            for (agent, last) in pending {
                let info = ClaudeSessionInfo.read(pid: agent.pid, in: sessionsFolder) ?? last
                if now || info.isIdle {
                    let outcome = await stop(agent, info: info, presetID: presets[agent.block], onEvent: onEvent)
                    outcomes[agent.block] = outcome
                    onEvent(.done(agent, outcome))
                } else {
                    still.append((agent, info))
                }
            }
            pending = still
            if pending.isEmpty { break }
            if clock.now >= deadline {
                for (agent, _) in pending {
                    let outcome = ParkOutcome.leftRunning("Continuou trabalhando depois do aviso. Ficou ligado: use \"Desligar agora\" pra parar mesmo assim.")
                    outcomes[agent.block] = outcome
                    onEvent(.done(agent, outcome))
                }
                break
            }
            try? await Task.sleep(for: pollEvery)
        }
        if Task.isCancelled {
            for (agent, _) in pending where outcomes[agent.block] == nil {
                let outcome = ParkOutcome.leftRunning("Cancelado. Ficou ligado.")
                outcomes[agent.block] = outcome
                onEvent(.done(agent, outcome))
            }
        }
        return outcomes
    }

    /// The warning line, then Enter, in the agent's pane.
    func warn(_ agent: Agent) async -> Bool {
        guard let rex = rexPath else { return false }
        let sent = await runner.run(rex, ["send", "-b", agent.block, Self.warning], timeout: .seconds(10))
        guard sent.succeeded else { return false }
        return await runner.run(rex, ["send-key", "-b", agent.block, "enter"], timeout: .seconds(10)).succeeded
    }

    /// Snapshot first, then SIGTERM, then the pane closes. If it doesn't exit, the snapshot entry goes away.
    func stop(_ agent: Agent, info: ClaudeSessionInfo, presetID: String?, onEvent: @Sendable (ParkEvent) -> Void) async -> ParkOutcome {
        onEvent(.stopping(agent))
        let entry = ParkedAgent(
            claudeSessionID: info.sessionId ?? "", folder: agent.cwd.isEmpty ? (info.cwd ?? "") : agent.cwd,
            rexSession: agent.rexSession, tab: agent.rexWindow, presetID: presetID, name: info.name)
        do {
            try store.upsert(entry)
        } catch {
            return .leftRunning("Não consegui gravar o retrato (\(error.localizedDescription)). Ficou ligado.")
        }

        _ = await runner.run("/bin/kill", ["-TERM", String(agent.pid)], timeout: .seconds(5))
        let clock = ContinuousClock()
        let deadline = clock.now + exitLimit
        while await isAlive(agent.pid) {
            if clock.now >= deadline {
                try? store.remove(sessionIDs: [entry.claudeSessionID])
                return .leftRunning("Não fechou depois do pedido pra parar. Ficou ligado.")
            }
            try? await Task.sleep(for: .milliseconds(500))
        }
        if let rex = rexPath {
            // The shell left in the pane goes too. If this fails the agent is still parked: only an empty tab stays.
            _ = await runner.run(rex, ["block", "close", agent.block], timeout: .seconds(10))
        }
        return .parked
    }

    func isAlive(_ pid: Int) async -> Bool {
        await runner.run("/bin/kill", ["-0", String(pid)], timeout: .seconds(5)).succeeded
    }

    // MARK: - Resuming

    /// The preset to bring a parked agent back with: the one it was started with, else the built-in of
    /// its tab's role (`b1` → Builder), else a blank one that asks before acting.
    public static func preset(for agent: ParkedAgent, among presets: [Preset]) -> Preset {
        if let id = agent.presetID, let p = presets.first(where: { $0.id == id }) { return p }
        if let role = agent.tab.flatMap({ AgentRole(word: $0) }),
            let p = presets.first(where: { $0.builtIn && $0.channelsRole == role.rawValue })
                ?? Preset.builtIns.first(where: { $0.channelsRole == role.rawValue })
        {
            return p
        }
        return Preset.blank(id: "parked", name: "Retomado")
    }

    /// The pid is a running `claude`. A record in `~/.claude/sessions` outlives its process, and macOS
    /// may give that pid to another program: `kill -0` alone would take it for the agent.
    func isClaude(_ pid: Int) async -> Bool {
        let ps = await runner.run("/bin/ps", ["-o", "comm=", "-p", String(pid)], timeout: .seconds(5))
        let name = ps.stdout.trimmingCharacters(in: .whitespacesAndNewlines)
        return ps.succeeded && URL(fileURLWithPath: name).lastPathComponent == "claude"
    }

    /// The parked agents whose conversation is already running again (opened by hand), by session.
    /// Those are skipped by "Retomar" and leave the snapshot, so only a live `claude` counts.
    public func alreadyRunning(_ parked: [ParkedAgent]) async -> Set<String> {
        let wanted = Set(parked.map(\.claudeSessionID))
        var running: Set<String> = []
        for (pid, info) in ClaudeSessionInfo.all(in: sessionsFolder) {
            guard let sid = info.sessionId, wanted.contains(sid) else { continue }
            if await isClaude(pid) { running.insert(sid) }
        }
        return running
    }

    /// Brings every parked agent back in its Rex session and tab, with its preset and `--resume`.
    /// Returns the failures by session; the ones that came back leave the snapshot.
    public func resume(presets: [Preset], onResumed: @Sendable (ParkedAgent, Result<MacLaunched, LaunchFailure>) -> Void = { _, _ in }) async -> [String:
        LaunchFailure]
    {
        let parked: [ParkedAgent]
        do { parked = try store.load() } catch {
            return ["": LaunchFailure(error.description)]
        }
        let running = await alreadyRunning(parked)
        var back: Set<String> = running
        var failures: [String: LaunchFailure] = [:]
        let launcher = MacLauncher(rexPath: rexPath, runner: runner)
        for agent in parked where !running.contains(agent.claudeSessionID) {
            let tab = agent.tab.flatMap { WindowsAgentLaunch.isValidTab($0) ? $0 : nil }
            let launch = MacAgentLaunch(
                folder: agent.folder, tab: tab, preset: Self.preset(for: agent, among: presets),
                extra: ["--resume", agent.claudeSessionID], session: agent.rexSession)
            let result = await launcher.start(launch)
            switch result {
            case .success: back.insert(agent.claudeSessionID)
            case .failure(let f): failures[agent.claudeSessionID] = f
            }
            onResumed(agent, result)
        }
        try? store.remove(sessionIDs: back)
        return failures
    }
}
