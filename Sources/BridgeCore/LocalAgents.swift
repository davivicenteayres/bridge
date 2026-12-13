import Foundation

/// The Claude Code agents running in Rex tabs on this Mac, the local side of `WindowsBridge.agents()`.
/// Reads only; changes nothing.
public struct LocalAgents: Sendable {
    /// The `rex` CLI. Nil when Rex isn't installed: the agents still list, without session and tab names.
    public var rexPath: String?
    public var timeout: Duration
    let runner: any CommandRunner

    public init(rexPath: String? = BridgeConfig.findRex(), timeout: Duration = .seconds(15), runner: any CommandRunner = ProcessRunner()) {
        self.rexPath = rexPath
        self.timeout = timeout
        self.runner = runner
    }

    /// Like the agents script of the WSL, with what macOS has: the environment comes from `ps eww`
    /// (there is no /proc), the folder from `lsof`, and the running time as `ps` prints it.
    /// One JSON object per agent, then `__end__` so we know the script got to the end.
    static let script = #"""
        set -uo pipefail
        REX="${1:-}"
        # -a: macOS's pgrep leaves its own ancestors out, which hides the agent that started the app.
        for pid in $(pgrep -a -u "$(id -u)" -x claude 2>/dev/null); do
          block=$(ps eww -o command= -p "$pid" 2>/dev/null | tr ' ' '\n' | sed -n 's/^REX_BLOCK=//p' | head -1)
          [ -n "$block" ] || continue
          cwd=$(lsof -a -p "$pid" -d cwd -Fn 2>/dev/null | sed -n 's/^n//p' | head -1)
          etime=$(ps -o etime= -p "$pid" 2>/dev/null | tr -d ' ')
          sid=""; wid=""; sess=""; win=""
          if [ -n "$REX" ]; then
            binsp=$("$REX" block inspect "$block" --json 2>/dev/null)
            sid=$(jq -r '.session_id // empty' <<<"$binsp" 2>/dev/null)
            wid=$(jq -r '.block.window_id // empty' <<<"$binsp" 2>/dev/null)
            if [ -n "$sid" ]; then
              sinsp=$("$REX" session inspect "$sid" --json 2>/dev/null)
              sess=$(jq -r '.session.label // .label // empty' <<<"$sinsp" 2>/dev/null)
              win=$(jq -r --arg w "$wid" '[(.windows // .session.windows // [])[] | select(.window_id == $w) | .label] | first // empty' <<<"$sinsp" 2>/dev/null)
            fi
          fi
          jq -cn --argjson pid "$pid" --arg block "$block" --arg cwd "$cwd" --arg etime "$etime" \
             --arg sid "$sid" --arg sess "$sess" --arg wid "$wid" --arg win "$win" \
             '{pid: $pid, block: $block, cwd: $cwd, etime: $etime,
               rex_session_id: $sid, rex_session: $sess, rex_window_id: $wid, rex_window: $win}'
        done
        echo __end__
        """#

    /// The agents running now on this Mac. Never throws: what failed goes in `problems`.
    public func agents() async -> AgentList {
        let checkedAt = Date()
        let result = await runner.run("/bin/bash", ["-c", Self.script, "kb-local-agents", rexPath ?? ""], timeout: timeout)
        var list = Self.parse(result)
        list.checkedAt = checkedAt
        return list
    }

    static func parse(_ result: CommandResult) -> AgentList {
        var agents: [Agent] = []
        var ended = false
        let decoder = JSONDecoder()
        for line in result.stdout.split(whereSeparator: \.isNewline) {
            if line == "__end__" { ended = true; continue }
            guard let raw = try? decoder.decode(RawLocalAgent.self, from: Data(line.utf8)) else { continue }
            agents.append(raw.agent)
        }
        var problems: [String] = []
        if !ended {
            var problem =
                result.timedOut
                ? "A lista de agentes do Mac passou do tempo"
                : "A lista de agentes do Mac veio pela metade (erro \(result.exitCode))"
            if let detail = WindowsBridge.firstLine(result.stderr) { problem += ": \(detail)" }
            problems.append(problem)
        }
        return AgentList(agents: agents, problems: problems)
    }

    /// `ps -o etime`: `[[dd-]hh:]mm:ss`.
    static func seconds(etime: String) -> Int? {
        var rest = Substring(etime)
        var days = 0
        if let dash = rest.firstIndex(of: "-") {
            guard let d = Int(rest[..<dash]) else { return nil }
            days = d
            rest = rest[rest.index(after: dash)...]
        }
        let parts = rest.split(separator: ":").compactMap { Int($0) }
        guard (2...3).contains(parts.count), parts.count == rest.split(separator: ":", omittingEmptySubsequences: false).count else { return nil }
        let hours = parts.count == 3 ? parts[0] : 0
        return ((days * 24 + hours) * 60 + parts[parts.count - 2]) * 60 + parts[parts.count - 1]
    }

    /// Shows the agent's tab in the Rex app on this Mac. Returns false when no Rex app took it.
    public func openInRex(_ agent: Agent) async -> Bool {
        guard let rex = rexPath, let session = agent.rexSessionID, !session.isEmpty else { return false }
        let list = await runner.run(rex, ["client", "ls", "--json"], timeout: .seconds(5))
        var args = ["session_id=\(session)"]
        if let window = agent.rexWindowID, !window.isEmpty { args.append("window_id=\(window)") }
        var ok = false
        for client in ModeRun.rexAppClients(list.stdout) {
            let result = await runner.run(rex, ["-C", client, "do", "session.select"] + args, timeout: .seconds(10))
            ok = ok || result.succeeded
        }
        return ok
    }
}

/// The JSON the local script prints.
private struct RawLocalAgent: Decodable {
    var pid: Int
    var block: String
    var cwd: String?
    var etime: String?
    var rex_session_id: String?
    var rex_session: String?
    var rex_window_id: String?
    var rex_window: String?

    var agent: Agent {
        func nonEmpty(_ s: String?) -> String? { s.flatMap { $0.isEmpty ? nil : $0 } }
        // On the Mac `ccd` leaves no record of its words; the role comes from the tab name it set.
        return Agent(
            pid: pid, block: block, claudeSessionID: "", cwd: cwd ?? "", args: "",
            runningSeconds: etime.flatMap(LocalAgents.seconds(etime:)),
            rexSessionID: nonEmpty(rex_session_id), rexSession: nonEmpty(rex_session),
            rexWindowID: nonEmpty(rex_window_id), rexWindow: nonEmpty(rex_window))
    }
}
