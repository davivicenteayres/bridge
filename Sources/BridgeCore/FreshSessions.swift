import Foundation

extension BackgroundSessions {
    static let listArguments = ["agents", "--json", "--all"]
    static let firstNeed = "send a prompt to start"
    static let freshPrefix = "kb-first:"

    static func mayBeFresh(_ session: BackgroundSession) -> Bool {
        session.kind == .background && session.isAlive && session.state == .blocked && session.status == .idle && session.waitingFor == nil
    }

    static func freshIDs(in output: String) -> Set<String> {
        guard let line = output.split(whereSeparator: \.isNewline).first(where: { $0.hasPrefix(freshPrefix) }) else { return [] }
        return Set(line.dropFirst(freshPrefix.count).split(separator: ",").map(String.init).filter(SessionAttach.isShortID))
    }

    static func awaitsFirstMessage(_ shortID: String, jobs: URL) -> Bool {
        struct Job: Decodable { let needs: String? }
        guard SessionAttach.isShortID(shortID), let data = try? Data(contentsOf: jobs.appending(path: "\(shortID)/state.json")),
            let job = try? JSONDecoder().decode(Job.self, from: data)
        else { return false }
        return job.needs == firstNeed
    }

    func markFresh(_ sessions: [BackgroundSession], output: String) -> [BackgroundSession] {
        let said = device == .windows ? Self.freshIDs(in: output) : []
        return sessions.map { session in
            guard Self.mayBeFresh(session), let id = session.shortID else { return session }
            guard device == .mac ? Self.awaitsFirstMessage(id, jobs: config.macJobs) : said.contains(id) else { return session }
            var fresh = session
            fresh.state = .fresh
            return fresh
        }
    }
}
