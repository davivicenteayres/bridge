import Foundation

// History of game modes, read from what `pc-agents` leaves in `~/.local/state/pc-agents/` inside WSL:
// - `snapshot.json`: written by `pc-agents down`; `ts` is when game mode began, `agents` who was running.
// - `snapshot.restored-AAAAMMDD-HHMMSS.json`: the same file, renamed by `pc-agents restore`; the name
//   is when code mode brought the agents back (WSL local time, no offset).
// - `blocks/<block>.json`: one record per Rex pane, rewritten by the SessionStart hook each time a
//   Claude starts there. A record newer than the game mode, for the same session or the same folder
//   and `ccd` args, means the agent came back.
//
// Only code mode can read these (the WSL is off in game mode), so the app keeps a copy on the Mac
// (`GameHistoryStore`) and shows it when the WSL doesn't answer.

/// Whether an agent that was running when game mode began came back.
public enum ReturnState: String, Sendable, Codable, Equatable {
    /// A Claude for it started again after game mode began.
    case returned
    /// Code mode came back, but nothing shows this agent started again.
    case notSeen
    /// Not brought back by `pc-agents restore`: game mode hasn't ended, or it ended without a restore.
    case pending
}

public struct GameModeAgent: Sendable, Codable, Equatable, Identifiable {
    /// As saved in the snapshot: no pid that means anything now, no `runningSeconds`, Rex names only.
    public var agent: Agent
    public var state: ReturnState

    public var id: String { agent.claudeSessionID.isEmpty ? agent.block : agent.claudeSessionID }

    public init(agent: Agent, state: ReturnState) {
        self.agent = agent
        self.state = state
    }
}

/// One game mode: from `pc-agents down` to `pc-agents restore`.
public struct GameModeSession: Sendable, Codable, Equatable, Identifiable {
    /// The snapshot's own `ts` text. Stays the same across reads, so it keys the Mac copy.
    public var id: String
    /// When `pc-agents down` saved the snapshot.
    public var startedAt: Date
    /// When `pc-agents restore` brought the agents back. `nil` while the snapshot is still waiting,
    /// and when code mode came back without a restore (see `endedWithoutRestore`).
    public var endedAt: Date?
    /// Code mode came back (the WSL answered) but `pc-agents restore` never renamed the snapshot:
    /// it had no agents ("snapshot vazio"), or WSL was started some other way. The end time is unknown.
    public var endedWithoutRestore: Bool
    public var agents: [GameModeAgent]

    public var returnedCount: Int { agents.count { $0.state == .returned } }
    /// Game mode right now: nothing has shown it ended.
    public var isOpen: Bool { endedAt == nil && !endedWithoutRestore }

    public init(id: String, startedAt: Date, endedAt: Date?, endedWithoutRestore: Bool = false, agents: [GameModeAgent]) {
        self.id = id
        self.startedAt = startedAt
        self.endedAt = endedAt
        self.endedWithoutRestore = endedWithoutRestore
        self.agents = agents
    }

    enum CodingKeys: String, CodingKey { case id, startedAt, endedAt, endedWithoutRestore, agents }

    // Copies saved before `endedWithoutRestore` existed don't have it.
    public init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        startedAt = try c.decode(Date.self, forKey: .startedAt)
        endedAt = try c.decodeIfPresent(Date.self, forKey: .endedAt)
        endedWithoutRestore = try c.decodeIfPresent(Bool.self, forKey: .endedWithoutRestore) ?? false
        agents = try c.decode([GameModeAgent].self, forKey: .agents)
    }
}

public struct GameHistory: Sendable, Equatable {
    /// Newest first.
    public var sessions: [GameModeSession]
    /// What went wrong, in Portuguese, for the screen. Empty when all is well.
    public var problems: [String]
    public var checkedAt: Date
    /// True when the WSL didn't answer and this is the copy saved on the Mac.
    public var fromCache: Bool

    public init(sessions: [GameModeSession], problems: [String] = [], checkedAt: Date = Date(), fromCache: Bool = false) {
        self.sessions = sessions
        self.problems = problems
        self.checkedAt = checkedAt
        self.fromCache = fromCache
    }
}

extension WindowsBridge {
    /// How many restored snapshots to read, newest first. They're never deleted inside WSL.
    static let historyFileLimit = 20
    static let historyTimeout: Duration = .seconds(10)

