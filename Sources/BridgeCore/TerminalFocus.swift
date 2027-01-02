import Foundation

public enum TerminalFocus {
    public enum App: Sendable, Equatable {
        case terminal
        case iTerm
        case rex(cli: String)
        case other(name: String, bundle: String)

        public var name: String {
            switch self {
            case .terminal: "Terminal"
            case .iTerm: "iTerm2"
            case .rex: "Rex"
            case .other(let name, _): name
            }
        }
    }

    public struct Place: Sendable, Equatable {
        public var app: App
        public var tty: String
        public var chain: [Int]
    }

    public enum Lookup: Sendable, Equatable {
        case gone
        case noApp
        case found(Place)
    }

    public enum Outcome: Sendable, Equatable {
        case focused(App)
        case appOnly(App, Reason)
        case gone
        case noApp
        case invalid

        public enum Reason: Sendable, Equatable {
            case cannotPickTab
            case noPermission
            case tabNotFound
            case sessionNotShown
        }

        public var says: String? {
            switch self {
            case .focused: nil
            case .appOnly(let app, .cannotPickTab): Words.ToTerminalOnMac.cannotPickTab(app: app.name)
            case .appOnly(let app, .noPermission):
                Words.ToTerminalOnMac.noPermission(app: app.name)
            case .appOnly(let app, .tabNotFound): Words.ToTerminalOnMac.tabNotFound(app: app.name)
            case .appOnly(let app, .sessionNotShown):
                Words.ToTerminalOnMac.sessionNotShown(app: app.name)
            case .gone: Words.ToTerminal.gone
            case .noApp: Words.ToTerminalOnMac.noApp
            case .invalid: Words.ToTerminalOnMac.invalid
            }
        }
    }

    struct Row: Sendable, Equatable {
        var pid: Int
        var ppid: Int
        var tty: String
        var command: String
    }

    static let psArguments = ["-axo", "pid=,ppid=,tty=,comm="]

    static func rows(fromPS text: String) -> [Int: Row] {
        var rows: [Int: Row] = [:]
        for line in text.split(separator: "\n") {
            let fields = line.split(separator: " ", maxSplits: 3, omittingEmptySubsequences: true)
            guard fields.count == 4, let pid = Int(fields[0]), let ppid = Int(fields[1]) else { continue }
            rows[pid] = Row(pid: pid, ppid: ppid, tty: String(fields[2]), command: String(fields[3].drop { $0 == " " }))
        }
        return rows
    }

    static func lookup(pid: Int, in rows: [Int: Row]) -> Lookup {
        guard let row = rows[pid], isTTY(row.tty) else { return .gone }
        var chain = [pid]
        var current = row
        while current.ppid > 1, chain.count < 64, let parent = rows[current.ppid], !chain.contains(parent.pid) {
            chain.append(parent.pid)
            if let app = app(for: parent.command) {
                return .found(Place(app: app, tty: row.tty, chain: chain))
            }
            current = parent
        }
        return .noApp
    }

    static func app(for command: String) -> App? {
        guard command.hasPrefix("/"), !command.contains(where: \.isNewline) else { return nil }
        if command.hasPrefix("/System/Applications/Utilities/Terminal.app/") { return .terminal }
        if command.contains("/iTerm.app/") || command.contains("/iTerm2/iTermServer") { return .iTerm }
        if command.contains("/com.superlogical.rex/"), command.hasSuffix("/Rex Server.app/Contents/MacOS/rex") {
            return .rex(cli: command)
        }
        guard let end = command.range(of: ".app/") else { return nil }
        let bundle = String(command[..<end.lowerBound]) + ".app"
        let name = URL(fileURLWithPath: bundle).deletingPathExtension().lastPathComponent
        guard !name.isEmpty else { return nil }
        return .other(name: name, bundle: bundle)
    }

    public static func executablePath(of pid: Int) -> String? {
        guard let pid = Int32(exactly: pid), pid > 1 else { return nil }
        var buffer = [UInt8](repeating: 0, count: 4 * Int(MAXPATHLEN))
        let length = buffer.withUnsafeMutableBytes { proc_pidpath(pid, $0.baseAddress, UInt32($0.count)) }
        guard length > 0 else { return nil }
        return String(decoding: buffer.prefix(Int(length)), as: UTF8.self)
    }

    static func isTTY(_ text: String) -> Bool {
        text.wholeMatch(of: /ttys[0-9]{1,4}/) != nil
    }

    static func terminalScript(tty: String) -> String? {
        guard isTTY(tty) else { return nil }
        return """
            tell application id "com.apple.Terminal"
                repeat with w in windows
                    repeat with t in tabs of w
                        if tty of t is "/dev/\(tty)" then
                            set selected tab of w to t
                            set index of w to 1
                            activate
                            return "ok"
                        end if
                    end repeat
                end repeat
                activate
            end tell
            return "none"
            """
    }

    static func iTermScript(tty: String) -> String? {
        guard isTTY(tty) else { return nil }
        return """
            tell application id "com.googlecode.iterm2"
                repeat with w in windows
                    repeat with t in tabs of w
                        repeat with s in sessions of t
                            if tty of s is "/dev/\(tty)" then
                                select w
                                select t
                                select s
                                activate
                                return "ok"
                            end if
                        end repeat
                    end repeat
                end repeat
                activate
            end tell
            return "none"
            """
    }

