import Foundation

public struct WindowsAgentLaunch: Sendable, Equatable {
    public var project: String
    public var tab: String
    public var preset: Preset
    public var invite: String?
    public var extra: [String]

    public init(project: String, tab: String, preset: Preset, invite: String? = nil, extra: [String] = []) {
        self.project = project
        self.tab = tab
        self.preset = preset
        self.invite = invite
        self.extra = extra
    }

    public var problem: String? {
        if let p = preset.problem { return p }
        if !Self.isValidProject(project) { return "Projeto inválido: \(project)" }
        if !Self.isValidTab(tab) { return "Nome de aba inválido: use letras, números, - e _ (até 30), sem - no começo." }
        return nil
    }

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

    var payload: Data {
        var object = ["cmd": preset.shellCommand(extra: extra)]
        if let invite, !invite.isEmpty { object["convite"] = invite }
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
        return (try? encoder.encode(object)) ?? Data()
    }
}

public enum ReleaseOutcome: Sendable, Equatable {
    case released
    case stillRunning
    case notFound
    case failed(String)
}

extension WindowsBridge {
    static let releaseStillRunning: Int32 = 3
    static let releaseNotFound: Int32 = 4

    func startCommand(_ launch: WindowsAgentLaunch) -> String {
        "\(config.pcAgentsPath) rodar \(Preset.shellQuote(launch.project)) \(Preset.shellQuote(launch.tab))"
    }

    public func startAgent(_ launch: WindowsAgentLaunch, onLine: (@Sendable (String) -> Void)? = nil) async -> String? {
        if let problem = launch.problem { return problem }
        let result = await ssh(config.linuxHost, startCommand(launch), stdin: launch.payload, timeout: config.agentsTimeout, onLine: onLine)
        if result.succeeded { return nil }
        if result.exitCode == Self.sshConnectionFailed, !result.timedOut {
            return "O lado dos agentes do Windows não respondeu (ele está livre, sem os agentes ligados?)"
        }
        return ModeRun.failure("pc-agents rodar", result)
    }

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

    static func isValidSessionID(_ s: String) -> Bool {
        !s.isEmpty && s.count <= 64 && !s.hasPrefix("-") && s.allSatisfy { $0.isASCII && ($0.isLetter || $0.isNumber || $0 == "-") }
    }
}
