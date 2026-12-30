import Foundation

public protocol EloMac: Sendable {
    var bridgeVersion: String { get }
    var parkWait: Duration { get }
    func host() async -> MacHostState
    func sessions() async -> BackgroundSessionList
    func seats() async -> ChannelSeats?
    func history() async -> GameHistory
    func settings() async -> MacSettings
    func stuck() async -> [CrossingRecord]
}

public enum EloOut {
    public struct MacStatus: Sendable, Equatable, Encodable {
        public var bridge: String
        public var onPower: Bool?
        public var lidOpen: Bool?
        public var externalDisplay: Bool?
        public var memoryUsedBytes: UInt64
        public var memoryTotalBytes: UInt64
        public var availableBytes: UInt64
        public var parkWaitSeconds: Int

        public init(bridge: String, host: MacHostState, parkWait: Duration) {
            self.bridge = bridge
            onPower = host.onPower
            lidOpen = host.lidOpen
            externalDisplay = host.externalDisplay
            memoryUsedBytes = host.memory.usedBytes
            memoryTotalBytes = host.memory.totalBytes
            availableBytes = host.availableBytes
            parkWaitSeconds = Int(parkWait.components.seconds)
        }
    }

    public struct Session: Sendable, Equatable, Encodable {
        public var session: String?
        public var shortID: String?
        public var name: String?
        public var folder: String
        public var kind: String
        public var state: String
        public var startedAt: Date

        public init(_ session: BackgroundSession) {
            self.session = session.sessionID
            shortID = session.shortID
            name = session.name
            folder = Elo.folderName(session.cwd)
            kind =
                switch session.kind {
                case .background: "background"
                case .interactive: "terminal"
                case .other: "other"
                }
            state =
                switch session.shown {
                case .ready: "ready"
                case .working: "working"
                case .waiting: "waiting"
                case .needsYou: "needsYou"
                case .asleep: "asleep"
                case .stopped: "stopped"
                case .failed: "failed"
                case .unknown: "unknown"
                }
            startedAt = session.startedAt
        }
    }

    public struct Sessions: Sendable, Equatable, Encodable {
        public var sessions: [Session]
        public var problem: String?
    }

    public struct Seat: Sendable, Equatable, Encodable {
        public struct Task: Sendable, Equatable, Encodable {
            public var id: String
            public var title: String
        }

        public var channel: String
        public var handle: String
        public var role: String?
        public var state: String?
        public var task: Task?
        public var needsPerson: Bool
        public var session: String?
        public var running: Bool

        public init(_ seat: ChannelSeat) {
            channel = seat.channel
            handle = seat.handle
            role = seat.role
            state = seat.state?.rawValue
            task = seat.task.map { Task(id: $0.id, title: $0.title) }
            needsPerson = seat.needsPerson
            session = seat.session
            running = seat.running
        }
    }

    public struct Seats: Sendable, Equatable, Encodable {
        public var channels: Bool
        public var seats: [Seat]
    }

    public struct GameAgent: Sendable, Equatable, Encodable {
        public var name: String
        public var project: String
        public var state: String
    }

    public struct GameSession: Sendable, Equatable, Encodable {
        public var id: String
        public var startedAt: Date
        public var endedAt: Date?
        public var endedWithoutRestore: Bool
        public var agents: [GameAgent]

        public init(_ session: GameModeSession) {
            id = session.id
            startedAt = session.startedAt
            endedAt = session.endedAt
            endedWithoutRestore = session.endedWithoutRestore
            agents = session.agents.map {
                GameAgent(name: $0.agent.sessionName ?? $0.agent.project, project: $0.agent.project, state: $0.state.rawValue)
            }
        }
    }

    public struct Stuck: Sendable, Equatable, Encodable {
        public var agent: String
        public var session: String
        public var lastStep: String?
        public var partlyUndone: Bool
        public var seconds: Int

        public init(_ record: CrossingRecord, now: Date) {
            agent = record.agent.handle
            session = record.agent.sessionID
            lastStep = record.lastStepDone?.title
            partlyUndone = record.partlyUndone
            seconds = Swift.max(0, Int(now.timeIntervalSince(record.startedAt)))
        }
    }

    public struct StuckCrossings: Sendable, Equatable, Encodable {
        public var crossings: [Stuck]
    }

    public struct History: Sendable, Equatable, Encodable {
        public var sessions: [GameSession]
        public var problems: [String]
    }

    struct Hello: Encodable {
        let elo = Elo.version
        let type = "hello"
        let side = "mac"
        var bridge: String
        var actions: [Elo.Action]
    }

    struct Bye: Encodable {
        let elo = Elo.version
        let type = "bye"
        var reason: String
    }

    struct Response<R: Encodable>: Encodable {
        let elo = Elo.version
        let type = "response"
        var id: String?
        var ok: Bool
        var result: R?
        var error: Elo.Failure?
    }

    struct Nothing: Encodable {}

    static func line(_ value: some Encodable) -> String {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
        encoder.dateEncodingStrategy = .iso8601
        do {
            return String(decoding: try encoder.encode(value), as: UTF8.self)
        } catch {
            // Our own result types always encode; if one ever doesn't, the Windows still gets an answer.
            return #"{"elo":1,"type":"response","ok":false,"error":{"code":"failed","message":"O Mac não conseguiu montar a resposta."}}"#
        }
    }

    static func ok(_ id: String, _ result: some Encodable) -> String {
        line(Response(id: id, ok: true, result: result, error: nil))
    }

