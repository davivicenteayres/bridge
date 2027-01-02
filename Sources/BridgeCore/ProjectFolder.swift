import Foundation

struct ProjectFolder: Sendable {
    enum Left: Sendable, Equatable { case asBefore, kept, notDone }

    let place: String
    let git: @Sendable ([String]) async -> CommandResult

    private var there: String { place == "Mac" ? Words.Places.mac : place }

    func leave(_ base: String) async -> Left {
        let status = await git(["status", "--porcelain", "--no-renames"])
        let gone = status.stdout.split(whereSeparator: \.isNewline).contains { $0.prefix(2).contains("D") }
        if status.succeeded, !gone, await git(["reset", "-q", "--keep", base]).succeeded { return .asBefore }
        return await git(["reset", "-q", "--mixed", base]).succeeded ? .kept : .notDone
    }

    func stayed(_ handle: String) -> String {
        Words.ProjectFolder.stayed(place: there, agent: handle)
    }

    func committed(over wip: String) -> String {
        Words.ProjectFolder.committed(place: there, commit: "\(wip.prefix(10))")
    }

    func keepBeforeUndoing(_ a: CrossingAgent, _ code: CodeSnapshot, _ was: MacCheckout) async throws(Unsaved) -> String? {
        let head = try await one(["rev-parse", "HEAD"])
        _ = try await lines(["add", "-A"])
        let tree = try await one(["write-tree"])
        let before = was.head == "refs/heads/\(code.branch)" ? was.branchWas : was.head
        let known = try await lines(["rev-parse"] + [code.tip, code.base, before].compactMap(\.self).flatMap { [$0, "\($0)^{tree}"] })
        guard !known.contains(tree) || !known.contains(head) else { return nil }
        let kept = try await one(
            [
                "-c", "user.name=Bridge", "-c", "user.email=bridge@kiwi.invalid", "-c", "commit.gpgsign=false", "commit-tree", tree, "-p", head, "-m",
                "kiwibridge: guardado antes de desfazer \(a.sessionID)",
            ])
        _ = try await lines(["update-ref", "refs/kiwibridge/guardado/\(a.sessionID)/\(kept.prefix(10))", kept])
        return Words.ProjectFolder.kept(place: there, commit: "\(kept.prefix(10))")
    }

    static func joined(_ why: String, _ kept: String?) -> String { kept.map { "\(why). \($0)" } ?? why }

    static func saying(_ undo: () async throws(CrossingError) -> String?) async -> String {
        do { return joined("", try await undo()) } catch { return ". \(error.description)" }
    }

    struct Unsaved: Error { let why: String }

    private func one(_ arguments: [String]) async throws(Unsaved) -> String {
        guard let first = try await lines(arguments).first, MacCrossingSide.isSHA(first) else { throw Unsaved(why: Words.ProjectFolder.oddGit) }
        return first
    }

    private func lines(_ arguments: [String]) async throws(Unsaved) -> [String] {
        let r = await git(arguments)
        guard r.succeeded else { throw Unsaved(why: MacCrossingSide.why(r)) }
        return r.stdout.split(whereSeparator: \.isNewline).map { $0.trimmingCharacters(in: .whitespaces) }
    }
}
