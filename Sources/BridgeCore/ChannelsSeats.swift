import Foundation

/// One agent session as Kiwi Channels sees it: which member of which channel a process is, and what
/// it is doing there. It comes from `kiwi seat list --json` (the contract of the T965 task), which
/// reads without marking anything as read and runs outside any agent session.
public struct ChannelSeat: Sendable, Equatable, Decodable {
    public enum State: String, Sendable, Decodable {
        case working, waiting, idle
    }

    public struct Task: Sendable, Equatable, Decodable {
        /// `T7`, as the channel shows it.
        public var id: String
        public var title: String

        public init(id: String, title: String) {
            self.id = id
            self.title = title
        }
    }

    /// What a waiting agent waits on. `decision` is a question to a person; the other kinds (a check,
    /// a lease, another agent, time) need nobody.
    public struct Gate: Sendable, Equatable, Decodable {
        public var kind: String
        /// The number of the question, when it waits on a person's decision.
        public var ask: Int?
        /// Who answers it.
        public var by: String?
        /// The channel's own words for it (`a decision from owner (#12)`).
        public var text: String?

        public init(kind: String, ask: Int? = nil, by: String? = nil, text: String? = nil) {
            self.kind = kind
            self.ask = ask
            self.by = by
            self.text = text
        }
    }

    /// The channel's name on that computer.
    public var channel: String
    /// The member's name in the channel, without the `@`.
    public var handle: String
    public var folder: String
    public var pid: Int?
    /// The harness' own session id (Claude Code's, for a Claude agent).
    public var session: String?
    /// True when Channels checked that `pid` is still the process that took the seat.
    public var running: Bool
    /// The personality's role in the channel (`builder`, `bug-hunter`…).
    public var role: String?
    /// Nil when the channel didn't say (see `stale`) or the member left it.
    public var state: State?
    public var task: Task?
    public var gate: Gate?
    /// The session runs but its channel didn't answer, so there is no state to show.
    public var stale: Bool

    public init(
        channel: String, handle: String, folder: String, pid: Int? = nil, session: String? = nil, running: Bool = true,
        role: String? = nil, state: State? = nil, task: Task? = nil, gate: Gate? = nil, stale: Bool = false
    ) {
        self.channel = channel
        self.handle = handle
        self.folder = folder
        self.pid = pid
        self.session = session
        self.running = running
        self.role = role
        self.state = state
        self.task = task
        self.gate = gate
        self.stale = stale
    }

    private enum CodingKeys: String, CodingKey {
        case channel, handle, folder, pid, session, running, role, state, task, gate, stale
    }

    /// A state this app doesn't know (a newer Channels) reads as "didn't say", not as an error.
    public init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        channel = try c.decode(String.self, forKey: .channel)
        handle = try c.decode(String.self, forKey: .handle)
        folder = try c.decodeIfPresent(String.self, forKey: .folder) ?? ""
        pid = try c.decodeIfPresent(Int.self, forKey: .pid)
        session = try c.decodeIfPresent(String.self, forKey: .session)
        running = try c.decodeIfPresent(Bool.self, forKey: .running) ?? false
        role = try c.decodeIfPresent(String.self, forKey: .role)
        state = (try c.decodeIfPresent(String.self, forKey: .state)).flatMap(State.init(rawValue:))
        task = try c.decodeIfPresent(Task.self, forKey: .task)
        gate = try c.decodeIfPresent(Gate.self, forKey: .gate)
        stale = try c.decodeIfPresent(Bool.self, forKey: .stale) ?? false
    }

    /// It waits on a person: the "precisa de você" of the design.
    public var needsPerson: Bool { state == .waiting && gate?.kind == "decision" }

    /// The role as the Bridge knows it, for the character. Nil for a role of the channel's own.
    public var agentRole: AgentRole? { role.flatMap(AgentRole.init(rawValue:)) }
}

/// The seats of one computer. `nil` from the readers below means "no Channels here": no `kiwi`, an
/// older `kiwi` without the command, a format this app doesn't know, or no answer in time. That is
/// never a problem to show: the Bridge works without Channels.
public struct ChannelSeats: Sendable, Equatable {
    public var seats: [ChannelSeat]

    public init(seats: [ChannelSeat]) {
        self.seats = seats
    }

    /// The format this app reads (`version` in the output).
    public static let version = 1

    /// The command, the same on the Mac and inside the WSL.
    static let arguments = ["seat", "list", "--json"]

    /// Reads what `kiwi seat list --json` printed. Nil when it isn't the format this app knows.
    public static func parse(_ result: CommandResult) -> ChannelSeats? {
        guard result.succeeded, let data = result.stdout.data(using: .utf8),
              let file = try? JSONDecoder().decode(File.self, from: data), file.version == version
        else { return nil }
        return ChannelSeats(seats: file.seats.filter(\.running))
    }

    /// The seat of an agent: the same process, or else the same session of the harness (the one the
    /// Windows side knows; on the Mac only the process is known).
    public func seat(of agent: Agent) -> ChannelSeat? {
        seats.first { $0.pid == agent.pid }
            ?? (agent.claudeSessionID.isEmpty ? nil : seats.first { $0.session == agent.claudeSessionID })
    }

    private struct File: Decodable {
        var version: Int
        var seats: [ChannelSeat]
    }
}

/// Asks the `kiwi` of this Mac. Reads only.
public struct LocalChannels: Sendable {
    /// The `kiwi` CLI. Nil when Channels isn't installed.
    public var kiwiPath: String?
    public var timeout: Duration
    let runner: any CommandRunner

    public init(kiwiPath: String? = LocalChannels.findKiwi(), timeout: Duration = .seconds(8), runner: any CommandRunner = ProcessRunner()) {
        self.kiwiPath = kiwiPath
        self.timeout = timeout
        self.runner = runner
    }

    /// A GUI app doesn't get the shell's PATH, so look where the installer puts it.
    public static func findKiwi() -> String? {
        let home = FileManager.default.homeDirectoryForCurrentUser.path
        return ["\(home)/.kiwi/bin/kiwi", "/opt/homebrew/bin/kiwi", "/usr/local/bin/kiwi"]
            .first { FileManager.default.isExecutableFile(atPath: $0) }
    }

    public func seats() async -> ChannelSeats? {
        guard let kiwi = kiwiPath else { return nil }
        return ChannelSeats.parse(await runner.run(kiwi, ChannelSeats.arguments, timeout: timeout))
    }
}

extension WindowsBridge {
    /// The `kiwi` of the WSL, on the same PATH the agents script uses. Reads only.
    static let channelSeatsCommand =
        #"PATH="$HOME/.kiwi/bin:$HOME/.local/bin:$HOME/.bun/bin:/usr/local/bin:/usr/bin:/bin:$PATH" kiwi "#
        + ChannelSeats.arguments.joined(separator: " ")

    /// The seats of the agents in the WSL. Nil when Channels isn't there or the Linux didn't answer.
    public func channelSeats() async -> ChannelSeats? {
        ChannelSeats.parse(await ssh(config.linuxHost, Self.channelSeatsCommand, timeout: config.agentsListTimeout))
    }
}
