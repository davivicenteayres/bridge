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
            return .success(EloMoveSubject(name: record.agent.handle, project: record.agent.project, macFolder: record.agent.macFolder))
        case .toMac:
            return await crossingAgent(move).map { EloMoveSubject(name: $0.handle, project: $0.project, macFolder: $0.macFolder) }
        case .park, .resume:
            return .failure(EloMoves.notHere(move))
        }
    }

    func run(_ move: EloMove, progress: @escaping @Sendable (EloProgress) -> Void) async -> Result<EloMoved, Elo.Failure> {
        guard let model else { return .failure(Elo.Failure(.failed, "A Bridge do Mac está fechando.")) }
        guard model.beginEloMove(move) else {
            return .failure(Elo.Failure(.busy, "O Mac já está desligando, religando ou atravessando alguém. Tente de novo daqui a pouco."))
        }
        defer {
            model.endEloMove()
            Task { await model.refresh() }
        }
        switch move {
        case .park: return await park(model, progress)
        case .resume: return await resume(model)
        case .toMac: return await toMac(move, model, progress)
        case .toWindows(let session): return await toWindows(session, model, progress)
        }
    }

    private func crossingAgent(_ move: EloMove) async -> Result<CrossingAgent, Elo.Failure> {
        guard let model, case .toMac(let session) = move,
            let agent = model.windowsCrossable.first(where: { $0.claudeSessionID == session })
        else { return .failure(EloMoves.notHere(move)) }
        return await model.windowsSeatsRead.resolve(agent, with: model.service.resolveCrossing)
            .mapError { Elo.Failure(.notAllowed, $0.reason) }
    }

    private func park(_ model: AppModel, _ progress: @escaping @Sendable (EloProgress) -> Void) async -> Result<EloMoved, Elo.Failure> {
        let agents = model.macAgents?.agents ?? []
        var moved = EloMoved()
        var finished = 0
        for await event in model.service.parkMac(agents, now: false) {
            switch event {
            case .waiting(let agent):
                progress(EloProgress(step: EloMoves.waitingStep(agent), done: finished, of: agents.count))
            case .done(let agent, let outcome):
                finished += 1
                let name = agent.sessionName ?? agent.project
                progress(EloProgress(step: "\(name) parou", done: finished, of: agents.count))
                switch outcome {
                case .parked: moved.done.append(name)
                case .leftRunning(let why): moved.problems.append("\(name): \(why)")
                }
            case .found, .stopping:
                continue
            }
        }
        return .success(moved)
    }

    private func resume(_ model: AppModel) async -> Result<EloMoved, Elo.Failure> {
        let parked = model.parked
        return .success(.resumed(parked, failures: await model.service.resumeMac()))
    }

    private func toMac(
        _ move: EloMove, _ model: AppModel, _ progress: @escaping @Sendable (EloProgress) -> Void
    ) async -> Result<EloMoved, Elo.Failure> {
        let agent: CrossingAgent
        switch await crossingAgent(move) {
        case .success(let found): agent = found
        case .failure(let failure): return .failure(failure)
        }
        let total = CrossingStep.allCases.count
        var done = 0
        for await event in model.service.cross(agent).events {
            switch event {
            case .step(let step): progress(EloProgress(step: step.title, done: done, of: total))
            case .stepDone: done += 1
            case .undoing(let step): progress(EloProgress(step: "desfazendo: \(step.title)", done: done, of: total))
            case .arrived(let record): return .success(EloMoved(done: [agent.handle], problems: record.warnings))
            case .returned(let error, let problems): return .failure(Elo.Failure(.failed, Self.sentence(error, problems)))
            }
        }
        return .failure(Elo.Failure(.failed, "A travessia parou sem dizer como terminou."))
    }

    private func toWindows(
        _ session: String, _ model: AppModel, _ progress: @escaping @Sendable (EloProgress) -> Void
    ) async -> Result<EloMoved, Elo.Failure> {
        let total = ReturnStep.allCases.count
        var done = 0
        for await event in model.service.sendBack(session).events {
            switch event {
            case .step(let step): progress(EloProgress(step: step.title, done: done, of: total))
            case .stepDone: done += 1
            case .undoing(let step): progress(EloProgress(step: "desfazendo: \(step.title)", done: done, of: total))
            case .back(let record, let warnings): return .success(EloMoved(done: [record.agent.handle], problems: warnings))
            case .stayed(let error, let problems): return .failure(Elo.Failure(.failed, Self.sentence(error, problems)))
            }
        }
        return .failure(Elo.Failure(.failed, "A volta parou sem dizer como terminou."))
    }

    private static func sentence(_ error: CrossingError, _ problems: [String]) -> String {
        problems.isEmpty ? error.description : "\(error.description) O desfazer deixou: \(problems.joined(separator: "; "))"
    }
}
