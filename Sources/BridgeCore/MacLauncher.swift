import Foundation

// "+ Agente" on the Mac (spec #689, case 2): starts `claude` with a preset's command in a new Rex tab,
// in the project's session (created if missing), or in Terminal when Rex isn't installed.
// The Bridge doesn't become a terminal: it opens the tab and shows it.

/// Which agent to start on this Mac, and where.
public struct MacAgentLaunch: Sendable, Equatable {
    /// The project's folder, absolute.
    public var folder: String
    /// The Rex tab's name (`b1`, `rev`). Nil: the next free one for the preset (`MacLauncher.suggestTab`).
    public var tab: String?
    public var preset: Preset
    /// Words after the preset's own (`--resume ID`).
    public var extra: [String]
    /// The Rex session to go in. Nil: the folder's name.
    public var session: String?

    public init(folder: String, tab: String? = nil, preset: Preset, extra: [String] = [], session: String? = nil) {
        self.folder = folder
        self.tab = tab
        self.preset = preset
        self.extra = extra
        self.session = session
    }

    /// The Rex session the agent goes in: the folder's name, as `pc-agents` does on Windows, unless
    /// another one was asked for (a parked agent goes back to the session it left).
    public var sessionLabel: String { session ?? URL(fileURLWithPath: folder).lastPathComponent }

    /// What's wrong, in Portuguese, before anything runs.
    public func problem(fileManager: FileManager = .default) -> String? {
        if let p = preset.problem { return p }
        var isDir: ObjCBool = false
        guard folder.hasPrefix("/"), fileManager.fileExists(atPath: folder, isDirectory: &isDir), isDir.boolValue else {
            return "A pasta do projeto não existe: \(folder)"
        }
        if let tab, !WindowsAgentLaunch.isValidTab(tab) {
            return "Nome de aba inválido: use letras, números, - e _ (até 30), sem - no começo."
        }
        return nil
    }
}

/// Where the agent ended up.
public struct MacLaunched: Sendable, Equatable {
    public enum Place: Sendable, Equatable {
        /// A Rex tab: its session, window and pane.
        case rex(session: String, window: String?, block: String?)
        /// A Terminal window (no Rex on this Mac).
        case terminal
    }

    public var place: Place
    public var tab: String
    /// The Rex app showed the new tab. False when no Rex app was open: the tab is there anyway.
    public var shown: Bool

    public init(place: Place, tab: String, shown: Bool) {
        self.place = place
        self.tab = tab
        self.shown = shown
    }
}

public struct MacLauncher: Sendable {
    public var rexPath: String?
    let runner: any CommandRunner

    public init(rexPath: String? = BridgeConfig.findRex(), runner: any CommandRunner = ProcessRunner()) {
        self.rexPath = rexPath
        self.runner = runner
    }

    /// The tab name for a preset, given the tabs already in the session: `shortcut1`, `shortcut2`…
    /// (`b1`, `rev1`), like `ccd`. A preset without a shortcut is `agente1`… The lead takes no number,
    /// as in `ccd`: a second one in the same session is refused by `start`.
    public static func suggestTab(for preset: Preset, taken: [String]) -> String {
        let used = Set(taken.map { $0.lowercased() })
        let base = preset.shortcut.isEmpty ? "agente" : preset.shortcut
        if base == "lead" { return "lead" }
        var n = 1
        while used.contains("\(base)\(n)") { n += 1 }
        return "\(base)\(n)"
    }

    /// Starts the agent. Returns where it went, or what went wrong in Portuguese.
    public func start(_ launch: MacAgentLaunch) async -> Result<MacLaunched, LaunchFailure> {
        if let problem = launch.problem() { return .failure(LaunchFailure(problem)) }
        let line = launch.preset.shellCommand(extra: launch.extra)
        guard let rex = rexPath else { return await startInTerminal(launch, line: line) }

        return await open(rex: rex, folder: launch.folder, sessionLabel: launch.sessionLabel, line: line) { taken in
            let tab = launch.tab ?? Self.suggestTab(for: launch.preset, taken: taken)
            if taken.contains(where: { $0.lowercased() == tab.lowercased() }) {
                return .failure(LaunchFailure("Já existe uma aba \(tab) na sessão \(launch.sessionLabel) do Rex."))
            }
            return .success(tab)
        }
    }

