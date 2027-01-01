import Foundation
import Synchronization

public enum EloMove: Sendable, Equatable {
    case park(now: Bool)
    case resume
    case toWindows(session: String)
    case toMac(session: String)

    init?(_ command: Elo.Command) {
        switch command {
        case .macPark(let now): self = .park(now: now ?? false)
        case .macResume: self = .resume
        case .crossingToWindows(let session): self = .toWindows(session: session)
        case .crossingToMac(let session): self = .toMac(session: session)
        default: return nil
        }
    }

    var crosses: Bool {
        switch self {
        case .park, .resume: false
        case .toWindows, .toMac: true
        }
    }
}

public struct EloProgress: Sendable, Equatable, Encodable {
    public var step: String
    public var done: Int
    public var of: Int
    public var agent: Int?
    public var agents: Int?

    public init(step: String, done: Int, of: Int, agent: Int? = nil, agents: Int? = nil) {
        self.step = step
        self.done = done
        self.of = of
        self.agent = agent
        self.agents = agents
    }

    func of(agent: Int, agents: Int) -> EloProgress {
        EloProgress(step: step, done: done, of: of, agent: agent, agents: agents)
    }
}

public enum EloBatchResult: Sendable, Equatable {
    case crossed(EloMoved)
    case failed(Elo.Failure)
    case notTried
}

public struct EloMoved: Sendable, Equatable, Encodable {
    public var done: [String]
    public var problems: [String]
    public var stillWorking: String?

    public init(done: [String] = [], problems: [String] = [], stillWorking: String? = nil) {
        self.done = done
        self.problems = problems
        self.stillWorking = stillWorking
    }
}

public struct EloMoveSubject: Sendable, Equatable {
    public var name: String
    public var project: String
    public var macFolder: String?
    public var filesStay: Bool

    public init(name: String, project: String, macFolder: String?, filesStay: Bool = false) {
        self.name = name
        self.project = project
        self.macFolder = macFolder
        self.filesStay = filesStay
    }
}

public protocol EloMoveTarget: Sendable {
    func parkCount() async -> Int
    func resumeCount() async -> Int
    func subject(_ move: EloMove) async -> Result<EloMoveSubject, Elo.Failure>
    func run(_ move: EloMove, progress: @escaping @Sendable (EloProgress) -> Void) async -> Result<EloMoved, Elo.Failure>
}

public struct EloMoves: Sendable {
    public static let heartbeat: Duration = .seconds(30)
    public static let working = EloProgress(step: "trabalhando", done: 0, of: 0)

    let target: any EloMoveTarget
    let liveCrossing: @Sendable () -> Bool
    let stayHere: @Sendable () throws -> StayHereList
    let sleep: @Sendable (Duration) async throws -> Void

    public init(
        target: any EloMoveTarget, liveCrossing: @escaping @Sendable () -> Bool = { LiveCrossingSwitch.isOn() },
        stayHere: @escaping @Sendable () throws -> StayHereList = { try StayHereStore().load() },
        sleep: @escaping @Sendable (Duration) async throws -> Void = { try await Task.sleep(for: $0) }
    ) {
        self.target = target
        self.liveCrossing = liveCrossing
        self.stayHere = stayHere
        self.sleep = sleep
    }

    public func check(_ move: EloMove) async -> Result<[String], Elo.Failure> {
        switch move {
        case .park(let now):
            let n = await target.parkCount()
            guard n > 0 else { return .failure(Elo.Failure(.notFound, "Não há agente rodando no Mac pra desligar.")) }
            if now { return .success(["Desligar agora no Mac: \(Self.sessions(n)) param já, sem esperar um ponto seguro."]) }
            return .success(["Desligar tudo no Mac: \(Self.sessions(n)) param num ponto seguro."])
        case .resume:
            let n = await target.resumeCount()
            guard n > 0 else { return .failure(Elo.Failure(.notFound, "Não há agente desligado no Mac pra religar.")) }
            return .success(["Religar o Mac: \(Self.sessions(n)) voltam de onde pararam."])
        case .toWindows(let session), .toMac(let session):
            guard WindowsBridge.isValidSessionID(session) else { return .failure(.badArgs) }
            if !liveCrossing() {
                return .failure(Elo.Failure(.notAllowed, "A Ponte está travada: \(LiveCrossingSwitch.offReason)."))
            }
            let subject: EloMoveSubject
            switch await target.subject(move) {
            case .success(let found): subject = found
            case .failure(let failure): return .failure(failure)
            }
            if let refusal = stayHereRefusal(subject) { return .failure(refusal) }
            let toWindows = move == .toWindows(session: session)
            let files = subject.filesStay ? " Só a conversa: os arquivos ficam no \(toWindows ? "Mac" : "Windows")." : ""
            return .success(["\(subject.name) (\(subject.project)) vai \(toWindows ? "do Mac pro Windows" : "do Windows pro Mac").\(files)"])
        }
    }

