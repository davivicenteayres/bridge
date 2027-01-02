import BridgeCore
import Foundation

@MainActor
final class AppEloMoves: EloMoveTarget {
    private weak var model: AppModel?

    init(model: AppModel) {
        self.model = model
    }

    func parkCount() async -> Int { model?.macAgents?.agents.count ?? 0 }

    func resumeCount() async -> Int { model?.parked.count ?? 0 }

    func subject(_ move: EloMove) async -> Result<EloMoveSubject, Elo.Failure> {
        guard let model else { return .failure(EloMoves.notHere(move)) }
        switch move {
        case .toWindows(let session):
            guard let record = await model.service.arrivedCrossings().first(where: { $0.agent.sessionID == session }) else {
                return .failure(EloMoves.notHere(move))
            }
            return .success(
                EloMoveSubject(name: record.agent.handle, project: record.agent.project, macFolder: record.agent.macFolder, filesStay: record.agent.filesStay))
        case .toMac:
            switch await crossingAgent(move) {
            case .found(let agent):
                return .success(EloMoveSubject(name: agent.handle, project: agent.project, macFolder: agent.macFolder, filesStay: agent.filesStay))
            case .gone: return .failure(EloMoves.notHere(move))
            case .refused(let windowsAgent, let reason):
                let shown = show(windowsAgent, .toMac, on: model)
                mark(shown, .returned(reason), on: model)
                finish(shown, on: model)
                return .failure(EloMoves.crossingRefused)
            }
        case .park, .resume:
            return .failure(EloMoves.notHere(move))
        }
    }

    func run(_ move: EloMove, progress: @escaping @Sendable (EloProgress) -> Void) async -> Result<EloMoved, Elo.Failure> {
        guard let model else { return .failure(Elo.Failure(.failed, Words.Crossing.macClosing)) }
        guard model.beginEloMove(move) else {
            return .failure(Elo.Failure(.busy, Words.Crossing.macBusy))
        }
        defer {
            model.endEloMove()
            Language.saying(in: .home) { _ = Task { await model.refresh() } }
        }
        switch move {
        case .park(let now): return await park(model, now: now, progress)
        case .resume: return await resume(model)
        case .toMac: return await toMac(move, model, progress)
        case .toWindows(let session): return await toWindows(session, model, progress)
        }
    }

    private enum Found {
        case found(CrossingAgent)
        case gone
        case refused(Agent, String)
    }

    private func crossingAgent(_ move: EloMove) async -> Found {
        guard let model, case .toMac(let session) = move,
            let agent = model.windowsCrossable.first(where: { $0.claudeSessionID == session })
        else { return .gone }
        switch await Language.answering(in: .home, { await model.service.resolveCrossing(agent) }) {
        case .success(let found): return .found(found)
        case .failure(let refusal): return .refused(agent, Language.saying(in: .home) { refusal.reason })
        }
    }

    private func show(_ agent: Agent?, _ direction: CrossingRun.Direction, on model: AppModel) -> String? {
        guard let agent else { return nil }
        let shown = PonteAgent(agent: agent)
        guard let run = CrossingRun.showing(shown, direction, over: model.crossing) else { return nil }
        model.crossing = run
        return shown.id
    }

    private func mark(_ shown: String?, _ state: AgentCrossing, problems: [String] = [], on model: AppModel) {
        guard let shown else { return }
        model.crossing?.states[shown] = state
        model.crossing?.undoProblems += problems
    }

    private func finish(_ shown: String?, on model: AppModel) {
        guard shown != nil else { return }
        model.crossing?.finished = true
    }

    private func park(
        _ model: AppModel, now: Bool, _ progress: @escaping @Sendable (EloProgress) -> Void
    ) async -> Result<EloMoved, Elo.Failure> {
        let agents = model.macAgents?.agents ?? []
        var park = EloParkProgress(of: agents.count)
        let rule = model.askedNames.rule(now: now)
        for await event in Language.saying(in: .home, { model.service.parkMac(agents, rule) }) {
            if case .stillWorking(let who) = event { model.askedNames.remember(who.sessionIDs) }
            if let step = park.apply(event) { progress(step) }
        }
        return .success(park.moved)
    }