    /// Runs `line` in a new Rex tab of the folder's session (a new session when the folder has none).
    /// `pickTab` gets the tabs already there and names the new one, or refuses.
    func open(
        rex: String, folder: String, sessionLabel: String, line: String,
        pickTab: ([String]) -> Result<String, LaunchFailure>
    ) async -> Result<MacLaunched, LaunchFailure> {
        let sessions = await runner.run(rex, ["ls", "--json"], timeout: .seconds(10))
        guard sessions.succeeded else { return .failure(LaunchFailure("O Rex não respondeu", sessions)) }
        let existing = Self.session(labelled: sessionLabel, in: sessions.stdout)

        var taken: [String] = []
        if let existing {
            let inspect = await runner.run(rex, ["session", "inspect", existing, "--json"], timeout: .seconds(10))
            taken = Self.windowLabels(inspect.stdout)
        }
        let tab: String
        switch pickTab(taken) {
        case .success(let name): tab = name
        case .failure(let failure): return .failure(failure)
        }

        // `--interactive`: the tab gets the same PATH as a terminal of yours (where `claude` and `jq` are).
        let command = ["--interactive", "--json", "--", "/bin/zsh", "-c", line]
        let created: CommandResult
        if let existing {
            created = await runner.run(
                rex, ["window", "new", "-s", existing, tab, "-c", folder] + command, timeout: .seconds(15))
        } else {
            created = await runner.run(
                rex, ["new", sessionLabel, "-c", folder, "--window", tab] + command, timeout: .seconds(15))
        }
        guard created.succeeded else { return .failure(LaunchFailure("O Rex não abriu a aba", created)) }
        let ids = Self.createdIDs(created.stdout)
        guard let session = existing ?? ids.session else {
            return .failure(LaunchFailure("O Rex abriu a aba mas não disse onde"))
        }
        let shown = await show(session: session, window: ids.window)
        return .success(MacLaunched(place: .rex(session: session, window: ids.window, block: ids.block), tab: tab, shown: shown))
    }

    /// Brings the session (and tab) forward in every open Rex app.
    func show(session: String, window: String?) async -> Bool {
        guard let rex = rexPath else { return false }
        let list = await runner.run(rex, ["client", "ls", "--json"], timeout: .seconds(5))
        var args = ["session_id=\(session)"]
        if let window { args.append("window_id=\(window)") }
        var ok = false
        for client in ModeRun.rexAppClients(list.stdout) {
            let result = await runner.run(rex, ["-C", client, "do", "session.select"] + args, timeout: .seconds(10))
            ok = ok || result.succeeded
        }
        return ok
    }

    func startInTerminal(_ launch: MacAgentLaunch, line: String) async -> Result<MacLaunched, LaunchFailure> {
        let tab = launch.tab ?? Self.suggestTab(for: launch.preset, taken: [])
        let shell = "cd \(Preset.shellQuote(launch.folder)) && \(line)"
        let script = """
            tell application "Terminal"
                activate
                do script "\(Self.appleScriptEscaped(shell))"
            end tell
            """
        let result = await runner.run("/usr/bin/osascript", ["-e", script], timeout: .seconds(15))
        guard result.succeeded else { return .failure(LaunchFailure("O Terminal não abriu", result)) }
        return .success(MacLaunched(place: .terminal, tab: tab, shown: true))
    }

    // MARK: - Parsing

    /// The id of the session with this label, from `rex ls --json`.
    static func session(labelled label: String, in json: String) -> String? {
        struct Session: Decodable {
            let label: String?
            let sessionID: String?
            enum CodingKeys: String, CodingKey {
                case label
                case sessionID = "session_id"
            }
        }
        struct Root: Decodable { let sessions: [Lenient<Session>] }
        guard let root = JSONDecoder.lenient(Root.self, from: Data(json.utf8)) else { return nil }
        return root.sessions.values().first { $0.label == label }?.sessionID
    }

    /// The tab names of a session, from `rex session inspect --json`.
    static func windowLabels(_ json: String) -> [String] {
        struct Window: Decodable { let label: String? }
        struct Session: Decodable { let windows: Lenient<[Lenient<Window>]>? }
        struct Root: Decodable {
            let windows: Lenient<[Lenient<Window>]>?
            let session: Lenient<Session>?
        }
        guard let root = JSONDecoder.lenient(Root.self, from: Data(json.utf8)) else { return [] }
        let windows = root.windows.map { $0.value ?? [] } ?? root.session?.value?.windows?.value ?? []
        return windows.values().compactMap(\.label)
    }

    /// What `rex new --json` (`session_id`, `initial_windows[0]`) or `rex window new --json`
    /// (`window_id`, `block_ids`) printed.
    static func createdIDs(_ json: String) -> (session: String?, window: String?, block: String?) {
        struct Window: Decodable {
            let windowID: Lenient<String>?
            let blockIDs: Lenient<[String]>?
            enum CodingKeys: String, CodingKey {
                case windowID = "window_id"
                case blockIDs = "block_ids"
            }
        }
        struct Root: Decodable {
            let sessionID: Lenient<String>?
            let windowID: Lenient<String>?
            let blockIDs: Lenient<[String]>?
            let initialWindows: Lenient<[Window]>?
            enum CodingKeys: String, CodingKey {
                case sessionID = "session_id"
                case windowID = "window_id"
                case blockIDs = "block_ids"
                case initialWindows = "initial_windows"
            }
        }
        guard let root = JSONDecoder.lenient(Root.self, from: Data(json.utf8)) else { return (nil, nil, nil) }
        let first = root.initialWindows?.value?.first
        let window = root.windowID?.value ?? first?.windowID?.value
        let blocks = root.blockIDs?.value ?? first?.blockIDs?.value
        return (root.sessionID?.value, window, blocks?.first)
    }

