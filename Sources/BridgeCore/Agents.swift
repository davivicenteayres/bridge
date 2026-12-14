import Foundation

public struct Agent: Sendable, Codable, Equatable, Identifiable {
    public var pid: Int
    public var block: String
    public var claudeSessionID: String
    public var cwd: String
    public var args: String
    public var source: String?
    public var runningSeconds: Int?
    public var rexSessionID: String?
    public var rexSession: String?
    public var rexWindowID: String?
    public var rexWindow: String?

    public var id: String { block }

    public var project: String {
        if isWindowsPath {
            let parts = cwd.split(whereSeparator: { $0 == "\\" || $0 == "/" })
            if parts.count >= 5, parts[1].lowercased() == "users", parts[3].lowercased() == "code" {
                return parts[4...].joined(separator: "/")
            }
            return parts.count > 1 ? parts.last.map(String.init) ?? cwd : cwd
        }
        let parts = cwd.split(separator: "/", omittingEmptySubsequences: true)
        if parts.count >= 4, parts[0] == "home", parts[2] == "code" {
            return parts[3...].joined(separator: "/")
        }
        return parts.last.map(String.init) ?? cwd
    }

    public var isWindowsPath: Bool {
        let chars = Array(cwd)
        return chars.count >= 3 && chars[0].isASCII && chars[0].isLetter && chars[1] == ":" && chars[2] == "\\"
    }

    public static let windowsSessionPrefix = "win-bg:"

    public init?(windowsSession session: BackgroundSession) {
        guard session.kind == .background, let sessionID = session.sessionID, session.state != .failed, session.state != .stopped
        else { return nil }
        self.init(
            pid: session.pid ?? 0, block: Self.windowsSessionPrefix + (session.shortID ?? sessionID), claudeSessionID: sessionID,
            cwd: session.cwd, args: "", source: "claude --bg", rexWindow: session.name)
    }

    public var displayCwd: String {
        let parts = cwd.split(separator: "/", omittingEmptySubsequences: true)
        guard parts.count >= 2, parts[0] == "home" || parts[0] == "Users" else { return cwd }
        return parts.count == 2 ? "~" : "~/" + parts[2...].joined(separator: "/")
    }

    public init(
        pid: Int, block: String, claudeSessionID: String, cwd: String, args: String,
        source: String? = nil, runningSeconds: Int? = nil,
        rexSessionID: String? = nil, rexSession: String? = nil, rexWindowID: String? = nil, rexWindow: String? = nil
    ) {
        self.pid = pid
        self.block = block
        self.claudeSessionID = claudeSessionID
        self.cwd = cwd
        self.args = args
        self.source = source
        self.runningSeconds = runningSeconds
        self.rexSessionID = rexSessionID
        self.rexSession = rexSession
        self.rexWindowID = rexWindowID
        self.rexWindow = rexWindow
    }
}

public struct AgentGroup: Sendable, Equatable, Identifiable {
    public var rexSessionID: String?
    public var name: String
    public var agents: [Agent]

    public var id: String { rexSessionID ?? "name:\(name)" }
}

public struct AgentList: Sendable, Equatable {
    public var agents: [Agent]
    public var problems: [String]
    public var checkedAt: Date

    public init(agents: [Agent], problems: [String] = [], checkedAt: Date = Date()) {
        self.agents = agents
        self.problems = problems
        self.checkedAt = checkedAt
    }

    public var groups: [AgentGroup] {
        var order: [String] = []
        var byKey: [String: AgentGroup] = [:]
        for agent in agents {
            let name = agent.rexSession.flatMap { $0.isEmpty ? nil : $0 } ?? agent.project
            let sessionID = agent.rexSessionID.flatMap { $0.isEmpty ? nil : $0 }
            let key = sessionID ?? "name:\(name)"
            if byKey[key] == nil {
                order.append(key)
                byKey[key] = AgentGroup(rexSessionID: sessionID, name: name, agents: [])
            }
            byKey[key]!.agents.append(agent)
        }
        return order.compactMap { byKey[$0] }
            .map { group in
                var g = group
                g.agents.sort { ($0.rexWindow ?? $0.args, $0.pid) < ($1.rexWindow ?? $1.args, $1.pid) }
                return g
            }
            .sorted { $0.name.localizedStandardCompare($1.name) == .orderedAscending }
    }
}

