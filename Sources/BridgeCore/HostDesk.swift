import Foundation

public protocol HostDesk: Sendable {
    var events: AsyncStream<HostEvent> { get }
    func start() async
    func number() async -> UInt64
    func ask(_ request: HostRequest, as errand: UInt64) async throws(HostUnasked)
    func cancel(_ errand: UInt64) async
    func typed(_ number: String, for errand: UInt64) async -> Bool
    func watch(_ isWatched: Bool) async
    func inSight(_ isInSight: Bool) async
    func openedPhoto(_ number: UInt64, _ pixels: HostPhoto?) async
}

extension HostDesk {
    public func inSight(_ isInSight: Bool) async {}
    public func openedPhoto(_ number: UInt64, _ pixels: HostPhoto?) async {}
}

extension HostKeeper: HostDesk {}

public actor DemoHostDesk: HostDesk {
    public nonisolated let events: AsyncStream<HostEvent>
    private let told: AsyncStream<HostEvent>.Continuation
    private let pause: @Sendable (Duration) async -> Void
    private var last: UInt64 = 0
    private var going: [UInt64: Task<Void, Never>] = [:]
    private var list = DemoHostDesk.agents

    public init(pause: @escaping @Sendable (Duration) async -> Void = { try? await Task.sleep(for: $0) }) {
        self.pause = pause
        (events, told) = AsyncStream.makeStream()
    }

    public func start() {}

    public func number() -> UInt64 {
        last += 1
        return last
    }

    public func ask(_ request: HostRequest, as errand: UInt64) {
        going[errand] = Task { await self.play(request, errand) }
    }

    public func typed(_ number: String, for errand: UInt64) -> Bool { going[errand] != nil }

    public func watch(_ isWatched: Bool) {}

    public func cancel(_ errand: UInt64) {
        guard let task = going.removeValue(forKey: errand) else { return }
        task.cancel()
        told.yield(.news(errand: errand, .ended(.cancelled)))
    }

    private func play(_ request: HostRequest, _ errand: UInt64) async {
        if case .agents = request { return end(errand, .done(.agents(list))) }
        await pause(.seconds(1))
        if request.isMove {
            for step in 1...10 where !Task.isCancelled {
                told.yield(.news(errand: errand, .goes(at: UInt64(step), of: 10)))
                await pause(.milliseconds(600))
            }
        }
        guard !Task.isCancelled else { return }
        end(errand, happens(request))
    }

    private func happens(_ request: HostRequest) -> HostEnded {
        switch request {
        case .stop(_, let agent):
            list = list.without(agent)
            return .done(.stopped(.init(stillListed: false, seatStuck: false)))
        case .bringHere(_, let agent, _):
            list = list.without(agent)
            return .moved(.arrived(.awake))
        case .sendAway: return .moved(.arrived(.awake))
        case .open(_, let opening): return .done(.opened(.init(name: opening.name, withoutReading: false)))
        case .say: return .done(.said(.delivered))
        default: return .noRoad
        }
    }

    private func end(_ errand: UInt64, _ ended: HostEnded) {
        guard going.removeValue(forKey: errand) != nil else { return }
        told.yield(.news(errand: errand, .ended(ended)))
    }

    private static let agents: HostAgentList = {
        func agent(_ id: String, _ name: String, _ project: String, _ shown: HostAgentList.Shown, terminal: Bool = false) -> HostAgentList.Agent {
            HostAgentList.Agent(
                id: id, name: name, project: project, shown: shown, inTerminal: terminal, canStop: !terminal, runningSinceMs: nil,
                messagesWaiting: shown == .working ? 1 : 0, isMoving: false)
        }
        return HostAgentList(
            agents: [
                agent("1", "web-server-b1", "web-server", .working), agent("2", "web-server-rev", "web-server", .waiting),
                agent("3", "docs-b2", "docs", .needsYou), agent("4", "docs-notas", "docs", .waiting, terminal: true),
            ], leftOut: 0,
            presets: [
                HostAgentList.Preset(id: "builder", name: "Builder", skipsPermissions: true),
                HostAgentList.Preset(id: "reviewer", name: "Reviewer", skipsPermissions: false),
            ], projects: ["docs", "web-server"], lastMessages: [])
    }()
}

extension HostAgentList {
    fileprivate func without(_ agent: String) -> HostAgentList {
        HostAgentList(
            agents: agents.filter { $0.id != agent }, leftOut: leftOut, presets: presets, projects: projects, lastMessages: lastMessages)
    }
}
