import Foundation

struct UnnotedCommit: Sendable {
    let mark: String
    let place: String
    let step: @Sendable (String) -> CrossingError
    let git: @Sendable ([String]) async -> CommandResult

    static func mark(_ a: CrossingAgent) -> String { "kiwibridge: travessia \(a.sessionID)" }
    static func markBack(_ a: CrossingAgent) -> String { "kiwibridge: volta \(a.sessionID)" }

    func undo() async throws(CrossingError) -> String? {
        let found = try await lines(["log", "--branches", "HEAD", "--fixed-strings", "--grep=\(mark)", "--format=%H%x09%P%x09%s"])
            .map { $0.split(separator: "\t", omittingEmptySubsequences: false).map(String.init) }
            .filter { $0.count == 3 && $0[2] == mark && MacCrossingSide.isSHA($0[0]) }
        guard let last = found.first else { return nil }
        let (commit, before) = (last[0], String(last[1].prefix { $0 != " " }))
        guard try await lines(["rev-parse", "HEAD"]) == [commit], MacCrossingSide.isSHA(before) else {
            return left(commit, "já há trabalho por cima dele, ou ele está em outro branch")
        }
        guard try await lines(["for-each-ref", "--contains", commit, "--format=%(refname)", "refs/remotes"]).isEmpty else {
            return left(commit, "ele já foi enviado pro remoto")
        }
        _ = try await lines(["reset", "-q", "--mixed", before])
        return nil
    }

    private func left(_ commit: String, _ why: String) -> String {
        "O commit que a travessia fez no \(place) (\(commit.prefix(10))) ficou lá, porque \(why). O trabalho está todo dentro dele."
    }

    private func lines(_ arguments: [String]) async throws(CrossingError) -> [String] {
        let r = await git(arguments)
        guard r.succeeded else { throw step("não consegui ver se ficou um commit da travessia no \(place): \(MacCrossingSide.why(r))") }
        return r.stdout.split(whereSeparator: \.isNewline).map(String.init)
    }
}