extension WindowsBridge {
    static let agentsScript = #"""
        set -uo pipefail
        export PATH="$HOME/.local/bin:$HOME/.bun/bin:$HOME/.kiwi/bin:/usr/local/bin:/usr/bin:/bin:$PATH"
        STATE="${XDG_STATE_HOME:-$HOME/.local/state}/pc-agents"
        safe() { printf '%s' "$1" | tr -c 'A-Za-z0-9._-' '_'; }
        for pid in $(pgrep -u "$(id -u)" -x claude 2>/dev/null); do
          env=$(tr '\0' '\n' < "/proc/$pid/environ" 2>/dev/null) || continue
          block=$(printf '%s\n' "$env" | sed -n 's/^REX_BLOCK=//p' | head -1)
          [ -n "$block" ] || continue
          rec="$STATE/blocks/$(safe "$block").json"
          [ -f "$rec" ] || continue
          args=$(printf '%s\n' "$env" | sed -n 's/^CCD_ARGS=//p' | head -1)
          cwd=$(readlink "/proc/$pid/cwd" 2>/dev/null)
          elapsed=$(ps -o etimes= -p "$pid" 2>/dev/null | tr -d ' ')
          binsp=$(rex block inspect "$block" --json 2>/dev/null)
          sid=$(jq -r '.session_id // empty' <<<"$binsp" 2>/dev/null)
          wid=$(jq -r '.block.window_id // empty' <<<"$binsp" 2>/dev/null)
          sess=""; win=""
          if [ -n "$sid" ]; then
            sinsp=$(rex session inspect "$sid" --json 2>/dev/null)
            sess=$(jq -r '.session.label // .label // empty' <<<"$sinsp" 2>/dev/null)
            win=$(jq -r --arg w "$wid" '[(.windows // .session.windows // [])[] | select(.window_id == $w) | .label] | first // empty' <<<"$sinsp" 2>/dev/null)
          fi
          jq -c --argjson pid "$pid" --arg cwd "$cwd" --arg args "$args" --arg el "${elapsed:-}" \
             --arg sid "$sid" --arg sess "$sess" --arg wid "$wid" --arg win "$win" \
             '{pid: $pid, block, session_id, cwd: (if $cwd != "" then $cwd else .cwd end),
               args: (if $args != "" then $args else .args end), source,
               elapsed_s: (if $el != "" then ($el|tonumber) else null end),
               rex_session_id: $sid, rex_session: $sess, rex_window_id: $wid, rex_window: $win}' "$rec"
        done
        echo __end__
        """#

    public static var agentsCommand: String {
        "printf %s \(Data(agentsScript.utf8).base64EncodedString()) | base64 -d | bash"
    }

    public func agents() async -> AgentList {
        let checkedAt = Date()
        let result = await ssh(config.linuxHost, Self.agentsCommand, timeout: config.agentsListTimeout)
        var list = Self.parseAgents(result)
        list.checkedAt = checkedAt
        return list
    }

    static func parseAgents(_ result: CommandResult) -> AgentList {
        if result.timedOut || result.exitCode == sshConnectionFailed {
            return AgentList(agents: [], problems: ["O lado dos agentes do Windows não respondeu (ssh win). O Windows está livre?"])
        }
        var agents: [Agent] = []
        var problems: [String] = []
        var ended = false
        let decoder = JSONDecoder()
        for line in result.stdout.split(whereSeparator: \.isNewline) {
            if line == "__end__" { ended = true; continue }
            guard let raw = try? decoder.decode(RawAgent.self, from: Data(line.utf8)) else { continue }
            agents.append(raw.agent)
        }
        if !ended {
            var problem = "A lista de agentes veio pela metade (erro \(result.exitCode))"
            if let detail = firstLine(result.stderr) { problem += ": \(detail)" }
            problems.append(problem)
        }
        return AgentList(agents: agents, problems: problems)
    }

    public func openInRex(_ agent: Agent) async -> Bool {
        guard let rex = config.rexPath, let session = agent.rexSessionID, !session.isEmpty else { return false }
        let server = ["-S", config.rexHost]
        let list = await runner.run(rex, server + ["client", "ls", "--json"], timeout: .seconds(5))
        var args = ["session_id=\(session)"]
        if let window = agent.rexWindowID, !window.isEmpty { args.append("window_id=\(window)") }
        var ok = false
        for client in ModeRun.rexAppClients(list.stdout) {
            let result = await runner.run(rex, server + ["-C", client, "do", "session.select"] + args, timeout: .seconds(10))
            ok = ok || result.succeeded
        }
        return ok
    }
}

private struct RawAgent: Decodable {
    var pid: Int
    var block: String
    var session_id: String
    var cwd: String?
    var args: String?
    var source: String?
    var elapsed_s: Int?
    var rex_session_id: String?
    var rex_session: String?
    var rex_window_id: String?
    var rex_window: String?

    var agent: Agent {
        func nonEmpty(_ s: String?) -> String? { s.flatMap { $0.isEmpty ? nil : $0 } }
        return Agent(
            pid: pid, block: block, claudeSessionID: session_id, cwd: cwd ?? "", args: args ?? "",
            source: nonEmpty(source), runningSeconds: elapsed_s,
            rexSessionID: nonEmpty(rex_session_id), rexSession: nonEmpty(rex_session),
            rexWindowID: nonEmpty(rex_window_id), rexWindow: nonEmpty(rex_window))
    }
}
