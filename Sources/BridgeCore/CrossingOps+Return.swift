import Foundation

// The way back over the same connections (T1041): the Mac reaches the WSL by `ssh win`, never the other
// way. The code goes by `git push` from the Mac to the WSL's repo, into a ref of its own.

extension LiveCrossingOps {
    /// Where a WIP commit is parked once its agent left: on the Windows after the crossing, on the
    /// Mac after the way back.
    func parkedRef(_ a: CrossingAgent) -> String { "refs/kiwibridge/travessia/\(a.sessionID)" }

    /// Finds the agent's Claude by its session (`--resume ID`). The `[e]` keeps the pattern from
    /// matching the shell that runs it.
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

    /// A checkout read from the Windows, before it goes back into a shell line there.
    static func isCheckout(_ was: MacCheckout) -> Bool {
        let headOK = isSHA(was.head) || (was.head.hasPrefix("refs/heads/") && isBranch(String(was.head.dropFirst("refs/heads/".count))))
        return headOK && (was.branchWas.map(isSHA) ?? true)
    }

    /// Git in the WSL's repo, without its hooks.
    func remoteGit(_ a: CrossingAgent) -> String {
        "cd \(projectDir(a)) || exit 2\ng() { git -c core.hooksPath=/dev/null \"$@\"; }\n"
    }

    // MARK: - Checks

    public func returnPreflight(_ r: CrossingRecord) async throws(CrossingError) {
        let a = r.agent
        let fm = FileManager.default
        for file in r.files where !file.optional && !fm.fileExists(atPath: file.macPath) {
            throw .refused("Não achei no Mac \(Self.what(file.kind)) do \(a.handle) (\(file.macPath)).", twin: false)
        }
        let head = await git(a, ["symbolic-ref", "-q", "--short", "HEAD"])
        let branch = head.stdout.trimmingCharacters(in: .whitespacesAndNewlines)
        guard head.succeeded, Self.isBranch(branch) else {
            throw .refused("O projeto no Mac não está num branch (HEAD solto): ponha num branch antes de mandar.", twin: false)
        }

        var script = """
            cd \(projectDir(a)) 2>/dev/null || { echo project=0; exit 0; }
            echo project=1
            [ -z "$(git status --porcelain)" ] && echo clean=1 || echo clean=0
            git rev-parse -q --verify \(Preset.shellQuote("refs/heads/\(branch)")) >/dev/null && echo branch=1 || echo branch=0

            """
        for file in r.files where file.kind == .key || file.kind == .conversation {
            script += "[ -e \(Self.remote(file.windowsPath)) ] && echo there=\(file.kind.rawValue)\n"
        }
        script += "exit 0"
        let res = await win(script)
        guard res.succeeded else { throw .refused("Não consegui olhar o Windows: \(Self.why(res))", twin: false) }
        let f = Self.fields(res.stdout)
        guard f["project"] == ["1"] else { throw .refused("O projeto ~/code/\(a.project) não existe mais no Windows.", twin: false) }
        if let there = f["there"]?.first, let kind = CrossingFile.Kind(rawValue: there) {
            throw .refused("O Windows já tem \(Self.what(kind)) do \(a.handle): nunca duas cópias.", twin: false)
        }
        guard f["clean"] == ["1"] else {
            throw .refused(
                "O repo no Windows (~/code/\(a.project)) tem mudanças sem commit: o código que volta do Mac precisa de um checkout limpo.", twin: false)
        }

        // The Windows' branch must be behind (or at) the Mac's, or checking out the Mac's there would
        // take commits off it. The Mac looks, from a ref of its own that it drops after.
        guard f["branch"] == ["1"] else { return }
        let fetch = await fetchBranch(a, branch, into: checkRef(a))
        guard fetch.succeeded else { throw .refused("Não consegui olhar o branch \(branch) do Windows: \(Self.why(fetch))", twin: false) }
        let behind = await git(a, ["merge-base", "--is-ancestor", checkRef(a), "refs/heads/\(branch)"])
        _ = await git(a, ["update-ref", "-d", checkRef(a)])
        switch behind.exitCode {
        case 0: return
        case 1: throw .refused(Self.windowsAhead(branch), twin: false)
        default: throw .refused("Não consegui comparar o branch \(branch) do Windows com o do Mac: \(Self.why(behind))", twin: false)
        }
    }

    // MARK: - The Claude process on the Mac

    /// A pid that is a running Claude now. Session files stay after their Claude ends, and the pid
    /// may belong to something else by then: only a live `claude` counts.
    func isClaude(_ pid: Int) async -> Bool {
        let r = await local("/bin/ps", ["-p", String(pid), "-o", "comm="], timeout: .seconds(5))
        return r.succeeded && r.stdout.trimmingCharacters(in: .whitespacesAndNewlines).hasSuffix("claude")
    }

