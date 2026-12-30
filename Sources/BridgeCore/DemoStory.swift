import Foundation

public struct DemoStory: Sendable, Equatable, Decodable {
    public struct Seat: Sendable, Equatable, Decodable {
        public var handle: String
        public var role: String?
        public var state: ChannelSeat.State?
        public var task: ChannelSeat.Task?
        public var gate: ChannelSeat.Gate?
    }

    public struct Session: Sendable, Equatable, Decodable {
        public var short: String?
        public var session: String
        public var name: String
        public var project: String
        public var kind: String
        public var state: String
        public var pid: Int?
        public var minutes: Double
        public var seat: Seat?
        public var more: Bool?
    }

    public struct Return: Sendable, Equatable, Decodable {
        public var name: String
        public var project: String
        public var short: String
        public var state: ReturnState
    }

    public struct Freeing: Sendable, Equatable, Decodable {
        public var id: String
        public var startedMinutes: Double
        public var endedMinutes: Double?
        public var gaveUp: Bool?
        public var agents: [Return]
    }

    public struct Build: Sendable, Equatable, Decodable {
        public var request: String?
        public var seq: Int
        public var from: String
        public var repo: String
        public var command: String
        public var task: String
        public var commit: String
        public var branch: String?
        public var subject: String?
        public var argv: [String]?
        public var waitSeconds: Double?
        public var minutesAgo: Double?
        public var exitCode: Int32?
        public var seconds: Double?
        public var log: [String]?
        public var refused: String?
    }

    public struct Settings: Sendable, Equatable, Decodable {
        public var liveCrossing: Bool
        public var stayHere: [String]
        public var projectFolders: [String: String]
    }

    public struct Requests: Sendable, Equatable, Decodable {
        public var serving: [String]
        public var pending: Build
        public var done: [Build]
    }

    public var mac: [Session]
    public var windows: [Session]
    public var history: [Freeing]?
    public var requests: Requests?
    public var macSettings: Settings?

    public init(
        mac: [Session] = [], windows: [Session] = [], history: [Freeing]? = nil, requests: Requests? = nil, macSettings: Settings? = nil
    ) {
        self.mac = mac
        self.windows = windows
        self.history = history
        self.requests = requests
        self.macSettings = macSettings
    }

    public var liveCrossing: Bool { macSettings?.liveCrossing ?? false }

    public func stayHere(at date: Date) -> StayHereList {
        var list = StayHereList()
        for name in macSettings?.stayHere ?? [] { _ = list.add(Self.folder(name, on: .mac), at: date) }
        return list
    }

    public var projectFolders: [String: String] {
        (macSettings?.projectFolders ?? [:]).mapValues { Self.folder($0, on: .mac) }
    }

    public static let failedFlag = "--demo-failed"
    public static let readyFlag = "--demo-ready"
    public static let namesFlag = "--demo-names"
    public static let alikeName = "loja-de-bicicletas-painel-novo-b"
    static let ready = "ready"

    public func told(by arguments: [String]) -> DemoStory {
        var story = self
        if arguments.contains(Self.failedFlag) {
            for index in story.windows.indices where story.windows[index].pid == nil { story.windows[index].state = "failed" }
        }
        if arguments.contains(Self.readyFlag) {
            for index in story.windows.indices where story.windows[index].state == "blocked" {
                story.windows[index].state = Self.ready
                story.windows[index].seat = nil
            }
        }
        if arguments.contains(Self.namesFlag) {
            for index in story.windows.indices {
                story.windows[index].name = Self.alikeName + String(index + 1)
                story.windows[index].more = nil
            }
        }
        return story
    }

    public static let fileName = "demo-story"

    public static func load(_ url: URL?) -> DemoStory {
        guard let url, let data = try? Data(contentsOf: url) else { return DemoStory() }
        return (try? JSONDecoder().decode(DemoStory.self, from: data)) ?? DemoStory()
    }

    public static func folder(_ project: String, on device: SessionDevice) -> String {
        switch device {
        case .mac: "/Users/dev/code/\(project)"
        case .windows: #"C:\Users\dev\code\"# + project
        }
    }

    public func told(on device: SessionDevice) -> [Session] {
        (device == .mac ? mac : windows).filter { $0.more != true }
    }

    public func sessions(on device: SessionDevice, now: Date) -> [BackgroundSession] {
        told(on: device).map { told in
            let state = told.state == Self.ready ? .fresh : BackgroundSession.State(told.state)
            let status: BackgroundSession.Status? =
                switch (told.pid, state) {
                case (nil, _): nil
                case (_, .working): .busy
                case (_, .blocked): .waiting
                default: .idle
                }
            return BackgroundSession(
                shortID: told.short, sessionID: told.session, name: told.name, cwd: Self.folder(told.project, on: device),
                kind: BackgroundSession.Kind(told.kind), state: state, pid: told.pid, status: status,
                startedAt: now.addingTimeInterval(-told.minutes * 60))
        }
    }

    public func seats(on device: SessionDevice) -> [ChannelSeat] {
        told(on: device).compactMap { told in
            guard let seat = told.seat, let pid = told.pid else { return nil }
            return ChannelSeat(
                channel: told.project, handle: seat.handle, folder: Self.folder(told.project, on: device), pid: pid,
                session: told.session, role: seat.role, state: seat.state, task: seat.task, gate: seat.gate)
        }
    }

    public func agents(on device: SessionDevice, now: Date) -> [Agent] {
        sessions(on: device, now: now).filter(\.isAlive).compactMap { Agent(session: $0, on: device) }
    }

    public func freeings(now: Date) -> [GameModeSession] {
        (history ?? []).map { freeing in
            GameModeSession(
                id: freeing.id, startedAt: now.addingTimeInterval(-freeing.startedMinutes * 60),
                endedAt: freeing.endedMinutes.map { now.addingTimeInterval(-$0 * 60) }, endedWithoutRestore: freeing.gaveUp ?? false,
                agents: freeing.agents.map { told in
                    GameModeAgent(
                        agent: Agent(
                            pid: 0, block: Agent.windowsSessionPrefix + told.short, claudeSessionID: "\(told.short)-1111-4222-8333-444455556666",
                            cwd: Self.folder(told.project, on: .windows), args: "", source: "claude --bg", runningSeconds: nil,
                            sessionName: told.name),
                        state: told.state)
                })
        }
    }
}
