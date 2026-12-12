import BridgeCore
import Foundation

/// Where one agent is in the crossing the person started.
enum AgentCrossing: Equatable {
    /// Its turn hasn't come.
    case waiting
    /// On the bridge, at the step with this title.
    case crossing(String)
    /// Something stopped it (or the person cancelled): going back to where it left from.
    case returning
    case arrived
    /// Back where it left from, and why.
    case returned(String)
    /// Never left: an earlier one stopped the whole thing.
    case stayed
}

/// One click on "Trazer pra cá" or "Mandar pro Windows", as the screen shows it.
struct CrossingRun {
    enum Direction { case toMac, toWindows }

    let direction: Direction
    /// Who goes, in the order they cross.
    let agents: [PonteAgent]
    var states: [String: AgentCrossing]
    /// The person asked to stop: the one on the bridge goes back, the rest don't leave.
    var cancelling = false
    /// Everybody arrived and the Windows is being freed.
    var freedWindows = false
    var finished = false
    /// Undo steps that didn't work: a person has to look.
    var undoProblems: [String] = []

    init(agents: [PonteAgent], direction: Direction = .toMac) {
        self.direction = direction
        self.agents = agents
        states = Dictionary(uniqueKeysWithValues: agents.map { ($0.id, AgentCrossing.waiting) })
    }

    var isRunning: Bool { !finished }
    /// Where they go, and where they leave from.
    var destination: String { direction == .toMac ? "Mac" : "Windows" }
    var origin: String { direction == .toMac ? "Windows" : "Mac" }
    var arrived: [PonteAgent] { agents.filter { states[$0.id] == .arrived } }
    /// The one on the bridge now, going or coming back.
    var traveller: PonteAgent? {
        agents.first {
            switch states[$0.id] {
            case .crossing, .returning: true
            default: false
            }
        }
    }

    /// Why it stopped, when it did: the first agent that came back.
    var failure: (agent: PonteAgent, why: String)? {
        for agent in agents {
            if case .returned(let why) = states[agent.id] { return (agent, why) }
        }
        return nil
    }
}

extension AppModel {
    /// The Windows' agents as the Ponte sees them: what Channels says of each and whether it can move.
    var windowsPonteAgents: [PonteAgent] {
        (agents?.agents ?? []).map { agent in
            var cannot: String?
            if case .failure(let refusal)? = crossingAgents[agent.id] { cannot = refusal.reason }
            return PonteAgent(agent: agent, seat: windowsSeats?.seat(of: agent), cannotMove: cannot)
        }
    }

    /// What "Trazer pra cá" would do now.
    var plan: CrossingPlan {
        CrossingPlan.make(
            agents: windowsPonteAgents, fits: macPlace?.capacity.fits ?? 0, notReady: macPlace?.state.notReady, picked: picked)
    }

    /// The Mac's agents that came from the Windows.
    var migratedAgents: [Agent] { migrated.map(\.agent) }

    /// Each one with the journal of its crossing, which is what sends it back.
    var migrated: [(agent: Agent, record: CrossingRecord)] {
        (macAgents?.agents ?? []).compactMap { agent in
            arrived.first { $0.macHandle?.replacingOccurrences(of: "rex:", with: "") == agent.block }.map { (agent, $0) }
        }
    }

    /// Why agents can't move now (the switch of Ajustes is off), or nil. Read each time: the person
    /// may have just changed it.
    var liveRefusal: String? { service.crossingRefusal }

    /// Reads what the Ponte shows: the Mac as a place, who already came and what each Windows agent
    /// needs to move. Reads only.
    ///
    /// Asking what an agent needs goes to the Windows once per agent, so it isn't done on every look:
    /// only when the agents changed, when a minute passed, or when `force` says the person is looking
    /// (the Ponte opened, "Atualizar"). The click itself always asks again (`bringHere`).
    func refreshPonte(force: Bool = false) async {
        macPlace = await service.macPlace(agentPIDs: (macAgents?.agents ?? []).map(\.pid))
        arrived = await service.arrivedCrossings()
        // The Mac stays awake only while it holds agents that came from another computer. Not in the demo.
        if !isDemo { sleepGuard.update(migratedAgents: arrived.count) }

        let listed = agents?.agents ?? []
        let known = Set(crossingAgents.keys), now = Set(listed.map(\.id))
        let stale = resolvedAt.map { Date().timeIntervalSince($0) > 60 } ?? true
        guard force || stale || known != now, crossing?.isRunning != true else { return }
        var resolved: [String: Result<CrossingAgent, CrossingRefusal>] = [:]
        for agent in listed {
            resolved[agent.id] = await service.resolveCrossing(agent, seat: windowsSeats?.seat(of: agent))
        }
        crossingAgents = resolved
        resolvedAt = Date()
        if let picked, picked.isDisjoint(with: now) { self.picked = nil }
    }

    /// "Trocar quem vem": puts this agent in or out of the ones that come. Never more than fit.
    func togglePick(_ agent: PonteAgent) {
        let plan = self.plan
        var ids = picked ?? Set(plan.coming.map(\.id))
        if ids.contains(agent.id) {
            ids.remove(agent.id)
        } else {
            // Taking a place means giving one up: the last one in line leaves.
            if ids.count >= plan.fits, let last = plan.coming.last(where: { ids.contains($0.id) }) { ids.remove(last.id) }
            ids.insert(agent.id)
        }
        picked = ids
    }

    /// The click: brings who the plan says, one at a time, and frees the Windows only if every one
    /// arrived. An agent that fails goes back to the Windows and the ones after it don't leave.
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
                // Asked again right before it leaves: what the screen showed may be a minute old, and a
                // project marked "nunca sai daqui" in the meantime must not cross.
                let move: CrossingAgent
                switch await service.resolveCrossing(agent.agent, seat: agent.seat) {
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
            picked = nil
            if everyone, mode == .code {
                // Who stayed is parked by the mode switch that already exists, and the Windows is free.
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

    /// "Mandar pro Windows": puts the Windows back to work if it was free, then sends back, one at
    /// a time, the agents that came from there. One that fails stays on the Mac and the ones after
    /// it don't leave.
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

    /// The lists follow a move: the agent left one and shows up in the other. A look already under
    /// way started before the move, so this waits for it and looks again.
    private func refreshAfterMove() async {
        for _ in 0..<100 where isRefreshing { try? await Task.sleep(for: .milliseconds(50)) }
        await refresh()
    }

    /// "Cancelar": who arrived stays where it arrived, who is on the bridge goes back, the rest don't leave.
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