    private func resume(_ model: AppModel) async -> Result<EloMoved, Elo.Failure> {
        let parked = model.parked
        return .success(.resumed(parked, failures: await Language.answering(in: .home) { await model.service.resumeMac() }))
    }

    private func toMac(
        _ move: EloMove, _ model: AppModel, _ progress: @escaping @Sendable (EloProgress) -> Void
    ) async -> Result<EloMoved, Elo.Failure> {
        let agent: CrossingAgent
        let shown: String?
        switch await crossingAgent(move) {
        case .found(let found):
            agent = found
            shown = show(model.windowsCrossable.first { $0.claudeSessionID == found.sessionID }, .toMac, on: model)
        case .gone: return .failure(EloMoves.notHere(move))
        case .refused(let windowsAgent, let reason):
            let refused = show(windowsAgent, .toMac, on: model)
            mark(refused, .returned(reason), on: model)
            finish(refused, on: model)
            return .failure(EloMoves.crossingRefused)
        }
        defer { finish(shown, on: model) }
        let total = CrossingStep.steps(of: agent).count
        var done = 0
        for await event in Language.saying(in: .home, { model.service.cross(agent) }).events {
            switch event {
            case .step(let step):
                progress(EloProgress(step: step.title, done: done, of: total))
                mark(shown, .crossing(Language.saying(in: .home) { step.title }), on: model)
            case .stepDone: done += 1
            case .undoing(let step):
                progress(EloProgress(step: Words.CrossingStep.undoing(step: step.title), done: done, of: total))
                mark(shown, .returning, on: model)
            case .arrived(let record):
                mark(shown, .arrived, problems: record.warnings, on: model)
                return .success(.crossed(agent.handle, warnings: record.warnings))
            case .returned(let error, let problems):
                mark(shown, .returned(Language.saying(in: .home) { error.description }), problems: problems, on: model)
                return .failure(EloMoves.untrusted(error, trustable: DefaultFolderStore().trustable()) ?? EloMoves.crossingStopped(error))
            }
        }
        return .failure(Elo.Failure(.failed, Words.Crossing.endUnknown))
    }

    private func toWindows(
        _ session: String, _ model: AppModel, _ progress: @escaping @Sendable (EloProgress) -> Void
    ) async -> Result<EloMoved, Elo.Failure> {
        let shown = show(model.migrated.first { $0.record.agent.sessionID == session }?.agent, .toWindows, on: model)
        defer { finish(shown, on: model) }
        let total = CrossingStore().load(session).map { ReturnStep.steps(of: $0.agent).count } ?? ReturnStep.allCases.count
        var done = 0
        for await event in Language.saying(in: .home, { model.service.sendBack(session) }).events {
            switch event {
            case .step(let step):
                progress(EloProgress(step: step.title, done: done, of: max(total, done + 1)))
                mark(shown, .crossing(Language.saying(in: .home) { step.title }), on: model)
            case .stepDone: done += 1
            case .undoing(let step):
                progress(EloProgress(step: Words.CrossingStep.undoing(step: step.title), done: done, of: max(total, done + 1)))
                mark(shown, .returning, on: model)
            case .back(let record, let warnings):
                mark(shown, .arrived, problems: warnings, on: model)
                return .success(.crossed(record.agent.handle, warnings: warnings))
            case .stayed(let error, let problems):
                mark(shown, .returned(Language.saying(in: .home) { error.description }), problems: problems, on: model)
                return .failure(EloMoves.crossingStopped(error))
            }
        }
        return .failure(Elo.Failure(.failed, Words.Crossing.backEndUnknown))
    }
}