    static func failure(_ id: String?, _ failure: Elo.Failure) -> String {
        line(Response<Nothing>(id: id, ok: false, result: nil, error: failure))
    }
}

public actor EloConversation {
    public struct Reply: Sendable, Equatable {
        public var lines: [String]
        public var close: Bool

        public init(_ lines: [String], close: Bool = false) {
            self.lines = lines
            self.close = close
        }
    }

    public static let served: [Elo.Action] = [.macStatus, .macSessions, .macSeats, .macHistory, .macStuck, .macSettings, .eloPing]

    let mac: any EloMac
    let moves: EloMoves?
    let sessions: (any EloSessions)?
    let keys: EloKeyStore
    let pairings: EloPairings?
    let builds: BuildApprovals?
    let computer: HomeComputer?
    private var saidWho = false
    let now: @Sendable () -> Date
    var nonces = EloNonces()
    private var greeted = false
    private var badLines = 0
    public private(set) var windowsBridge: String?

    public init(
        mac: any EloMac, moves: EloMoves? = nil, sessions: (any EloSessions)? = nil, keys: EloKeyStore = EloKeyStore(),
        pairings: EloPairings? = nil, builds: BuildApprovals? = nil, computer: HomeComputer? = nil,
        now: @escaping @Sendable () -> Date = { Date() }
    ) {
        self.mac = mac
        self.moves = moves
        self.sessions = sessions
        self.keys = keys
        self.pairings = pairings
        self.builds = builds
        self.computer = computer
        self.now = now
    }

    public nonisolated func opening() -> String {
        EloOut.line(
            EloOut.Hello(
                bridge: mac.bridgeVersion,
                actions: Self.served + (moves == nil ? [] : Self.movesServed) + (sessions == nil ? [] : Self.sessionsServed)
                    + (builds?.serving == true ? Self.buildsServed : []) + (pairings == nil ? [] : [.eloPair]) + (computer == nil ? [] : [.eloComputer])))
    }

    public func receive(_ line: String, emit: (@Sendable (String) -> Void)? = nil) async -> Reply {
        switch Elo.parse(line) {
        case .otherVersion:
            return Reply([EloOut.line(EloOut.Bye(reason: "version"))], close: true)
        case .invalid(let id, let failure):
            return bad(id, failure)
        case .hello(let bridge):
            guard !greeted else { return bad(nil, .notJSON) }
            greeted = true
            windowsBridge = bridge
            badLines = 0
            return Reply([])
        case .request(let request):
            guard greeted else { return bad(request.id, .notGreeted) }
            badLines = 0
            return Reply([await answer(request, emit: emit)])
        }
    }

    private func bad(_ id: String?, _ failure: Elo.Failure) -> Reply {
        badLines += 1
        let answer = EloOut.failure(id, failure)
        guard badLines >= Elo.maxBadLines else { return Reply([answer]) }
        return Reply([answer, EloOut.line(EloOut.Bye(reason: "bad_messages"))], close: true)
    }

    private func answer(_ request: Elo.Request, emit: (@Sendable (String) -> Void)?) async -> String {
        let id = request.id
        var approved: Elo.Checked?
        if request.command.action.changesTheMac {
            switch await approval(request) {
            case .failure(let refusal): return EloOut.failure(id, refusal)
            case .success(let checked): approved = checked
            }
        }
        switch request.command {
        case .macStatus:
            if !saidWho { _ = computer?.hear(nil) }
            return EloOut.ok(id, EloOut.MacStatus(bridge: mac.bridgeVersion, host: await mac.host(), parkWait: mac.parkWait))
        case .macSessions:
            let list = await mac.sessions()
            return EloOut.ok(id, EloOut.Sessions(sessions: list.sessions.map(EloOut.Session.init), problem: list.problem.map { _ in Elo.sessionsUnread }))
        case .macSeats:
            let seats = await mac.seats()
            return EloOut.ok(id, EloOut.Seats(channels: seats != nil, seats: (seats?.seats ?? []).map(EloOut.Seat.init)))
        case .eloPing:
            return EloOut.ok(id, EloOut.Nothing())
        case .macHistory:
            let history = await mac.history()
            return EloOut.ok(
                id, EloOut.History(sessions: history.sessions.map(EloOut.GameSession.init), problems: history.problems.isEmpty ? [] : [Elo.historyUnread]))
        case .macStuck:
            let at = now()
            return EloOut.ok(id, EloOut.StuckCrossings(crossings: await mac.stuck().map { EloOut.Stuck($0, now: at) }))
        case .macSettings:
            return EloOut.ok(id, EloOut.Settings(await mac.settings(), windowsHello: keys.key(named: EloOut.WindowsHello.keyName)))
        case .macPresets, .sessionStart, .sessionStop, .sessionMessage:
            return await sessionsAnswer(request, approved: approved)
        case .eloChallenge(let asked):
            return await challenge(id, asked)
        case .macPark, .macResume, .crossingToWindows, .crossingToMac, .crossingToWindowsBatch:
            return await move(request, emit: emit)
        case .eloPair(let pair):
            return await paired(id, pair)
        case .eloComputer(let said):
            guard let computer else { return EloOut.failure(id, .notServed) }
            saidWho = true
            return EloOut.ok(id, Elo.OfComputer(computer: computer.hear(said.computer)))
        case .buildPending, .buildApprove, .buildDeny:
            return buildsAnswer(id, request.command)
        }
    }
}
