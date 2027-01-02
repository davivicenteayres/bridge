import Foundation

extension BackgroundSessions {
    static let listArguments = ["agents", "--json", "--all"]
    static let firstNeed = "send a prompt to start"
    static let freshPrefix = "kb-first:"
    static let overPrefix = "kb-over:"

    static func withoutTheNeed(_ said: String) -> String {
        guard said.hasSuffix(firstNeed + ")"), let at = said.lastIndex(of: "(") else { return said }
        return said[..<at].trimmingCharacters(in: .whitespaces)
    }

    struct Asking: Decodable {
        var needs: String?
    }

    struct Job: Decodable {
        struct InFlight: Decodable {
            var tasks, queued, drainableMonitors: Int?
        }

        struct Child: Decodable {}

        var tempo: String?
        var inFlight: InFlight?
        var children: [Child]?

        var isOver: Bool {
            guard tempo == "idle", let inFlight, children?.isEmpty != false else { return false }
            return [inFlight.tasks, inFlight.queued, inFlight.drainableMonitors].allSatisfy { ($0 ?? 0) == 0 }
        }
    }

    static func mayBeStuck(_ session: BackgroundSession) -> Bool {
        session.kind == .background && session.isAlive && session.state == .working && session.status == .idle && session.waitingFor == nil
    }

    static func mayBeFresh(_ session: BackgroundSession) -> Bool {
        if session.kind == .background, !session.isAlive { return session.state == .blocked }
        return session.kind == .background && session.isAlive && session.state == .blocked && session.status == .idle && session.waitingFor == nil
    }

    static func ids(after prefix: String, in output: String) -> Set<String> {
        guard let line = output.split(whereSeparator: \.isNewline).first(where: { $0.hasPrefix(prefix) }) else { return [] }
        return Set(line.dropFirst(prefix.count).split(separator: ",").map(String.init).filter(SessionAttach.isShortID))
    }

    static func read<T: Decodable>(_ shortID: String, in jobs: URL) -> T? {
        guard SessionAttach.isShortID(shortID), let data = try? Data(contentsOf: jobs.appending(path: "\(shortID)/state.json")) else { return nil }
        return try? JSONDecoder().decode(T.self, from: data)
    }

    func corrected(_ sessions: [BackgroundSession], output: String) -> [BackgroundSession] {
        let fresh = device == .windows ? Self.ids(after: Self.freshPrefix, in: output) : []
        let over = device == .windows ? Self.ids(after: Self.overPrefix, in: output) : []
        return sessions.map { session in
            var session = session
            if session.kind == .background, session.isAlive, session.state == .failed {
                session.state = session.status == .idle ? .done : .working
            }
            let (mayBeFresh, mayBeStuck) = (Self.mayBeFresh(session), Self.mayBeStuck(session))
            guard mayBeFresh || mayBeStuck, let id = session.shortID else { return session }
            let asking: Asking? = device == .mac && mayBeFresh ? Self.read(id, in: config.macJobs) : nil
            let job: Job? = device == .mac && mayBeStuck ? Self.read(id, in: config.macJobs) : nil
            if mayBeFresh, asking?.needs == Self.firstNeed || fresh.contains(id) {
                session.state = .fresh
            } else if mayBeStuck, job?.isOver == true || over.contains(id) {
                session.state = .done
                session.listWasStuck = true
            }
            return session
        }
    }
}
