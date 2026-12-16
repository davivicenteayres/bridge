import BridgeCore
import Foundation

enum AgentCrossing: Equatable {
    case waiting
    case crossing(String)
    case returning
    case arrived
    case returned(String)
    case stayed
}

struct CrossingRun {
    enum Direction { case toMac, toWindows }

    let direction: Direction
    let agents: [PonteAgent]
    var states: [String: AgentCrossing]
    var cancelling = false
    var freedWindows = false
    var finished = false
    var undoProblems: [String] = []

    init(agents: [PonteAgent], direction: Direction = .toMac) {
        self.direction = direction
        self.agents = agents
        states = Dictionary(uniqueKeysWithValues: agents.map { ($0.id, AgentCrossing.waiting) })
    }

    var isRunning: Bool { !finished }
    var destination: String { direction == .toMac ? "Mac" : "Windows" }
    var origin: String { direction == .toMac ? "Windows" : "Mac" }
    var arrived: [PonteAgent] { agents.filter { states[$0.id] == .arrived } }
    var traveller: PonteAgent? {
        agents.first {
            switch states[$0.id] {
            case .crossing, .returning: true
            default: false
            }
        }
    }

    var failure: (agent: PonteAgent, why: String)? {
        for agent in agents {
            if case .returned(let why) = states[agent.id] { return (agent, why) }
        }
        return nil
    }
}

extension AppModel {
    var windowsCrossable: [Agent] {
        (windowsSessions?.sessions ?? []).compactMap { Agent(session: $0, on: .windows) }
    }

    var windowsPonteAgents: [PonteAgent] {
        windowsCrossable.map { agent in
            var cannot: String?
            if case .failure(let refusal)? = crossingAgents[agent.id] { cannot = refusal.reason }
            return PonteAgent(agent: agent, seat: windowsSeats?.seat(of: agent), cannotMove: cannot)
        }
    }

    var plan: CrossingPlan {
        CrossingPlan.make(agents: windowsPonteAgents, notReady: macPlace?.state.notReady)
    }

    var migratedAgents: [Agent] { migrated.map(\.agent) }

    var migrated: [(agent: Agent, record: CrossingRecord)] {
        CrossingRecord.migrated(macAgents?.agents ?? [], arrived: arrived)
    }

    var liveRefusal: String? { service.crossingRefusal }

    func refreshPonte(force: Bool = false) async {
        macPlace = await service.macPlace()
        arrived = await service.arrivedCrossings()
        let before = stuckCrossings
        stuckCrossings = await service.stuckCrossings().map { record in
            StuckCrossing(record: record, problems: before.first { $0.id == record.agent.sessionID }?.problems ?? [])
        }
        if !isDemo { sleepGuard.update(migratedAgents: arrived.count) }

        let listed = windowsCrossable
        let known = Set(crossingAgents.keys), now = Set(listed.map(\.id))
        let stale = resolvedAt.map { Date().timeIntervalSince($0) > 60 } ?? true
        guard force || stale || known != now, crossing?.isRunning != true else { return }
        var resolved: [String: Result<CrossingAgent, CrossingRefusal>] = [:]
        for agent in listed {
            resolved[agent.id] = await windowsSeatsRead.resolve(agent, with: service.resolveCrossing)
        }
        crossingAgents = resolved
        resolvedAt = Date()
    }

    func leaveOnWindows(_ stuck: StuckCrossing) {
        guard leavingStuck == nil else { return }
        leavingStuck = stuck.id
        Task {
            let left = await service.leaveOnWindows(stuck.id)
            leavingStuck = nil
            stuckNotice = left.notice
            if let i = stuckCrossings.firstIndex(where: { $0.id == stuck.id }), !left.problems.isEmpty {
                stuckCrossings[i].problems = left.problems
            }
            await refreshPonte(force: true)
        }
    }

