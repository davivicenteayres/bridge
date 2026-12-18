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

    public var mac: [Session]
    public var windows: [Session]

    public init(mac: [Session] = [], windows: [Session] = []) {
        self.mac = mac
        self.windows = windows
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
            let state = BackgroundSession.State(told.state)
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
}
