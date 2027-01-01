import Foundation

@testable import BridgeCore

enum Side: String, Codable {
    case mac = "Mac"
    case windows = "Windows"
}

protocol Computer: Sendable {
    func list() async -> BackgroundSessionList
    func open(_ request: SessionStart) async -> Result<StartedSession, SessionError>
    func send(_ text: String, to sessionID: String) async -> MessageOutcome
    func stopAgent(_ shortID: String) async -> SessionError?
    func takeOffTheList(_ shortID: String) async -> SessionError?
}

struct RealComputer: Computer {
    let sessions: BackgroundSessions
    func list() async -> BackgroundSessionList { await sessions.list() }
    func open(_ request: SessionStart) async -> Result<StartedSession, SessionError> { await sessions.start(request) }
    func send(_ text: String, to sessionID: String) async -> MessageOutcome { await sessions.send(text, to: sessionID) }
    func stopAgent(_ shortID: String) async -> SessionError? { await sessions.stop(shortID) }
    func takeOffTheList(_ shortID: String) async -> SessionError? {
        guard let session = await sessions.list().sessions.first(where: { $0.shortID == shortID }) else { return .notFound(shortID) }
        return await sessions.remove(session)
    }
}

actor Ours {
    static let notOurs = "esse agente não foi aberto por esta prova, então não lhe toco"

    struct Agent: Codable, Equatable {
        var sessionID: String
        var shortID: String
    }

    let computers: [Side: any Computer]
    let file: URL
    private(set) var agents: [Agent]
    private(set) var sent: Set<String> = []

    init(mac: any Computer, windows: any Computer, file: URL) throws {
        computers = [.mac: mac, .windows: windows]
        self.file = file
        agents = FileManager.default.fileExists(atPath: file.path) ? try JSONDecoder().decode([Agent].self, from: Data(contentsOf: file)) : []
    }

    private func keep() throws { try JSONEncoder().encode(agents).write(to: file, options: .atomic) }

    private func computer(_ side: Side) throws -> any Computer {
        guard let computer = computers[side] else { throw ProofFailure("não há \(side.rawValue) nesta prova") }
        return computer
    }

    func mine(_ sessionID: String) throws {
        try check(agents.contains { $0.sessionID == sessionID }, Self.notOurs)
    }

    func list(_ side: Side) async throws -> [BackgroundSession] {
        let listed = await (try computer(side)).list()
        if let problem = listed.problem { throw ProofFailure(problem) }
        return listed.sessions
    }

    func open(_ request: SessionStart, on side: Side) async throws -> BackgroundSession {
        let before = Set(try await list(side).compactMap(\.shortID))
        let started = try await (try computer(side)).open(request).get()
        try check(!before.contains(started.shortID), "\(started.shortID) já existia: \(Self.notOurs)")
        return try await adopt(started.shortID, on: side)
    }

    func adopt(_ shortID: String, on side: Side) async throws -> BackgroundSession {
        let session = try await list(side).first { $0.shortID == shortID }
        agents.append(Agent(sessionID: session?.sessionID ?? "", shortID: shortID))
        try keep()
        guard let session, session.sessionID != nil else { throw ProofFailure("o agente \(shortID) abriu e não apareceu na lista do \(side.rawValue)") }
        return session
    }

    func mayStop(_ sessionID: String) throws {
        try mine(sessionID)
        sent.insert(sessionID)
    }

    func mayBeGone(_ shortID: String) { sent.insert(shortID) }

    func look(_ sessionID: String, on side: Side) async throws -> BackgroundSession? {
        try mine(sessionID)
        return try await list(side).first { $0.sessionID == sessionID }
    }

    func whereTheyAre() async -> [String] {
        var said: [String] = []
        for side in [Side.mac, .windows] {
            guard let there = try? await list(side) else {
                said.append("não li a lista do \(side.rawValue)")
                continue
            }
            for agent in agents {
                guard let now = there.first(where: { $0.sessionID == agent.sessionID }) else { continue }
                let state = [("status", now.status.map { "\($0)" }), ("state", now.state.map { "\($0)" }), ("waitingFor", now.waitingFor)]
                    .map { "\($0) \($1 ?? "nenhum")" }.joined(separator: ", ")
                said.append("\(now.name ?? agent.shortID) no \(side.rawValue): \(state), pid \(now.pid.map(String.init) ?? "nenhum")")
            }
        }
        return said
    }

    func say(_ text: String, to sessionID: String, on side: Side) async throws -> MessageOutcome {
        try mine(sessionID)
        return await (try computer(side)).send(text, to: sessionID)
    }

    func stop(_ sessionID: String, on side: Side) async throws {
        guard let shortID = try await look(sessionID, on: side)?.shortID else { return }
        sent.insert(shortID)
        if let problem = await (try computer(side)).stopAgent(shortID) { throw problem }
    }

    func close(_ agent: Agent) async throws {
        for side in [Side.mac, .windows] {
            guard let there = try await list(side).first(where: { $0.sessionID == agent.sessionID || $0.shortID == agent.shortID }) else { continue }
            guard let shortID = there.shortID else { continue }
            sent.insert(shortID)
            if there.isAlive, let problem = await (try computer(side)).stopAgent(shortID) { throw problem }
            if let problem = await (try computer(side)).takeOffTheList(shortID) { throw problem }
        }
        agents.removeAll { $0 == agent }
        try keep()
    }

    func close(_ sessionID: String) async throws {
        try mine(sessionID)
        for agent in agents where agent.sessionID == sessionID { try await close(agent) }
    }

    func forget(_ sessionID: String) throws {
        agents.removeAll { $0.sessionID == sessionID }
        try keep()
    }

    func closeAll() async throws {
        var problems: [String] = []
        for agent in agents {
            do { try await close(agent) } catch { problems.append("\(agent.shortID): \(error)") }
        }
        try check(problems.isEmpty, problems.joined(separator: "; "))
    }
}