    func bringHere() {
        guard crossing?.isRunning != true, !isSwitching, liveRefusal == nil else { return }
        let coming = plan.coming.filter { agent in
            if case .success? = crossingAgents[agent.id] { true } else { false }
        }
        guard !coming.isEmpty else { return }
        crossing = CrossingRun(agents: coming)
        Task {
            var stopped = false
            for agent in coming {
                if stopped || crossing?.cancelling == true {
                    crossing?.states[agent.id] = .stayed
                    continue
                }
                crossing?.states[agent.id] = .crossing(CrossingStep.preflight.title)
                let move: CrossingAgent
                switch await windowsSeatsRead.resolve(agent.agent, with: service.resolveCrossing) {
                case .success(let fresh): move = fresh
                case .failure(let refusal):
                    crossing?.states[agent.id] = .returned(refusal.reason)
                    stopped = true
                    continue
                }
                let handle = service.cross(move)
                crossingCancel = handle.cancel
                if crossing?.cancelling == true { handle.cancel() }
                for await event in handle.events {
                    apply(event, to: agent)
                }
                crossingCancel = nil
                if crossing?.states[agent.id] != .arrived { stopped = true }
                await refreshAfterMove()
            }
            let everyone = crossing?.arrived.count == coming.count
            crossing?.finished = true
            if everyone, mode == .code {
                crossing?.freedWindows = true
                switchMode(to: .game(now: false))
            }
        }
    }

    private func apply(_ event: CrossingEvent, to agent: PonteAgent) {
        switch event {
        case .step(let step): crossing?.states[agent.id] = .crossing(step.title)
        case .stepDone: break
        case .undoing: crossing?.states[agent.id] = .returning
        case .arrived: crossing?.states[agent.id] = .arrived
        case .returned(let error, let problems):
            crossing?.states[agent.id] = .returned(error.description)
            crossing?.undoProblems += problems
        }
    }

    func sendToWindows() {
        guard crossing?.isRunning != true, !isSwitching, liveRefusal == nil else { return }
        let going = migrated.map { (agent: PonteAgent(agent: $0.agent, seat: seat(of: $0.agent, on: .mac)), session: $0.record.agent.sessionID) }
        guard !going.isEmpty else { return }
        crossing = CrossingRun(agents: going.map(\.agent), direction: .toWindows)
        Task {
            var stopped = false
            if mode != .code {
                let on = await runSwitch(to: .code)
                if !on {
                    stopped = true
                    if let first = going.first {
                        crossing?.states[first.agent.id] = .returned(modeRun?.result?.message ?? "o Windows não voltou ao trabalho")
                    }
                }
            }
            for (agent, session) in going {
                if crossing?.states[agent.id] != .waiting { continue }
                if stopped || crossing?.cancelling == true {
                    crossing?.states[agent.id] = .stayed
                    continue
                }
                crossing?.states[agent.id] = .crossing(ReturnStep.preflight.title)
                let handle = service.sendBack(session)
                crossingCancel = handle.cancel
                if crossing?.cancelling == true { handle.cancel() }
                for await event in handle.events {
                    switch event {
                    case .step(let step): crossing?.states[agent.id] = .crossing(step.title)
                    case .stepDone: break
                    case .undoing: crossing?.states[agent.id] = .returning
                    case .back(_, let warnings):
                        crossing?.states[agent.id] = .arrived
                        crossing?.undoProblems += warnings
                    case .stayed(let error, let problems):
                        crossing?.states[agent.id] = .returned(error.description)
                        crossing?.undoProblems += problems
                    }
                }
                crossingCancel = nil
                if crossing?.states[agent.id] != .arrived { stopped = true }
                await refreshAfterMove()
            }
            crossing?.finished = true
        }
    }

    private func refreshAfterMove() async {
        for _ in 0..<100 where isRefreshing { try? await Task.sleep(for: .milliseconds(50)) }
        await refresh()
    }

    func cancelCrossing() {
        guard crossing?.isRunning == true else { return }
        crossing?.cancelling = true
        crossingCancel?()
    }

    func dismissCrossing() {
        guard crossing?.isRunning == false else { return }
        crossing = nil
    }
}
