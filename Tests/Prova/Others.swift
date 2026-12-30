import Foundation

@testable import BridgeCore

struct OnlyOne {
    private let descriptor: Int32

    init(_ file: String) throws {
        descriptor = open(file, O_CREAT | O_RDWR | O_CLOEXEC, 0o600)
        try check(descriptor >= 0, "não abri a trava \(file)")
        guard flock(descriptor, LOCK_EX | LOCK_NB) == 0 else {
            close(descriptor)
            throw ProofFailure("há outra prova a correr neste Mac: espere ela acabar")
        }
    }

    func release() { close(descriptor) }
}

struct Others {
    let side: Side
    let before: [BackgroundSession]

    static func shown(_ session: BackgroundSession) -> String {
        "\(session.name ?? "sem nome"), \(session.shortID ?? session.sessionID ?? "sem id"), em \(session.cwd)"
    }

    private static func plain(_ folder: String) -> String {
        folder.contains("\\") ? folder.replacingOccurrences(of: "\\", with: "/").lowercased() : folder
    }

    private static func same(_ one: BackgroundSession, _ other: BackgroundSession) -> Bool {
        (one.sessionID != nil && one.sessionID == other.sessionID) || (one.shortID != nil && one.shortID == other.shortID)
    }

    static func isOfAProof(_ session: BackgroundSession, _ testFolder: String) -> Bool {
        let folder = plain(testFolder)
        let cwd = plain(session.cwd)
        return cwd == folder || cwd.hasPrefix(folder + "/") || session.name?.hasPrefix("kb-prova-") == true
    }

    init(_ side: Side, _ there: [BackgroundSession], testFolder: String) throws {
        if let stranger = there.first(where: { Self.isOfAProof($0, testFolder) }) {
            throw ProofFailure(
                "há um agente que esta prova não abriu na pasta dela, ou de outra prova, no \(side.rawValue) (\(Self.shown(stranger))): espere, ou feche-o")
        }
        self.side = side
        before = there
    }

    func compare(_ after: [BackgroundSession], sent: Set<String>) throws -> [String] {
        try before.compactMap { session in
            let now = after.filter { Self.same($0, session) }
            let what: String
            if now.isEmpty {
                what = "saiu da lista"
            } else if session.state != .stopped, now.allSatisfy({ $0.state == .stopped }) {
                what = "parou"
            } else {
                return nil
            }
            guard sent.isDisjoint(with: [session.shortID, session.sessionID].compactMap(\.self)) else {
                throw ProofFailure("a prova mexeu num agente alheio, que \(what): \(Self.shown(session))")
            }
            return "AVISO  um agente alheio \(what) no \(side.rawValue) durante a prova, sem ordem dela: \(Self.shown(session))"
        }
    }

    static func nothingLoose(_ after: [BackgroundSession], ours: [Ours.Agent], testFolder: String, on side: Side) throws {
        let loose = after.filter { session in
            isOfAProof(session, testFolder) && !ours.contains { $0.sessionID == session.sessionID || $0.shortID == session.shortID }
        }
        guard loose.isEmpty else {
            throw ProofFailure("ficou no \(side.rawValue), sem estar anotado, e não lhe toquei: \(loose.map(shown).joined(separator: "; "))")
        }
    }
}