    /// Inside an AppleScript string: backslash and double quote escaped.
    static func appleScriptEscaped(_ s: String) -> String {
        s.replacingOccurrences(of: "\\", with: "\\\\").replacingOccurrences(of: "\"", with: "\\\"")
    }
}

// MARK: - Arriving from the other computer

/// The Ponte's launcher (T1037): the agent that crosses opens in a Rex tab of its project's session,
/// with the command the engine built (`claude --resume …`), and that tab is closed if the crossing is
/// undone.
extension MacLauncher: CrossingLauncher {
    static let handlePrefix = "rex:"

    /// Without Rex nothing is started: a Terminal window can't be closed from here, and an undone
    /// crossing would leave the agent running on both computers.
    public func launch(folder: String, tab: String, program: String, arguments: [String]) async throws(CrossingError) -> String {
        guard let rex = rexPath else {
            throw .failed(.startOnMac, "sem o Rex neste Mac a Bridge não tem como fechar o agente se a travessia for desfeita")
        }
        let label = URL(fileURLWithPath: folder).lastPathComponent
        let line = Self.shellLine(program: program, arguments: arguments)
        let opened = await open(rex: rex, folder: folder, sessionLabel: label, line: line) { taken in
            .success(Self.freeTab(tab, taken: taken))
        }
        switch opened {
        case .failure(let failure):
            throw .failed(.startOnMac, failure.description)
        case .success(let launched):
            guard case .rex(_, _, let block?) = launched.place else {
                throw .failed(.startOnMac, "o Rex abriu a aba mas não disse qual, e sem isso ela não pode ser fechada")
            }
            return Self.handlePrefix + block
        }
    }

    public func stop(_ handle: String) async {
        guard let rex = rexPath, handle.hasPrefix(Self.handlePrefix) else { return }
        _ = await runner.run(rex, ["block", "close", String(handle.dropFirst(Self.handlePrefix.count))], timeout: .seconds(10))
    }

    /// The tab keeps the name it had on the other computer; when that name is taken here, `b1-2`, `b1-3`…
    static func freeTab(_ tab: String, taken: [String]) -> String {
        let used = Set(taken.map { $0.lowercased() })
        guard used.contains(tab.lowercased()) else { return tab }
        var n = 2
        while used.contains("\(tab)-\(n)".lowercased()) { n += 1 }
        return "\(tab)-\(n)"
    }

    /// One shell line from a program and its arguments. The MCP file's path keeps its `$HOME` for the
    /// shell to expand, as in `Preset.shellCommand`; every other word is quoted.
    static func shellLine(program: String, arguments: [String]) -> String {
        let words = arguments.indices.map { i in
            i > 0 && arguments[i - 1] == "--mcp-config" && arguments[i] == Preset.mcpConfigPath
                ? "\"\(arguments[i])\"" : Preset.shellQuote(arguments[i])
        }
        return ([Preset.shellQuote(program)] + words).joined(separator: " ")
    }
}

/// Why an agent didn't start, in Portuguese, with the command's first error line when there is one.
public struct LaunchFailure: Error, Sendable, Equatable, CustomStringConvertible {
    public var description: String

    public init(_ message: String, _ result: CommandResult? = nil) {
        if let result, let detail = WindowsBridge.firstLine(result.stderr) ?? WindowsBridge.firstLine(result.stdout) {
            description = "\(message): \(detail)"
        } else {
            description = message
        }
    }
}

// MARK: - Which preset each agent came from

/// The agents the Bridge started on this Mac, by Rex pane, so the Agentes tab shows their preset
/// (the tab name alone doesn't say it for a created preset). `launched.json` in Application Support.
public struct LaunchedAgentsStore: Sendable {
    public let url: URL

    public init(url: URL = LaunchedAgentsStore.defaultURL) { self.url = url }

    public static var defaultURL: URL {
        URL.applicationSupportDirectory.appending(path: "KiwiBridge/launched.json")
    }

    struct Entry: Codable, Equatable {
        var preset: String
        var at: Date
    }

    /// A pane recorded this recently is kept even if the list doesn't show it yet (`claude` takes a
    /// moment to show up), so two agents started seconds apart don't erase each other.
    public static let grace: TimeInterval = 10 * 60

    /// Rex pane → preset id.
    public func load() -> [String: String] { entries().mapValues(\.preset) }

    func entries() -> [String: Entry] {
        guard let data = try? Data(contentsOf: url) else { return [:] }
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        return (try? decoder.decode([String: Entry].self, from: data)) ?? [:]
    }

    /// Records one, and forgets the panes no agent runs in anymore (`alive`), unless they're recent.
    public func record(block: String, presetID: String, alive: Set<String>, now: Date = Date()) {
        var map = entries().filter { alive.contains($0.key) || now.timeIntervalSince($0.value.at) < Self.grace }
        map[block] = Entry(preset: presetID, at: now)
        try? FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        encoder.dateEncodingStrategy = .iso8601
        try? encoder.encode(map).write(to: url, options: .atomic)
    }
}