    public func run(_ move: EloMove, progress: @escaping @Sendable (EloProgress) -> Void) async -> Result<EloMoved, Elo.Failure> {
        if case .failure(let failure) = await check(move) { return .failure(failure) }
        let beat = EloHeartbeat(send: progress)
        let beating = beating(beat)
        let result = await target.run(move, progress: beat.record)
        beat.finish()
        beating.cancel()
        return result
    }

    public func check(batch sessions: [String]) async -> Result<[String], Elo.Failure> {
        var lines: [String] = []
        for (index, session) in sessions.enumerated() {
            switch await check(.toWindows(session: session)) {
            case .success(let said): lines += said
            case .failure(let failure): return .failure(Self.inBatch(failure, at: index + 1, of: sessions.count))
            }
        }
        return .success(lines)
    }

    public func run(batch sessions: [String], progress: @escaping @Sendable (EloProgress) -> Void) async -> [EloBatchResult] {
        let beat = EloHeartbeat(send: progress)
        let beating = beating(beat)
        var results: [EloBatchResult] = []
        for (index, session) in sessions.enumerated() {
            let agent = index + 1
            let mark: @Sendable (EloProgress) -> Void = { beat.record($0.of(agent: agent, agents: sessions.count)) }
            mark(Self.working)
            let move = EloMove.toWindows(session: session)
            let result: Result<EloMoved, Elo.Failure>
            switch await check(move) {
            case .failure(let failure): result = .failure(failure)
            case .success: result = await target.run(move, progress: mark)
            }
            switch result {
            case .success(let moved):
                results.append(.crossed(moved))
            case .failure(let failure):
                results.append(.failed(failure))
                results += Array(repeating: .notTried, count: sessions.count - agent)
            }
            if results.count == sessions.count { break }
        }
        beat.finish()
        beating.cancel()
        return results
    }

    private func beating(_ beat: EloHeartbeat) -> Task<Void, Never> {
        let sleep = sleep
        return Task {
            while true {
                let seen = beat.sent
                do {
                    try await sleep(Self.heartbeat)
                } catch {
                    return
                }
                if Task.isCancelled { return }
                beat.repeatIfQuiet(since: seen)
            }
        }
    }

    static func inBatch(_ failure: Elo.Failure, at agent: Int, of agents: Int) -> Elo.Failure {
        agents == 1 ? failure : Elo.Failure(failure.code, "Agente \(agent) de \(agents): \(failure.message)")
    }

    private func stayHereRefusal(_ subject: EloMoveSubject) -> Elo.Failure? {
        let list: StayHereList
        do {
            list = try stayHere()
        } catch {
            return Elo.Failure(.notAllowed, "Não consegui ler a lista \"nunca sai daqui\": ninguém muda de computador até ela voltar.")
        }
        guard let folder = subject.macFolder, let why = list.eloRefusal(handle: subject.name, macFolder: folder) else { return nil }
        return Elo.Failure(.notAllowed, why)
    }

    public static func notHere(_ move: EloMove) -> Elo.Failure {
        if case .toMac = move { return Elo.Failure(.notFound, "Esse agente não está no Windows agora.") }
        return Elo.Failure(.notFound, "Esse agente não está no Mac agora.")
    }

    static func sessions(_ n: Int) -> String {
        n == 1 ? "1 agente" : "\(n) agentes"
    }
}

extension EloMoved {
    public static func resumed(_ parked: [ParkedSession], failures: [String: String]) -> EloMoved {
        var moved = EloMoved()
        for session in parked {
            let name = session.name ?? session.shortID ?? session.sessionID
            if failures[session.sessionID] != nil { moved.problems.append("\(name) não voltou.") } else { moved.done.append(name) }
        }
        if failures[""] != nil { moved.problems.append("Não consegui religar tudo no Mac.") }
        return moved
    }
}

public struct MacBusy: Sendable, Equatable {
    public var switching: Bool
    public var parking: Bool
    public var crossing: Bool
    public var elo: EloMove?

    public init(switching: Bool = false, parking: Bool = false, crossing: Bool = false, elo: EloMove? = nil) {
        self.switching = switching
        self.parking = parking
        self.crossing = crossing
        self.elo = elo
    }

    public var canCross: Bool { !crossing && !switching && elo == nil }
    public var canPark: Bool { !parking && !switching && elo == nil }
    public func messageHold(_ sessionID: String, parked: Result<[ParkedSession], ParkedSessionsError>, by button: String) -> String? {
        if crossing || parking || switching || elo != nil {
            return "os agentes estão mudando de computador, desligando ou religando. Espera terminar e manda de novo."
        }
        guard case .success(let kept) = parked else { return "não consegui ler quem o \"\(button)\" guardou." }
        guard kept.contains(where: { $0.sessionID.lowercased() == sessionID.lowercased() }) else { return nil }
        return "o \"\(button)\" guardou esse agente. Religa antes de mandar."
    }

