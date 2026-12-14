import Foundation

public struct ChannelSeat: Sendable, Equatable, Decodable {
    public enum State: String, Sendable, Decodable {
        case working, waiting, idle
    }

    public struct Task: Sendable, Equatable, Decodable {
        public var id: String
        public var title: String

        public init(id: String, title: String) {
            self.id = id
            self.title = title
        }
    }

    public struct Gate: Sendable, Equatable, Decodable {
        public var kind: String
        public var ask: Int?
        public var by: String?
        public var text: String?

        public init(kind: String, ask: Int? = nil, by: String? = nil, text: String? = nil) {
            self.kind = kind
            self.ask = ask
            self.by = by
            self.text = text
        }
    }

    public var channel: String
    public var handle: String
    public var folder: String
    public var pid: Int?
    public var session: String?
    public var running: Bool
    public var role: String?
    public var state: State?
    public var task: Task?
    public var gate: Gate?
    public var link: String?
    public var stale: Bool

    public init(
        channel: String, handle: String, folder: String, pid: Int? = nil, session: String? = nil, running: Bool = true,
        role: String? = nil, state: State? = nil, task: Task? = nil, gate: Gate? = nil, link: String? = nil, stale: Bool = false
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
        self.link = link
        self.stale = stale
    }

    private enum CodingKeys: String, CodingKey {
        case channel, handle, folder, pid, session, running, role, state, task, gate, link, stale
    }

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
        link = try c.decodeIfPresent(String.self, forKey: .link)
        stale = try c.decodeIfPresent(Bool.self, forKey: .stale) ?? false
    }

    public var needsPerson: Bool { state == .waiting && gate?.kind == "decision" }

    public var opens: ChannelsLink? { link.flatMap(ChannelsLink.init(_:)) }

    public var needsPersonHint: String {
        let question = gate?.ask.map { " (pergunta #\($0))" } ?? ""
        let opening = opens.map { "\($0.what) no Channels" } ?? "o Channels"
        return "Espera uma resposta sua no canal \(channel)\(question). Clique pra abrir \(opening)."
    }

    public var agentRole: AgentRole? { role.flatMap(AgentRole.init(rawValue:)) }
}

public struct ChannelsLink: Sendable, Equatable {
    public enum Target: Sendable, Equatable {
        case ask(Int)
        case task(String)
        case channel
    }

    public let url: URL
    public let target: Target

    public init?(_ text: String) {
        guard let match = text.wholeMatch(of: /kiwi:\/\/open\/[0-9a-f]{32}(?:\?(?:ask=([1-9][0-9]{0,14})|task=(T[1-9][0-9]{0,14})))?/),
            let url = URL(string: text)
        else { return nil }
        self.url = url
        if let ask = match.output.1.flatMap({ Int($0) }) {
            target = .ask(ask)
        } else if let task = match.output.2 {
            target = .task(String(task))
        } else {
            target = .channel
        }
    }

    public var what: String {
        switch target {
        case .ask(let number): "a pergunta #\(number)"
        case .task(let id): "a tarefa \(id)"
        case .channel: "o canal"
        }
    }

    public var says: String { "Abrir \(what) no Channels" }
}

public struct ChannelSeats: Sendable, Equatable {
    public var seats: [ChannelSeat]

    public init(seats: [ChannelSeat]) {
        self.seats = seats
    }

    public static let version = 1

    static let arguments = ["seat", "list", "--json"]

    public static func parse(_ result: CommandResult, onlyRunning: Bool = true) -> ChannelSeats? {
        guard result.succeeded, let data = result.stdout.data(using: .utf8),
            let file = try? JSONDecoder().decode(File.self, from: data), file.version == version
        else { return nil }
        return ChannelSeats(seats: onlyRunning ? file.seats.filter(\.running) : file.seats)
    }

    public func seat(of agent: Agent) -> ChannelSeat? {
        seats.first { $0.pid == agent.pid }
            ?? (agent.claudeSessionID.isEmpty ? nil : seats.first { $0.session == agent.claudeSessionID })
    }

    private struct File: Decodable {
        var version: Int
        var seats: [ChannelSeat]
    }
}

public struct LocalChannels: Sendable {
    public var kiwiPath: String?
    public var timeout: Duration
    let runner: any CommandRunner

    public init(kiwiPath: String? = LocalChannels.findKiwi(), timeout: Duration = .seconds(8), runner: any CommandRunner = ProcessRunner()) {
        self.kiwiPath = kiwiPath
        self.timeout = timeout
        self.runner = runner
    }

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
    static let channelSeatsCommand =
        #"PATH="$HOME/.kiwi/bin:$HOME/.local/bin:$HOME/.bun/bin:/usr/local/bin:/usr/bin:/bin:$PATH" kiwi "#
        + ChannelSeats.arguments.joined(separator: " ")

    public func channelSeats() async -> ChannelSeats? {
        ChannelSeats.parse(await ssh(config.linuxHost, Self.channelSeatsCommand, timeout: config.agentsListTimeout))
    }
}