    /// Runs inside WSL. Reads only. Prints `S <file> <json>` per snapshot, `B <json>` per pane record,
    /// then `__end__` so we know it got to the end.
    static let historyScript = #"""
        set -uo pipefail
        export PATH="$HOME/.local/bin:/usr/local/bin:/usr/bin:/bin:$PATH"
        STATE="${XDG_STATE_HOME:-$HOME/.local/state}/pc-agents"
        if cd "$STATE" 2>/dev/null; then
          for f in $(ls -1 snapshot.restored-*.json 2>/dev/null | sort | tail -n __LIMIT__) snapshot.json; do
            [ -f "$f" ] || continue
            j=$(jq -c . "$f" 2>/dev/null) && printf 'S %s %s\n' "$f" "$j"
          done
          for f in blocks/*.json; do
            [ -f "$f" ] || continue
            while IFS= read -r line || [ -n "$line" ]; do
              [ -n "$line" ] && printf 'B %s\n' "$line"
            done < "$f"
          done
        fi
        echo __end__
        """#

    static var historyCommand: String {
        let script = historyScript.replacingOccurrences(of: "__LIMIT__", with: String(historyFileLimit))
        return "printf %s \(Data(script.utf8).base64EncodedString()) | base64 -d | bash"
    }

    /// The game modes, newest first. Reads the WSL when it answers and saves a copy in `store`;
    /// otherwise (game mode) shows that copy. Never throws: what failed goes in `problems`.
    ///
    /// If the WSL answers, we're in code mode, so the game mode of a `snapshot.json` that is still
    /// there already ended without a restore. The exception is reading right after `pc-agents down`
    /// and before `wsl --shutdown`: pass `snapshotIsCurrent: true` there, and it stays open.
    public func gameHistory(store: GameHistoryStore? = GameHistoryStore(), snapshotIsCurrent: Bool = false) async -> GameHistory {
        let checkedAt = Date()
        let result = await ssh(config.linuxHost, Self.historyCommand, timeout: Self.historyTimeout)
        let fetched = Self.parseHistory(result, snapshotIsCurrent: snapshotIsCurrent)
        let cached = store?.load() ?? []

        guard fetched.reachedLinux else {
            return GameHistory(sessions: cached, problems: fetched.problems, checkedAt: checkedAt, fromCache: true)
        }

        let merged = GameHistoryStore.merge(cached: cached, fetched: fetched.sessions)
        var problems = fetched.problems
        if let store {
            do { try store.save(merged) } catch {
                problems.append("Não consegui guardar o histórico no Mac: \(error.localizedDescription)")
            }
        }
        return GameHistory(sessions: merged, problems: problems, checkedAt: checkedAt)
    }

    struct ParsedHistory {
        var sessions: [GameModeSession]
        var problems: [String]
        /// False when ssh couldn't get to the Linux at all (the usual case in game mode).
        var reachedLinux: Bool
    }

    static func parseHistory(_ result: CommandResult, snapshotIsCurrent: Bool = false) -> ParsedHistory {
        if result.timedOut || result.exitCode == sshConnectionFailed {
            return ParsedHistory(
                sessions: [],
                problems: ["O lado dos agentes do Windows não respondeu (ssh win); mostrando o histórico guardado no Mac."],
                reachedLinux: false)
        }

        var snapshots: [(file: String, snapshot: RawSnapshot)] = []
        var records: [BlockRecord] = []
        var problems: [String] = []
        var ended = false
        let decoder = JSONDecoder()

        for line in result.stdout.split(whereSeparator: \.isNewline) {
            if line == "__end__" { ended = true; continue }
            if line.hasPrefix("S ") {
                let rest = line.dropFirst(2)
                guard let space = rest.firstIndex(of: " ") else { continue }
                let file = String(rest[..<space])
                let json = rest[rest.index(after: space)...]
                if let snapshot = try? decoder.decode(RawSnapshot.self, from: Data(json.utf8)) {
                    snapshots.append((file, snapshot))
                } else {
                    problems.append("Não consegui ler \(file)")
                }
            } else if line.hasPrefix("B ") {
                if let record = try? decoder.decode(RawBlockRecord.self, from: Data(line.dropFirst(2).utf8)),
                    let parsed = record.parsed
                {
                    records.append(parsed)
                }
            }
        }
        if !ended {
            var problem = "O histórico veio pela metade (erro \(result.exitCode))"
            if let detail = firstLine(result.stderr) { problem += ": \(detail)" }
            problems.append(problem)
        }

        let sessions = snapshots.compactMap { item -> GameModeSession? in
            guard
                let session = buildSession(
                    file: item.file, snapshot: item.snapshot, records: records, snapshotIsCurrent: snapshotIsCurrent)
            else {
                problems.append("Hora inválida em \(item.file)")
                return nil
            }
            return session
        }
        return ParsedHistory(sessions: sortedNewestFirst(sessions), problems: problems, reachedLinux: true)
    }

    static func buildSession(
        file: String, snapshot: RawSnapshot, records: [BlockRecord], snapshotIsCurrent: Bool = false
    ) -> GameModeSession? {
        guard let startedAt = parseISODate(snapshot.ts) else { return nil }
        var endedAt: Date?
        if file != "snapshot.json" {
            endedAt = restoredDate(fromFile: file, timeZone: timeZone(ofISO: snapshot.ts))
            // A restored file whose name we can't read still ended; it just has no time.
            if endedAt == nil { endedAt = startedAt }
        }

        var used = Set<String>()
        let agents = snapshot.agents.map { raw -> GameModeAgent in
            let agent = raw.agent
            if let match = cameBack(agent, after: startedAt, records: records, used: used) {
                used.insert(match)
                return GameModeAgent(agent: agent, state: .returned)
            }
            return GameModeAgent(agent: agent, state: endedAt == nil ? .pending : .notSeen)
        }
        return GameModeSession(
            id: snapshot.ts, startedAt: startedAt, endedAt: endedAt,
            endedWithoutRestore: endedAt == nil && !snapshotIsCurrent, agents: agents)
    }

    /// The pane record that shows `agent` started again after `after`: first the same Claude session,
    /// else the same folder and `ccd` args (a `/clear` after the resume gives the pane a new session).
    /// Returns the record's block, so one record isn't claimed by two agents.
    static func cameBack(_ agent: Agent, after: Date, records: [BlockRecord], used: Set<String>) -> String? {
        let fresh = records.filter { $0.ts > after && !used.contains($0.block) }
        if !agent.claudeSessionID.isEmpty,
            let bySession = fresh.first(where: { $0.sessionID == agent.claudeSessionID })
        {
            return bySession.block
        }
        guard !agent.cwd.isEmpty else { return nil }
        return
            fresh
            .filter { $0.cwd == agent.cwd && $0.args == agent.args }
            .min { $0.ts < $1.ts }?
            .block
    }

    static func sortedNewestFirst(_ sessions: [GameModeSession]) -> [GameModeSession] {
        sessions.sorted { $0.startedAt > $1.startedAt }
    }

    // MARK: - Dates

    static func parseISODate(_ text: String) -> Date? {
        let formatter = ISO8601DateFormatter()
        formatter.formatOptions = [.withInternetDateTime]
        if let date = formatter.date(from: text) { return date }
        formatter.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        return formatter.date(from: text)
    }

    /// The offset written in an ISO date (`-03:00`, `Z`), as a time zone. `date -Is` always writes one.
    static func timeZone(ofISO text: String) -> TimeZone? {
        if text.hasSuffix("Z") { return TimeZone(secondsFromGMT: 0) }
        guard text.count >= 6 else { return nil }
        let suffix = text.suffix(6)  // ±HH:MM
        guard let sign = suffix.first, sign == "+" || sign == "-",
            suffix.dropFirst(3).first == ":",
            let hours = Int(suffix.dropFirst().prefix(2)), let minutes = Int(suffix.suffix(2))
        else { return nil }
        let seconds = (hours * 3600 + minutes * 60) * (sign == "-" ? -1 : 1)
        return TimeZone(secondsFromGMT: seconds)
    }

    /// `snapshot.restored-20261211-201530.json` → that moment, read in the WSL's time zone (the
    /// file name has no offset, so it borrows the one from the snapshot's own `ts`).
    static func restoredDate(fromFile file: String, timeZone: TimeZone?) -> Date? {
        let prefix = "snapshot.restored-", suffix = ".json"
        guard file.hasPrefix(prefix), file.hasSuffix(suffix) else { return nil }
        let stamp = file.dropFirst(prefix.count).dropLast(suffix.count)
        let digits = stamp.replacingOccurrences(of: "-", with: "")
        guard stamp.count == 15, digits.count == 14, digits.allSatisfy(\.isASCII), digits.allSatisfy(\.isNumber) else {
            return nil
        }
        func number(_ from: Int, _ length: Int) -> Int {
            let start = digits.index(digits.startIndex, offsetBy: from)
            return Int(digits[start..<digits.index(start, offsetBy: length)])!
        }
        var components = DateComponents()
        components.year = number(0, 4)
        components.month = number(4, 2)
        components.day = number(6, 2)
        components.hour = number(8, 2)
        components.minute = number(10, 2)
        components.second = number(12, 2)
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = timeZone ?? .current
        guard let date = calendar.date(from: components),
            calendar.dateComponents([.year, .month, .day, .hour, .minute, .second], from: date) == components
        else { return nil }
        return date
    }
}

// MARK: - The Mac copy

/// The history saved on the Mac, so game mode can still show it.
public struct GameHistoryStore: Sendable {
    public let url: URL
    /// How many game modes to keep.
    public static let limit = 50

    public init(url: URL = GameHistoryStore.defaultURL) { self.url = url }

    public static var defaultURL: URL {
        URL.applicationSupportDirectory.appending(path: "KiwiBridge/game-history.json")
    }

    /// The saved copy, or empty when there's none (or it can't be read).
    public func load() -> [GameModeSession] {
        guard let data = try? Data(contentsOf: url) else { return [] }
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        return (try? decoder.decode([GameModeSession].self, from: data)) ?? []
    }

    public func save(_ sessions: [GameModeSession]) throws {
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        let encoder = JSONEncoder()
        encoder.dateEncodingStrategy = .iso8601
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        try encoder.encode(sessions).write(to: url, options: .atomic)
    }

    /// What the WSL says wins for the same game mode; the saved ones it no longer has (older than the
    /// last restored files it lists) stay. Newest first, at most `limit`.
    ///
    /// A saved game mode still open that the WSL no longer lists was overwritten by a later
    /// `pc-agents down` before any restore: it ended, without a restore.
    public static func merge(cached: [GameModeSession], fetched: [GameModeSession], limit: Int = limit) -> [GameModeSession] {
        var byID: [String: GameModeSession] = [:]
        for var session in cached {
            if session.isOpen { session.endedWithoutRestore = true }
            byID[session.id] = session
        }
        for session in fetched { byID[session.id] = session }
        return Array(WindowsBridge.sortedNewestFirst(Array(byID.values)).prefix(limit))
    }
}

// MARK: - Raw JSON, field names as `pc-agents` writes them

struct RawSnapshot: Decodable {
    var ts: String
    var agents: [RawSnapshotAgent]

    enum CodingKeys: CodingKey { case ts, agents }

    init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        ts = try container.decode(String.self, forKey: .ts)
        agents = try container.decodeIfPresent([RawSnapshotAgent].self, forKey: .agents) ?? []
    }
}

struct RawSnapshotAgent: Decodable {
    var pid: Int?
    var block: String?
    var session_id: String?
    var cwd: String?
    var args: String?
    var rex_session: String?
    var rex_window: String?

    var agent: Agent {
        func nonEmpty(_ s: String?) -> String? { s.flatMap { $0.isEmpty ? nil : $0 } }
        return Agent(
            pid: pid ?? 0, block: block ?? "", claudeSessionID: session_id ?? "", cwd: cwd ?? "", args: args ?? "",
            rexSession: nonEmpty(rex_session), rexWindow: nonEmpty(rex_window))
    }
}

/// One `blocks/<block>.json`: the last Claude that started in that pane.
struct BlockRecord: Equatable {
    var block: String
    var sessionID: String
    var cwd: String
    var args: String
    var source: String?
    var ts: Date
}

struct RawBlockRecord: Decodable {
    var block: String?
    var session_id: String?
    var cwd: String?
    var args: String?
    var source: String?
    var ts: String?

    var parsed: BlockRecord? {
        guard let block, !block.isEmpty, let ts, let date = WindowsBridge.parseISODate(ts) else { return nil }
        return BlockRecord(block: block, sessionID: session_id ?? "", cwd: cwd ?? "", args: args ?? "", source: source, ts: date)
    }
}