    /// Every Claude on the Mac writing this conversation: the ones Claude Code lists in
    /// `~/.claude/sessions/<pid>.json` with its session (reopened any way: `--continue`, a `ccd`
    /// without the id), and the ones with `--resume <id>` on their line (closed with `pkill`).
    public func pauseOnMac(_ r: CrossingRecord) async throws(CrossingError) {
        let a = r.agent
        let sessions = URL(fileURLWithPath: mac.home).appending(path: ".claude/sessions")
        var listed: [Int] = []
        for (pid, info) in ClaudeSessionInfo.all(in: sessions).sorted(by: { $0.key < $1.key })
        where info.sessionId == a.sessionID && pid > 1 {
            if await isClaude(pid) { listed.append(pid) }
        }

        if let handle = r.macHandle { await launcher.stop(handle) }
        let pattern = Self.resumePattern(a)
        _ = await local("/usr/bin/pkill", ["-TERM", "-f", pattern])
        for pid in listed { _ = await local("/bin/kill", ["-TERM", String(pid)], timeout: .seconds(5)) }

        for attempt in 0..<waitTries {
            let look = await local("/usr/bin/pgrep", ["-f", pattern])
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

    // MARK: - Code

    public func commitOnMac(_ a: CrossingAgent) async throws(CrossingError) -> CodeSnapshot {
        let head = await git(a, ["symbolic-ref", "-q", "--short", "HEAD"])
        let branch = head.stdout.trimmingCharacters(in: .whitespacesAndNewlines)
        guard head.succeeded, Self.isBranch(branch) else { throw .failedBack(.commitWork, "o projeto no Mac não está num branch") }
        let sha = await git(a, ["rev-parse", "HEAD"])
        let base = sha.stdout.trimmingCharacters(in: .whitespacesAndNewlines)
        guard sha.succeeded, Self.isSHA(base) else { throw .failedBack(.commitWork, Self.why(sha)) }
        let status = await git(a, ["status", "--porcelain"])
        guard status.succeeded else { throw .failedBack(.commitWork, Self.why(status)) }
        guard !status.stdout.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return CodeSnapshot(branch: branch, base: base) }

        // `git add -A` takes what isn't ignored: `.env` and other ignored files never travel.
        let add = await git(a, ["add", "-A"])
        let commit =
            add.succeeded
            ? await git(a, ["-c", "commit.gpgsign=false", "commit", "-q", "--no-verify", "-m", "kiwibridge: volta \(a.sessionID)"])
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

    public func undoCommitOnMac(_ a: CrossingAgent, _ code: CodeSnapshot) async throws(CrossingError) {
        guard let wip = code.wip else { return }
        let head = await git(a, ["rev-parse", "HEAD"])
        guard head.succeeded, head.stdout.trimmingCharacters(in: .whitespacesAndNewlines) == wip else {
            throw .failedBack(.commitWork, "não desfiz o commit WIP no Mac: o branch andou depois dele")
        }
        let reset = await git(a, ["reset", "-q", "--mixed", code.base])
        guard reset.succeeded else { throw .failedBack(.commitWork, "não consegui desfazer o commit WIP no Mac: \(Self.why(reset))") }
    }

    public func sendCode(_ a: CrossingAgent, _ code: CodeSnapshot) async throws(CrossingError) -> MacCheckout {
        let inRef = incomingRef(a)
        // Straight to the WSL over ssh, never through GitHub; into a ref of its own, not the branch.
        let push = await local(
            mac.git,
            ["-C", a.macFolder, "-c", "core.hooksPath=/dev/null", "push", "--quiet", "--no-verify", codeSource(a), "+\(code.tip):\(inRef)"],
            environment: ["GIT_SSH_COMMAND": "\(mac.ssh) -o BatchMode=yes -o ConnectTimeout=5", "GIT_TERMINAL_PROMPT": "0"],
            timeout: .seconds(300))
        guard push.succeeded else { throw .failedBack(.sendCode, "não consegui levar o código pro Windows: \(Self.why(push))") }

        let branch = Preset.shellQuote(code.branch)
        let script =
            remoteGit(a) + """
                [ "$(g rev-parse -q --verify \(inRef))" = \(code.tip) ] || { g update-ref -d \(inRef); exit 3; }
                h=$(g symbolic-ref -q HEAD || g rev-parse HEAD) || exit 2
                echo "head=$h"
                w=$(g rev-parse -q --verify refs/heads/\(branch)) && echo "was=$w"
                if [ -n "$w" ] && ! g merge-base --is-ancestor "$w" \(code.tip); then g update-ref -d \(inRef); exit 5; fi
                [ -z "$(g status --porcelain)" ] || { g update-ref -d \(inRef); exit 6; }
                g checkout -q -B \(branch) \(code.tip) || exit 7
                \(code.wip != nil ? "g reset -q --mixed \(code.base) || exit 7" : ":")
                g update-ref -d \(inRef)
                exit 0
                """
        let r = await win(script, timeout: .seconds(120))
        let f = Self.fields(r.stdout)
        let was = MacCheckout(head: f["head"]?.first ?? "", branchWas: f["was"]?.first)
        switch (r.timedOut, r.exitCode) {
        case (false, 0):
            guard Self.isCheckout(was) else { throw .failedBack(.sendCode, "saída inesperada do git no Windows") }
            return was
        case (false, 3): throw .failedBack(.sendCode, "o código não chegou inteiro no Windows")
        case (false, 5): throw .failedBack(.sendCode, Self.windowsAhead(code.branch))
        case (false, 6): throw .failedBack(.sendCode, "o repo no Windows ganhou mudanças sem commit no meio da volta")
        case (false, 7):
            // Checked out halfway: put the Windows' checkout back before saying so.
            if Self.isCheckout(was) { try? await undoSendCode(a, code, was) }
            throw .failedBack(.sendCode, "o git falhou no Windows: \(Self.why(r))")
        default:
            throw .failedBack(.sendCode, Self.why(r))
        }
    }

    public func undoSendCode(_ a: CrossingAgent, _ code: CodeSnapshot, _ was: MacCheckout) async throws(CrossingError) {
        guard Self.isCheckout(was) else { throw .failedBack(.sendCode, "não sei como o repo do Windows estava") }
        // The Windows' checkout was clean before (preflight and sendCode): what's there now came from
        // the Mac, and is still on the Mac. Ignored files are left alone (no -x).
        let branchRef = Preset.shellQuote("refs/heads/\(code.branch)")
        var lines = ["g reset -q --hard && g clean -fdq || exit 3"]
        if was.head == "refs/heads/\(code.branch)" {
            if let before = was.branchWas { lines.append("g reset -q --hard \(before) || exit 3") }
        } else {
            lines.append(
                was.head.hasPrefix("refs/heads/")
                    ? "g checkout -q -f \(Preset.shellQuote(String(was.head.dropFirst("refs/heads/".count)))) || exit 3"
                    : "g checkout -q -f --detach \(was.head) || exit 3")
            lines.append(was.branchWas.map { "g update-ref \(branchRef) \($0) || exit 3" } ?? "g update-ref -d \(branchRef) || exit 3")
        }
        lines.append("g update-ref -d \(incomingRef(a))")
        let r = await win(remoteGit(a) + lines.joined(separator: "\n"), timeout: .seconds(120))
        guard r.succeeded else { throw .failedBack(.sendCode, "não consegui pôr o repo do Windows como estava: \(Self.why(r))") }
    }

    // MARK: - The Windows

    public func startOnWindows(_ a: CrossingAgent) async throws(CrossingError) {
        guard let preset = a.preset else { throw .failedBack(.startOnWindows, "não sei o preset do \(a.handle)") }
        let launch = WindowsAgentLaunch(project: a.project, tab: a.tab, preset: preset, extra: ["--resume", a.sessionID, a.returnPrompt])
        if let problem = await bridge.startAgent(launch) { throw .failedBack(.startOnWindows, problem) }
    }

    public func stopOnWindows(_ a: CrossingAgent) async throws(CrossingError) {
        // Only Claude processes of this session; none is fine. Waits up to 10 s for them to exit.
        let script = """
            pat=\(Preset.shellQuote(Self.resumePattern(a)))
            for p in $(pgrep -f "$pat"); do grep -qa claude /proc/$p/cmdline 2>/dev/null && kill -TERM $p; done
            i=0; while pgrep -f "$pat" >/dev/null; do i=$((i+1)); [ $i -gt 100 ] && exit 4; sleep 0.1; done
            exit 0
            """
        let r = await win(script, timeout: .seconds(20))
        guard r.succeeded else {
            throw .failedBack(.startOnWindows, r.exitCode == 4 ? "o Claude reaberto no Windows não fechou em 10 s" : Self.why(r))
        }
    }

    // MARK: - After it's back

    public func finishReturn(_ a: CrossingAgent, _ code: CodeSnapshot) async -> [String] {
        var warnings: [String] = []
        // The Mac's branch goes back to where the Windows' is now (the base, with the changes
        // uncommitted over there), so the next crossing finds them in step. The WIP stays in a ref.
        if let wip = code.wip {
            let head = await git(a, ["rev-parse", "HEAD"])
            let park =
                head.succeeded && head.stdout.trimmingCharacters(in: .whitespacesAndNewlines) == wip
                ? await git(a, ["update-ref", parkedRef(a), wip])
                : CommandResult(exitCode: 1, stderr: "o branch andou depois do commit WIP")
            let reset = park.succeeded ? await git(a, ["reset", "-q", "--hard", code.base]) : park
            if !reset.succeeded {
                warnings.append("O commit WIP da volta ficou no branch \(code.branch) do Mac (\(wip.prefix(10))): \(Self.why(reset)).")
            }
        }
        // The crossing's WIP, parked on the Windows when the agent left, isn't needed any more.
        let drop = await win(remoteGit(a) + "g update-ref -d \(parkedRef(a))")
        if !drop.succeeded { warnings.append("Não apaguei a \(parkedRef(a)) no Windows: \(Self.why(drop)).") }
        return warnings
    }
}
