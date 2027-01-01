import BridgeCore
import Foundation

extension AppModel {
    var windowsCrossable: [Agent] {
        (windowsSessions?.sessions ?? []).compactMap { Agent(session: $0, on: .windows) }
    }

    var windowsPonteAgents: [PonteAgent] {
        windowsCrossable.map { agent in
            var cannot: String?
            var filesStay = false
            switch crossingAgents[agent.id] {
            case .failure(let refusal)?: cannot = refusal.reason
            case .success(let found)?: filesStay = found.filesStay
            case nil: break
            }
            return PonteAgent(agent: agent, cannotMove: cannot, filesStay: filesStay)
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
        stuckRecords = await service.stuckCrossings()
        if !isDemo { sleepGuard.update(migratedAgents: arrived.count) }

        let listed = windowsCrossable
        let known = Set(crossingAgents.keys), now = Set(listed.map(\.id))
        let stale = resolvedAt.map { Date().timeIntervalSince($0) > 60 } ?? true
        guard force || stale || known != now, crossing?.isRunning != true else { return }
        var resolved: [String: Result<CrossingAgent, CrossingRefusal>] = [:]
        for agent in listed {
            resolved[agent.id] = await service.resolveCrossing(agent)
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
            if !left.problems.isEmpty { stuckProblems[stuck.id] = left.problems }
            await refreshPonte(force: true)
        }
    }

    var sharingOnWindows: [String] {
        let coming = plan.coming.map(\.agent)
        let moving = plan.coming.filter { !$0.filesStay }.map { SameFolder.One(name: $0.name, folder: $0.agent.cwd) }
        let others = SameFolder.others(windowsSessions?.sessions ?? [], besides: Set(coming.map(\.claudeSessionID)))
        return SameFolder.lines(moving, others: others, from: "Windows", comes: true)
    }

    var sharingOnMac: [String] {
        let going = migrated
        let moving = going.filter { !$0.record.agent.filesStay }.map { SameFolder.One(name: $0.agent.name, folder: $0.record.agent.macFolder) }
        let others = SameFolder.others(macSessions?.sessions ?? [], besides: Set(going.map(\.record.agent.sessionID)))
        return SameFolder.lines(moving, others: others, from: "Mac", comes: false)
    }

    func bringHere() {
        guard busy.canCross, liveRefusal == nil else { return }
        let coming = plan.coming.filter { agent in
            if case .success? = crossingAgents[agent.id] { true } else { false }
        }
        guard !coming.isEmpty else { return }
        let store = DefaultFolderStore()
        let consent = BringConsent.asking(coming, sharing: sharingOnWindows) { !isDemo && store.trustable() }
        let approved = crossingAgents.compactMapValues { try? $0.get() }
        bringNotice = nil
        bringAsk = consent
        Task {
            let refused = await consent.gate(ownerCheck)
            bringAsk = nil
            if let refused {
                bringNotice = refused
                return
            }
            guard busy.canCross, liveRefusal == nil else {
                bringNotice = "Outra coisa começou enquanto o Touch ID esperava. Ninguém saiu do Windows."
                return
            }
            crossing = CrossingRun(agents: coming)
            var trusted = false
            if consent.trustsFolder, store.trustable(), let folder = try? store.ready() { trusted = await store.trustNow(folder) }
            var stopped = false
            for agent in coming {
                if stopped || crossing?.cancelling == true {
                    crossing?.states[agent.id] = .stayed
                    continue
                }
                if let why = consent.refusal(of: agent, trusted: trusted) {
                    crossing?.states[agent.id] = .returned(why)
                    continue
                }
                crossing?.states[agent.id] = .crossing(CrossingStep.preflight.title)
                let move: CrossingAgent
                switch await service.resolveCrossing(agent.agent) {
                case .success(let fresh): move = fresh
                case .failure(let refusal):
                    crossing?.states[agent.id] = .returned(refusal.reason)
                    continue
                }
                if let why = BringConsent.changed(approved: approved[agent.id], now: move) {
                    crossing?.states[agent.id] = .returned(why)
                    continue
                }
                let handle = service.cross(move)
                crossingCancel = handle.cancel
                if crossing?.cancelling == true { handle.cancel() }
                stopped = true
                for await event in handle.events {
                    apply(event, to: agent, as: move)
                    switch event {
                    case .arrived: stopped = false
                    case .returned(let error, _): stopped = error.holdsTheOthers
                    case .step, .stepDone, .undoing: break
                    }
                }
                crossingCancel = nil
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

    private func apply(_ event: CrossingEvent, to agent: PonteAgent, as move: CrossingAgent) {
        switch event {
        case .step(let step): crossing?.states[agent.id] = .crossing(step.title)
        case .stepDone: break
        case .undoing: crossing?.states[agent.id] = .returning
        case .arrived(let record):
            crossing?.states[agent.id] = .arrived
            crossing?.undoProblems += record.warnings
        case .returned(let error, let problems):
            crossing?.states[agent.id] = .returned(error.description)
            crossing?.undoProblems += problems
        }
    }

    func sendToWindows() {
        guard busy.canCross, liveRefusal == nil else { return }
        let going = migrated.map { (agent: PonteAgent(agent: $0.agent), session: $0.record.agent.sessionID) }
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
        forgetWindowsSessions()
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