    public var canSwitchMode: Bool { !switching && elo == nil }
    public var canStartElo: Bool { !crossing && !parking && !switching && elo == nil }

    public var eloLine: String? {
        let doing: String
        switch elo {
        case nil: return nil
        case .park: doing = "O Windows está estacionando os agentes do Mac."
        case .resume: doing = "O Windows está retomando os agentes do Mac."
        case .toWindows: doing = "O Windows está levando um agente do Mac pra lá."
        case .toMac: doing = "O Windows está mandando um agente pra cá."
        }
        return "\(doing) Os botões voltam quando ele terminar."
    }
}

final class EloHeartbeat: Sendable {
    private struct State {
        var last: EloProgress?
        var sent = 0
        var finished = false
    }

    private let state = Mutex(State())
    private let send: @Sendable (EloProgress) -> Void

    init(send: @escaping @Sendable (EloProgress) -> Void) {
        self.send = send
    }

    var sent: Int { state.withLock { $0.sent } }

    func record(_ progress: EloProgress) {
        state.withLock { state in
            guard !state.finished else { return }
            state.last = progress
            state.sent += 1
            send(progress)
        }
    }

    func repeatIfQuiet(since seen: Int) {
        state.withLock { state in
            guard !state.finished, state.sent == seen else { return }
            send(state.last ?? EloMoves.working)
        }
    }

    func finish() {
        state.withLock { $0.finished = true }
    }
}

public struct EloParkProgress: Sendable {
    public static let stopping = "desligando os agentes"

    public let of: Int
    public private(set) var done = 0
    public private(set) var moved = EloMoved()
    private var waiting: [Agent] = []

    public init(of: Int) {
        self.of = of
    }

    public static func name(_ agent: Agent) -> String { agent.sessionName ?? agent.project }

    public static func waitingStep(_ waiting: [Agent]) -> String? {
        switch waiting.count {
        case 0: nil
        case 1: "esperando o turno de \(name(waiting[0]))"
        default: "esperando o turno de \(waiting.count) agentes"
        }
    }

    public mutating func apply(_ event: ParkEvent) -> EloProgress? {
        switch event {
        case .found, .stopping:
            return nil
        case .waiting(let agent):
            if !waiting.contains(where: { $0.id == agent.id }) { waiting.append(agent) }
            return progress(Self.waitingStep(waiting))
        case .turnEnded(let agent):
            waiting.removeAll { $0.id == agent.id }
            return progress(Self.waitingStep(waiting) ?? Self.stopping)
        case .stillWorking(let who):
            let words = who.words(on: .mac)
            (moved.stillWorking, moved.problems) = (words, [words])
            return nil
        case .openedMeanwhile(let names):
            moved.problems += names.map { "\($0) continua rodando no Mac." }
            return nil
        case .done(let agent, let outcome):
            guard moved.stillWorking == nil else { return nil }
            waiting.removeAll { $0.id == agent.id }
            done += 1
            let name = Self.name(agent)
            switch outcome {
            case .parked, .parkedButMayWake: moved.done.append(name)
            case .leftRunning: moved.problems.append("\(name) continua rodando no Mac.")
            }
            return progress("\(name) parou")
        }
    }

    private func progress(_ step: String?) -> EloProgress? {
        step.map { EloProgress(step: $0, done: done, of: of) }
    }
}

extension EloMoved {
    public static func crossed(_ handle: String, warnings: [String]) -> EloMoved {
        EloMoved(done: [handle], problems: warnings.isEmpty ? [] : [Elo.warningsOnMac])
    }
}

extension EloMoves {
    public static let crossingRefused = Elo.Failure(.notAllowed, "O Mac não deixou essa travessia. \(Elo.warningsOnMac)")

    public static func untrusted(_ error: CrossingError, trustable: Bool) -> Elo.Failure? {
        guard error == .refused(NativeCrossingOps.standardUntrusted, twin: false) else { return nil }
        let other = trustable ? ", ou traga este pela Bridge do Mac" : ""
        return Elo.Failure(
            .notAllowed, "O Claude do Mac ainda não confia na pasta padrão do Mac. No Mac, abra um agente nela uma vez e diga que confia\(other).")
    }

    public static func crossingStopped(_ error: CrossingError) -> Elo.Failure {
        switch error {
        case .refused: crossingRefused
        case .failed(let step, _): Elo.Failure(.failed, "\(step.title): não deu certo no Mac. \(Elo.warningsOnMac)")
        case .failedBack(let step, _): Elo.Failure(.failed, "\(step.title): não deu certo no Mac. \(Elo.warningsOnMac)")
        case .cancelled: Elo.Failure(.failed, "A travessia foi cancelada.")
        }
    }
}
