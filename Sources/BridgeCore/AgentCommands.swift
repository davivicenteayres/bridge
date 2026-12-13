import Foundation

// The Mac's side of two `pc-agents` commands in the WSL (T824, spec #689):
//
//   pc-agents rodar PROJETO ABA   opens a Rex tab ABA in session PROJETO, in ~/code/PROJETO, and runs the
//                                 `claude` line the Mac built from a preset. The line (and the Channels
//                                 invite, if any) come as JSON on stdin: {"cmd": "...", "convite": "..."}.
//                                 The snapshot keeps the line, so `restore` reopens it with `--resume`.
//   pc-agents soltar SESSÃO       an agent that moved to the Mac: closes its Rex tab and drops it from the
//                                 snapshot and the records, so `win down` + `win up` don't bring it back.
//                                 Refuses while that Claude session still runs.
//
// The JSON goes on ssh's stdin, never on a command line: no shell reads it, and the invite doesn't
// show in `ps` on the Mac or in the WSL.

/// Which agent to start on Windows, and with what.
public struct WindowsAgentLaunch: Sendable, Equatable {
    /// The folder under `~/code` in the WSL, and the Rex session's name (`side-project`, `work/web-server`).
    public var project: String
    /// The Rex tab's name (`b1`, `rev`).
    public var tab: String
    public var preset: Preset
    /// A Channels invite to paste once Claude is ready, as `win agente --convite` does.
    public var invite: String?
    /// Goes after the preset's arguments (`--resume ID`).
    public var extra: [String]

    public init(project: String, tab: String, preset: Preset, invite: String? = nil, extra: [String] = []) {
        self.project = project
        self.tab = tab
        self.preset = preset
        self.invite = invite
        self.extra = extra
    }

    /// What's wrong, in Portuguese, before anything goes over ssh.
    public var problem: String? {
        if let p = preset.problem { return p }
        if !Self.isValidProject(project) { return "Projeto inválido: \(project)" }
        if !Self.isValidTab(tab) { return "Nome de aba inválido: use letras, números, - e _ (até 30), sem - no começo." }
        return nil
    }

    /// A relative path under `~/code`: letters, digits, `.`, `_`, `-` and `/`, without `..` or empty parts,
    /// and no part starting with `-` (it would read as an option).
    static func isValidProject(_ s: String) -> Bool {
        let parts = s.split(separator: "/", omittingEmptySubsequences: false)
        guard !s.isEmpty, s.count <= 120,
            parts.allSatisfy({ !$0.isEmpty && $0 != "." && $0 != ".." && !$0.hasPrefix("-") })
        else { return false }
        return s.allSatisfy { $0.isASCII && ($0.isLetter || $0.isNumber || "._-/".contains($0)) }
    }

    static func isValidTab(_ s: String) -> Bool {
        !s.isEmpty && s.count <= 30 && !s.hasPrefix("-") && s.allSatisfy { $0.isASCII && ($0.isLetter || $0.isNumber || "_-".contains($0)) }
    }

    /// `{"cmd": …, "convite": …}`: what `pc-agents rodar` reads on stdin.
    var payload: Data {
        var object = ["cmd": preset.shellCommand(extra: extra)]
        if let invite, !invite.isEmpty { object["convite"] = invite }
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
        return (try? encoder.encode(object)) ?? Data()
    }
}

/// How `pc-agents soltar` answered.
public enum ReleaseOutcome: Sendable, Equatable {
    /// Tab closed and dropped from the snapshot and the records.
    case released
    /// That Claude session is still running on Windows: stop it first. Exit 3.
    case stillRunning
    /// Nothing on Windows knows that session (already released, or never ran there). Exit 4.
    case notFound
    case failed(String)
}

extension WindowsBridge {
    /// Exit codes `pc-agents soltar` uses besides 0.
    static let releaseStillRunning: Int32 = 3
    static let releaseNotFound: Int32 = 4

    /// The remote line for `pc-agents rodar`. The payload isn't on it: it goes on stdin.
    func startCommand(_ launch: WindowsAgentLaunch) -> String {
        "\(config.pcAgentsPath) rodar \(Preset.shellQuote(launch.project)) \(Preset.shellQuote(launch.tab))"
    }

    /// Starts an agent on Windows from a preset. `onLine` gets what `pc-agents` prints as it goes.
    /// Returns nil when it started, or what went wrong, in Portuguese.
    public func startAgent(_ launch: WindowsAgentLaunch, onLine: (@Sendable (String) -> Void)? = nil) async -> String? {
        if let problem = launch.problem { return problem }
        let result = await ssh(config.linuxHost, startCommand(launch), stdin: launch.payload, timeout: config.agentsTimeout, onLine: onLine)
        if result.succeeded { return nil }
        if result.exitCode == Self.sshConnectionFailed, !result.timedOut {
            return "O lado dos agentes do Windows não respondeu (ele está livre, sem os agentes ligados?)"
        }
        return ModeRun.failure("pc-agents rodar", result)
    }

    /// Takes an agent that moved to the Mac out of Windows, so code mode never reopens it there.
    public func releaseAgent(sessionID: String) async -> ReleaseOutcome {
        guard Self.isValidSessionID(sessionID) else { return .failed("Sessão inválida: \(sessionID)") }
        let result = await ssh(config.linuxHost, "\(config.pcAgentsPath) soltar \(sessionID)", timeout: config.agentsListTimeout)
        switch (result.timedOut, result.exitCode) {
        case (false, 0): return .released
        case (false, Self.releaseStillRunning): return .stillRunning
        case (false, Self.releaseNotFound): return .notFound
        case (false, Self.sshConnectionFailed): return .failed("O lado dos agentes do Windows não respondeu (ele está livre, sem os agentes ligados?)")
        default: return .failed(ModeRun.failure("pc-agents soltar", result))
        }
    }

    /// A Claude session id: letters, digits and `-` (a UUID), so it goes on the line unquoted.
    static func isValidSessionID(_ s: String) -> Bool {
        !s.isEmpty && s.count <= 64 && !s.hasPrefix("-") && s.allSatisfy { $0.isASCII && ($0.isLetter || $0.isNumber || $0 == "-") }
    }
}