    static func isRexID(_ text: String, kind: String) -> Bool {
        guard text.hasPrefix(kind + ":") else { return false }
        return text.dropFirst(kind.count + 1).wholeMatch(of: /[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/) != nil
    }

    static func bundleID(of app: App) -> String? {
        switch app {
        case .terminal: "com.apple.Terminal"
        case .iTerm: "com.googlecode.iterm2"
        case .rex: "com.superlogical.rex"
        case .other: nil
        }
    }

    struct RexSessions: Decodable {
        struct Session: Decodable {
            var id: String
            enum CodingKeys: String, CodingKey { case id = "session_id" }
        }
        var sessions: [Session]
    }

    struct RexBlocks: Decodable {
        struct Block: Decodable {
            var id: String
            var flavor: String?
            var window: String?
            enum CodingKeys: String, CodingKey {
                case id = "block_id"
                case flavor
                case window = "window_id"
            }
        }
        var blocks: [Block]
    }

    struct RexProcess: Decodable {
        struct Proc: Decodable { var pid: Int }
        var child: Proc?
        var foreground: Proc?

        func holds(_ chain: [Int]) -> Bool {
            if let foreground, foreground.pid == chain.first { return true }
            if let child { return chain.contains(child.pid) }
            return false
        }
    }
}

public struct TerminalFocuser: Sendable {
    static let personAnswers: Duration = .seconds(120)

    let runner: any CommandRunner
    let timeout: Duration
    let executablePath: @Sendable (Int) -> String?

    public init(
        runner: any CommandRunner = ProcessRunner(), timeout: Duration = .seconds(5),
        executablePath: @escaping @Sendable (Int) -> String? = TerminalFocus.executablePath(of:)
    ) {
        self.runner = runner
        self.timeout = timeout
        self.executablePath = executablePath
    }

    public func focus(pid: Int) async -> TerminalFocus.Outcome {
        guard pid > 1 else { return .invalid }
        let ps = await runner.run("/bin/ps", TerminalFocus.psArguments, timeout: timeout)
        guard ps.succeeded else { return .noApp }
        switch TerminalFocus.lookup(pid: pid, in: TerminalFocus.rows(fromPS: ps.stdout)) {
        case .gone: return .gone
        case .noApp: return .noApp
        case .found(var place):
            guard let owner = place.chain.last, let path = executablePath(owner), let app = TerminalFocus.app(for: path) else {
                return .noApp
            }
            place.app = app
            return await focus(place)
        }
    }

    func focus(_ place: TerminalFocus.Place) async -> TerminalFocus.Outcome {
        switch place.app {
        case .terminal:
            return await script(TerminalFocus.terminalScript(tty: place.tty), for: place.app)
        case .iTerm:
            return await script(TerminalFocus.iTermScript(tty: place.tty), for: place.app)
        case .rex(let cli):
            let found = await rexFocus(cli: cli, chain: place.chain)
            await bringForward(place.app)
            switch found {
            case .shown: return .focused(place.app)
            case .notShown: return .appOnly(place.app, .sessionNotShown)
            case .notFound: return .appOnly(place.app, .tabNotFound)
            }
        case .other:
            await bringForward(place.app)
            return .appOnly(place.app, .cannotPickTab)
        }
    }

    func script(_ source: String?, for app: TerminalFocus.App) async -> TerminalFocus.Outcome {
        guard let source else { return .invalid }
        let result = await runner.run("/usr/bin/osascript", ["-e", source], timeout: Self.personAnswers)
        if result.succeeded {
            return result.stdout.trimmingCharacters(in: .whitespacesAndNewlines) == "ok" ? .focused(app) : .appOnly(app, .tabNotFound)
        }
        await bringForward(app)
        return .appOnly(app, result.timedOut || result.stderr.contains("-1743") ? .noPermission : .tabNotFound)
    }

    func bringForward(_ app: TerminalFocus.App) async {
        switch app {
        case .other(_, let bundle):
            _ = await runner.run("/usr/bin/open", ["-a", bundle], timeout: timeout)
        default:
            guard let id = TerminalFocus.bundleID(of: app) else { return }
            _ = await runner.run("/usr/bin/open", ["-b", id], timeout: timeout)
        }
    }

    enum RexFound {
        case shown, notShown, notFound
    }

    func rexFocus(cli: String, chain: [Int]) async -> RexFound {
        guard let sessions: TerminalFocus.RexSessions = await rexJSON(cli, ["ls", "--json", "--short=false"]) else { return .notFound }
        for session in sessions.sessions where TerminalFocus.isRexID(session.id, kind: "session") {
            let listed: TerminalFocus.RexBlocks? = await rexJSON(cli, ["block", "ls", "-s", session.id, "--json", "--short=false"])
            for block in listed?.blocks ?? [] where TerminalFocus.isRexID(block.id, kind: "block") {
                guard block.flavor?.hasSuffix(".terminal.shell") ?? true else { continue }
                let process: TerminalFocus.RexProcess? = await rexJSON(cli, ["block", "call", "-b", block.id, "process"])
                guard let process, process.holds(chain) else { continue }
                let focused = await runner.run(cli, ["focus", "-s", session.id, block.id], timeout: timeout)
                guard focused.succeeded else { return .notFound }
                let window = block.window.flatMap { TerminalFocus.isRexID($0, kind: "window") ? ["window_id=\($0)"] : nil } ?? []
                let selected = await runner.run(cli, ["do", "session.select", "session_id=\(session.id)"] + window, timeout: timeout)
                return selected.succeeded ? .shown : .notShown
            }
        }
        return .notFound
    }

    func rexJSON<T: Decodable>(_ cli: String, _ arguments: [String]) async -> T? {
        let result = await runner.run(cli, arguments, timeout: timeout)
        guard result.succeeded else { return nil }
        do {
            return try JSONDecoder().decode(T.self, from: Data(result.stdout.utf8))
        } catch {
            // A Rex that answers in another shape just means this block isn't the one.
            return nil
        }
    }
}
