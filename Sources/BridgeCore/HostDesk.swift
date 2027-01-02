import Foundation

public protocol HostDesk: Sendable {
    var events: AsyncStream<HostEvent> { get }
    func start() async
    func stop() async
    func resume() async
    func number() async -> UInt64
    func ask(_ request: HostRequest, as errand: UInt64) async throws(HostUnasked)
    func cancel(_ errand: UInt64) async
    func typed(_ number: String, for errand: UInt64) async -> Bool
    func goesOn(_ errand: UInt64) async
    func watch(_ isWatched: Bool) async
    func inSight(_ isInSight: Bool) async
    func openedPhoto(_ number: UInt64, _ pixels: HostPhoto?) async
    func toldOfUse(_ machine: HostMachine) async
}

extension HostDesk {
    public func inSight(_ isInSight: Bool) async {}
    public func openedPhoto(_ number: UInt64, _ pixels: HostPhoto?) async {}
    public func toldOfUse(_ machine: HostMachine) async {}
}

extension HostKeeper: HostDesk {}

public actor DemoHostDesk: HostDesk {
    public nonisolated let events: AsyncStream<HostEvent>
    private let told: AsyncStream<HostEvent>.Continuation
    public enum Shows: Sendable { case stuck, big, box, orders, noClaude, nobody, silent, film }
    private static let code = HostTree(String(repeating: "ab", count: 20)).map {
        HostEnded.code(HostCode(branch: "main", seen: $0, new: ["docs/plan.md"], others: 2))
    }
    private static let big: UInt64 = 180 * 1024 * 1024
    public static let orders = HostOrdersAsked(
        changes: [
            HostClaudeChange(
                path: ".claude/settings.json", kind: .edited,
                lines: [
                    .init(.skips), .init(.stays, "  \"permissions\": {"), .init(.stays, "    \"allow\": ["), .init(.goes, "      \"Read\""),
                    .init(.comes, "      \"Read\","), .init(.comes, "      \"Bash(make test)\""), .init(.stays, "    ]"), .init(.stays, "  }"),
                ], come: 2, go: 1, isCut: false),
            HostClaudeChange(
                path: ".mcp.json", kind: .added,
                lines: [
                    .init(.comes, "{"), .init(.comes, "  \"mcpServers\": { \"notes\": { \"command\": \"notes-mcp\" } }"), .init(.comes, "}"),
                ], come: 3, go: 0, isCut: false),
        ], secondsLeft: 600)

    private let shows: Shows?
    private var stuck: [HostStuck]
    private var unreadable: Int
    private var waits: [UInt64: CheckedContinuation<Void, Never>] = [:]
    private let pause: @Sendable (Duration) async -> Void
    private var last: UInt64 = 0
    private var going: [UInt64: Task<Void, Never>] = [:]
    private var lists: [HostMachine?: HostAgentList] = [:]
    private var hasAnswered = false
    private let arrived: @Sendable (HostAgentList.Agent, HostLanding) async -> Void

    public init(
        shows: Shows? = nil, pause: @escaping @Sendable (Duration) async -> Void = { try? await Task.sleep(for: $0) },
        arrived: @escaping @Sendable (HostAgentList.Agent, HostLanding) async -> Void = { _, _ in }
    ) {
        self.shows = shows
        self.arrived = arrived
        stuck = shows == .stuck ? Self.stuckOnes : []
        unreadable = shows == .stuck ? 2 : 0
        self.pause = pause
        (events, told) = AsyncStream.makeStream()
    }

    public func start() {}
    public func stop() {}
    public func resume() {}

    public func number() -> UInt64 {
        last += 1
        return last
    }

    public func ask(_ request: HostRequest, as errand: UInt64) {
        going[errand] = Task { await self.play(request, errand) }
    }

    public func typed(_ number: String, for errand: UInt64) -> Bool { going[errand] != nil }

    public func goesOn(_ errand: UInt64) { waits.removeValue(forKey: errand)?.resume() }

    public func watch(_ isWatched: Bool) {}

    public func cancel(_ errand: UInt64) {
        guard let task = going.removeValue(forKey: errand) else { return }
        task.cancel()
        waits.removeValue(forKey: errand)?.resume()
        told.yield(.news(errand: errand, .ended(.cancelled)))
    }

    private func play(_ request: HostRequest, _ errand: UInt64) async {
        if case .agents = request {
            if shows == .silent, hasAnswered { return end(errand, .noRoad) }
            hasAnswered = true
            return end(errand, .done(shows == .noClaude ? .notDone(.noClaudeOnServer) : .agents(list(on: request.machine))))
        }
        if case .code = request { return end(errand, Self.code ?? .noRoad) }
        if request == .crossings { return end(errand, happens(request)) }
        await pause(.seconds(1))
        if let asks, request.isMove, going[errand] != nil {
            told.yield(.news(errand: errand, asks))
            await withCheckedContinuation { waits[errand] = $0 }
        }
        if request.isMove, shows != .box {
            for step in 1...10 where !Task.isCancelled {
                told.yield(.news(errand: errand, .goes(at: UInt64(step), of: 10)))
                await pause(.milliseconds(600))
            }
        }
        guard !Task.isCancelled else { return }
        if case .bringHere(_, let agent, let landing, _) = request, let gone = list(on: request.machine).agents.first(where: { $0.id == agent }) {
            await arrived(gone, landing)
        }
        end(errand, happens(request))
    }

    private func list(on machine: HostMachine?) -> HostAgentList {
        if let known = lists[machine] { return known }
        let all = Self.agents
        if shows == .nobody { return HostAgentList(agents: [], leftOut: 0, presets: all.presets, projects: all.projects, lastMessages: []) }
        return shows == .film && machine?.text.hasPrefix("07") == true ? Self.far : all
    }

    private var asks: HostNews? {
        switch shows {
        case .big: .isBig(HostBig(bytes: Self.big))
        case .orders: .ordersClaude(Self.orders)
        case .stuck, .box, .noClaude, .nobody, .silent, .film, nil: nil
        }
    }

    private func happens(_ request: HostRequest) -> HostEnded {
        switch request {
        case .stop(_, let agent):
            lists[request.machine] = list(on: request.machine).without(agent)
            return .done(.stopped(.init(stillListed: false)))
        case .bringHere(_, let agent, _, _):
            lists[request.machine] = list(on: request.machine).without(agent)
            return .moved(.arrived(.awake))
        case .sendAway: return .moved(shows == .box ? .stayed(.boxFailed) : .arrived(.awake))
        case .open(_, let opening): return .done(.opened(.init(name: opening.name, withoutReading: false)))
        case .say(_, let agent, _):
            lists[request.machine] = list(on: request.machine).working(agent)
            return .done(.said(.delivered))
        case .crossings:
            return .crossings(.init(known: [], unreadable: unreadable, stuck: stuck))
        case .turnOnHere(let crossing, _), .stays(_, let crossing, _, _):
            stuck.removeAll { $0.crossing == crossing }
            return .here(.back)
        case .cancelComing(let crossing):
            stuck.removeAll { $0.crossing == crossing }
            return .here(.neverArrives)
        case .setUnreadableAside:
            defer { unreadable = 0 }
            return .setAside(unreadable)
        default: return .noRoad
        }
    }

    private func end(_ errand: UInt64, _ ended: HostEnded) {
        guard going.removeValue(forKey: errand) != nil else { return }
        told.yield(.news(errand: errand, .ended(ended)))
    }

    private static let stuckOnes: [HostStuck] = {
        guard let server = HostMachine(String(repeating: "02", count: 32)) else { return [] }
        func two(_ here: Double, _ there: Double) -> HostStuck.BothStand {
            func stands(_ minutes: Double, _ messages: UInt64) -> HostStuck.Stands {
                .init(changed: UInt64(Date.now.addingTimeInterval(-60 * minutes).timeIntervalSince1970), messages: messages)
            }
            return .init(here: stands(here, 3), there: stands(there, 1))
        }
        let ones: [(String, HostStuck.May, HostStuck.BothStand?)] = [
            ("docs-1", .turnOn, nil), ("web-server-b1", .turnOnAnyway, nil), ("side-project-b1", .cancel, nil),
            ("docs-b2", .choose, two(12, 95)), ("docs-3", .takeBack, two(200, 130)),
        ]
        return ones.enumerated().map { at, one in
            HostStuck(
                crossing: String(repeating: "\(at + 1)", count: 32), with: server, agent: "\(at + 1)", name: one.0, may: one.1, two: one.2)
        }
    }()

    private static func agent(_ id: String, _ name: String, _ project: String, _ shown: HostAgentList.Shown, terminal: Bool = false) -> HostAgentList.Agent {
        HostAgentList.Agent(
            kind: .claude, id: id, name: name, project: project, shown: shown, inTerminal: terminal, canStop: !terminal, runningSinceMs: nil,
            messagesWaiting: shown == .working ? 1 : 0, isMoving: false)
    }

    private static let far = HostAgentList(
        agents: [agent("5", "docs-b1", "docs", .waiting), agent("6", "side-project-rev", "side-project", .working)], leftOut: 0,
        presets: agents.presets, projects: ["docs", "side-project"], lastMessages: [])

    private static let agents: HostAgentList = {
        HostAgentList(
            agents: [
                agent("1", "web-server-b1", "web-server", .working), agent("2", "web-server-rev", "web-server", .waiting),
                agent("3", "docs-b2", "docs", .needsYou), agent("4", "docs-notes", "docs", .waiting, terminal: true),
            ], leftOut: 0,
            presets: [
                HostAgentList.Preset(id: "builder", name: "Builder", skipsPermissions: true),
                HostAgentList.Preset(id: "reviewer", name: "Reviewer", skipsPermissions: false),
            ], projects: ["docs", "web-server"], lastMessages: [])
    }()
}

extension HostAgentList {
    fileprivate func working(_ agent: String) -> HostAgentList {
        HostAgentList(
            agents: agents.map {
                guard $0.id == agent else { return $0 }
                return Agent(
                    kind: $0.kind, id: $0.id, name: $0.name, project: $0.project, shown: .working, inTerminal: $0.inTerminal, canStop: $0.canStop,
                    runningSinceMs: $0.runningSinceMs, messagesWaiting: $0.messagesWaiting, isMoving: $0.isMoving)
            }, leftOut: leftOut, presets: presets, projects: projects, lastMessages: lastMessages)
    }

    fileprivate func without(_ agent: String) -> HostAgentList {
        HostAgentList(
            agents: agents.filter { $0.id != agent }, leftOut: leftOut, presets: presets, projects: projects, lastMessages: lastMessages)
    }
}
