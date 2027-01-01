import Foundation

struct ProjectFolder: Sendable {
    enum Left: Sendable, Equatable { case asBefore, kept, notDone }

    let place: String
    let git: @Sendable ([String]) async -> CommandResult

    func leave(_ base: String) async -> Left {
        let status = await git(["status", "--porcelain", "--no-renames"])
        let gone = status.stdout.split(whereSeparator: \.isNewline).contains { $0.prefix(2).contains("D") }
        if status.succeeded, !gone, await git(["reset", "-q", "--keep", base]).succeeded { return .asBefore }
        return await git(["reset", "-q", "--mixed", base]).succeeded ? .kept : .notDone
    }

    func stayed(_ handle: String) -> String {
        "A pasta do projeto no \(place) mudou durante a travessia, e a Bridge não apagou nada lá: as mudanças do \(handle) e as novas continuam na pasta, sem commit. "
            + "Antes de mudar ele de computador outra vez, guarde ou descarte o que está lá."
    }

    func committed(over wip: String) -> String {
        "Entrou um commit na pasta do projeto no \(place) durante a travessia. A Bridge não apagou nada: ele continua lá, "
            + "por cima do commit dela (\(wip.prefix(10)))."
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
        return "A pasta do projeto no \(place) mudou durante a travessia. Antes de desfazer, a Bridge guardou tudo o que estava nela: "
            + "pra ver, rode `git show \(kept.prefix(10))` nessa pasta."
    }

    static func joined(_ why: String, _ kept: String?) -> String { kept.map { "\(why). \($0)" } ?? why }

    static func saying(_ undo: () async throws(CrossingError) -> String?) async -> String {
        do { return joined("", try await undo()) } catch { return ". \(error.description)" }
    }

    struct Unsaved: Error { let why: String }

    private func one(_ arguments: [String]) async throws(Unsaved) -> String {
        guard let first = try await lines(arguments).first, MacCrossingSide.isSHA(first) else { throw Unsaved(why: "saída inesperada do git") }
        return first
    }

    private func lines(_ arguments: [String]) async throws(Unsaved) -> [String] {
        let r = await git(arguments)
        guard r.succeeded else { throw Unsaved(why: MacCrossingSide.why(r)) }
        return r.stdout.split(whereSeparator: \.isNewline).map { $0.trimmingCharacters(in: .whitespaces) }
    }
}
