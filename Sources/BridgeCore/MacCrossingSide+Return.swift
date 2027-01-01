import Foundation

extension MacCrossingSide {
    func parkedRef(_ a: CrossingAgent) -> String { Self.parkedRefs + a.sessionID }
    static let parkedRefs = "refs/kiwibridge/travessia/"

    static func resumePattern(_ a: CrossingAgent) -> String { "resum[e] \(a.sessionID)" }

    static func what(_ kind: CrossingFile.Kind) -> String {
        switch kind {
        case .conversation: "a conversa"
        case .key: "a chave"
        case .cursor, .seen: "o cursor"
        }
    }

    static func windowsAhead(_ branch: String) -> String {
        "O branch \(branch) no Windows tem commits que o do Mac não tem: levar o código do Mac tiraria esses commits do branch. Junte os dois antes de mandar."
    }

    static func isCheckout(_ was: MacCheckout) -> Bool {
        let headOK = isSHA(was.head) || (was.head.hasPrefix("refs/heads/") && isBranch(String(was.head.dropFirst("refs/heads/".count))))
        return headOK && (was.branchWas.map(isSHA) ?? true)
    }

    func isClaude(_ pid: Int) async -> Bool {
        let r = await BridgeLog.probe(BridgeLog.notFound) { await local("/bin/ps", ["-p", String(pid), "-o", "comm="], timeout: .seconds(5)) }
        return r.succeeded && r.stdout.trimmingCharacters(in: .whitespacesAndNewlines).hasSuffix("claude")
    }

    func pauseOnMac(_ a: CrossingAgent) async throws(CrossingError) {
        let sessions = URL(fileURLWithPath: mac.home).appending(path: ".claude/sessions")
        var listed: [Int] = []
        for (pid, info) in ClaudeSessionInfo.all(in: sessions).sorted(by: { $0.key < $1.key })
        where info.sessionId == a.sessionID && pid > 1 {
            if await isClaude(pid) { listed.append(pid) }
        }

        let pattern = Self.resumePattern(a)
        _ = await BridgeLog.probe(BridgeLog.notFound) { await local("/usr/bin/pkill", ["-TERM", "-f", pattern]) }
        for pid in listed { _ = await local("/bin/kill", ["-TERM", String(pid)], timeout: .seconds(5)) }

        for attempt in 0..<waitTries {
            let look = await BridgeLog.probe(BridgeLog.notFound) { await local("/usr/bin/pgrep", ["-f", pattern]) }
            if look.exitCode != 0 && look.exitCode != 1 { throw .failedBack(.stopOnMac, Self.why(look)) }
            var left = look.exitCode == 0
            if !left {
                for pid in listed where await isClaude(pid) {
                    left = true
                    break
                }
            }
            if !left { return }
            if attempt < waitTries - 1 { try? await Task.sleep(for: waitStep) }
        }
        throw .failedBack(.stopOnMac, "o Claude do \(a.handle) ainda roda no Mac: feche a aba dele e tente de novo")
    }

    func commitOnMac(_ a: CrossingAgent) async throws(CrossingError) -> CodeSnapshot {
        let head = await git(a, ["symbolic-ref", "-q", "--short", "HEAD"])
        let branch = head.stdout.trimmingCharacters(in: .whitespacesAndNewlines)
        guard head.succeeded, Self.isBranch(branch) else { throw .failedBack(.commitWork, "o projeto no Mac não está num branch") }
        let sha = await git(a, ["rev-parse", "HEAD"])
        let base = sha.stdout.trimmingCharacters(in: .whitespacesAndNewlines)
        guard sha.succeeded, Self.isSHA(base) else { throw .failedBack(.commitWork, Self.why(sha)) }
        let status = await git(a, ["status", "--porcelain"])
        guard status.succeeded else { throw .failedBack(.commitWork, Self.why(status)) }
        guard !status.stdout.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return CodeSnapshot(branch: branch, base: base) }

        let add = await git(a, ["add", "-A"])
        let commit =
            add.succeeded
            ? await git(a, ["-c", "commit.gpgsign=false", "commit", "-q", "--no-verify", "-m", UnnotedCommit.markBack(a)])
            : add
        guard commit.succeeded else {
            _ = await git(a, ["reset", "-q"])
            throw .failedBack(.commitWork, "o commit WIP falhou no Mac: \(Self.why(commit))")
        }
        let wip = await git(a, ["rev-parse", "HEAD"])
        let wipSHA = wip.stdout.trimmingCharacters(in: .whitespacesAndNewlines)
        guard wip.succeeded, Self.isSHA(wipSHA) else { throw .failedBack(.commitWork, Self.why(wip)) }
        return CodeSnapshot(branch: branch, base: base, wip: wipSHA)
    }

    func undoUnnotedCommit(_ a: CrossingAgent) async throws(CrossingError) -> String? {
        try await UnnotedCommit(mark: UnnotedCommit.markBack(a), place: "Mac", step: { .failedBack(.commitWork, $0) }) { await git(a, $0) }.undo()
    }

    func undoCommitOnMac(_ a: CrossingAgent, _ code: CodeSnapshot) async throws(CrossingError) {
        guard let wip = code.wip else { return }
        let head = await git(a, ["rev-parse", "HEAD"])
        guard head.succeeded, head.stdout.trimmingCharacters(in: .whitespacesAndNewlines) == wip else {
            throw .failedBack(.commitWork, "não desfiz o commit WIP no Mac: o branch andou depois dele")
        }
        let reset = await git(a, ["reset", "-q", "--mixed", code.base])
        guard reset.succeeded else { throw .failedBack(.commitWork, "não consegui desfazer o commit WIP no Mac: \(Self.why(reset))") }
    }
}
