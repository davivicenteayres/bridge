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
    public static var working: EloProgress { EloProgress(step: Words.LinkMoves.working, done: 0, of: 0) }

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
            guard n > 0 else { return .failure(Elo.Failure(.notFound, Words.LinkMoves.nobodyToPause)) }
            if now { return .success([Words.LinkMoves.pausesNow(count: n)]) }
            return .success([Words.LinkMoves.pauses(count: n)])
        case .resume:
            let n = await target.resumeCount()
            guard n > 0 else { return .failure(Elo.Failure(.notFound, Words.LinkMoves.nobodyToResume)) }
            return .success([Words.LinkMoves.resumes(count: n)])
        case .toWindows(let session), .toMac(let session):
            guard WindowsBridge.isValidSessionID(session) else { return .failure(.badArgs) }
            if !liveCrossing() {
                return .failure(Elo.Failure(.notAllowed, Words.LinkMoves.locked(why: LiveCrossingSwitch.offReason)))
            }
            let subject: EloMoveSubject
            switch await target.subject(move) {
            case .success(let found): subject = found
            case .failure(let failure): return .failure(failure)
            }
            if let refusal = stayHereRefusal(subject) { return .failure(refusal) }
            let (agent, project) = (subject.name, subject.project)
            if move == .toWindows(session: session) {
                return .success([Words.LinkMoves.goesToWindows(agent: agent, project: project) + (subject.filesStay ? Words.LinkMoves.filesOnMac : "")])
            }
            return .success([Words.LinkMoves.goesToMac(agent: agent, project: project) + (subject.filesStay ? Words.LinkMoves.filesOnWindows : "")])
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
        agents == 1 ? failure : Elo.Failure(failure.code, Words.LinkMoves.inBatch(at: "\(agent)", all: "\(agents)", why: failure.message))
    }

    private func stayHereRefusal(_ subject: EloMoveSubject) -> Elo.Failure? {
        let list: StayHereList
        do {
            list = try stayHere()
        } catch {
            return Elo.Failure(.notAllowed, Words.LinkMoves.stayUnread)
        }
        guard let folder = subject.macFolder, let why = list.eloRefusal(handle: subject.name, macFolder: folder) else { return nil }
        return Elo.Failure(.notAllowed, why)
    }

    public static func notHere(_ move: EloMove) -> Elo.Failure {
        if case .toMac = move { return Elo.Failure(.notFound, Words.LinkMoves.notOnWindows) }
        return Elo.Failure(.notFound, Words.LinkMoves.notOnMac)
    }
}

extension EloMoved {
    public static func resumed(_ parked: [ParkedSession], _ back: MacReturn) -> EloMoved {
        var moved = EloMoved()
        for session in parked {
            let name = session.name ?? session.shortID ?? session.sessionID
            if back.failures[session.sessionID] != nil { moved.problems.append(Words.LinkMoves.notBack(agent: name)) } else { moved.done.append(name) }
            if let needed = back.needs[session.sessionID] { moved.problems.append(needed) }
        }
        if back.failures[""] != nil { moved.problems.append(Words.LinkMoves.notAllBack) }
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
            return Words.LinkMoves.holdMoving
        }
        guard case .success(let kept) = parked else { return Words.LinkMoves.holdUnread(button: button) }
        guard kept.contains(where: { $0.sessionID.lowercased() == sessionID.lowercased() }) else { return nil }
        return Words.LinkMoves.holdKept(button: button)
    }

    public var canSwitchMode: Bool { !switching && elo == nil }
    public var canStartElo: Bool { !crossing && !parking && !switching && elo == nil }

    public var eloLine: String? {
        switch elo {
        case nil: nil
        case .park: Words.LinkMoves.windowsPauses
        case .resume: Words.LinkMoves.windowsResumes
        case .toWindows: Words.LinkMoves.windowsTakes
        case .toMac: Words.LinkMoves.windowsSends
        }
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
    public static var stopping: String { Words.LinkMoves.pausing }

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
        case 1: Words.LinkMoves.waitsFor(agent: name(waiting[0]))
        default: Words.LinkMoves.waitsForMany(total: "\(waiting.count)")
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
            moved.problems += names.map { Words.LinkMoves.stillRuns(agent: $0) }
            return nil
        case .done(let agent, let outcome):
            guard moved.stillWorking == nil else { return nil }
            waiting.removeAll { $0.id == agent.id }
            done += 1
            let name = Self.name(agent)
            switch outcome {
            case .parked, .parkedButMayWake: moved.done.append(name)
            case .leftRunning: moved.problems.append(Words.LinkMoves.stillRuns(agent: name))
            }
            return progress(Words.LinkMoves.stopped(agent: name))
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
    public static var crossingRefused: Elo.Failure { Elo.Failure(.notAllowed, Words.LinkMoves.refused(look: Elo.warningsOnMac)) }

    public static func untrusted(_ error: CrossingError, trustable: Bool) -> Elo.Failure? {
        let known = Language.allCases.map { language in Language.saying(in: language) { NativeCrossingOps.standardUntrusted } }
        guard known.contains(where: { error == .refused($0, twin: false) }) else { return nil }
        return Elo.Failure(.notAllowed, trustable ? Words.LinkMoves.untrustedOr : Words.LinkMoves.untrusted)
    }

    public static func crossingStopped(_ error: CrossingError) -> Elo.Failure {
        switch error {
        case .refused: crossingRefused
        case .failed(let step, _): Elo.Failure(.failed, Words.LinkMoves.stepFailed(step: step.title, look: Elo.warningsOnMac))
        case .failedBack(let step, _): Elo.Failure(.failed, Words.LinkMoves.stepFailed(step: step.title, look: Elo.warningsOnMac))
        case .cancelled: Elo.Failure(.failed, Words.LinkMoves.canceled)
        }
    }
}
