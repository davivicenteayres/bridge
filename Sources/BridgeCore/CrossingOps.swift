import CryptoKit
import Foundation

/// Opens the moved Claude Code session on the Mac, in a terminal the person can see (a Rex tab, or
/// Terminal). The app plugs in the "+ Agente" launcher (T964, `MacLauncher`); the crossing only keeps
/// a handle (a Rex block, a pid) to close it again if the crossing is undone.
public protocol CrossingLauncher: Sendable {
    /// Runs `program arguments…` in `folder`. `tab` is the Rex tab's name. Returns the handle.
    func launch(folder: String, tab: String, program: String, arguments: [String]) async throws(CrossingError) -> String
    func stop(_ handle: String) async
}

/// Where things live on the Mac. Tests point `home` at a temp folder.
public struct MacPaths: Sendable {
    public var home: String
    public var kiwi: String
    public var git = "/usr/bin/git"
    public var ssh = "/usr/bin/ssh"
    public var claude = "claude"

    public init(home: String = FileManager.default.homeDirectoryForCurrentUser.path) {
        self.home = home
        self.kiwi = "\(home)/.kiwi/bin/kiwi"
    }
}

/// The crossing over the connections that already exist: `ssh win` to the WSL, and commands and
/// files on the Mac. The Mac always connects to the Windows, never the other way (no port on the Mac).
public struct LiveCrossingOps: CrossingOps {
    let bridge: WindowsBridge
    let runner: any CommandRunner
    let mac: MacPaths
    let launcher: any CrossingLauncher
    /// Where the Mac fetches the code from: the repo in the WSL over ssh (tests use a local folder).
    var codeSource: @Sendable (CrossingAgent) -> String
    /// How long to wait for a Claude to close: `waitTries` looks, `waitStep` apart.
    var waitTries = 20
    var waitStep: Duration = .milliseconds(500)
    /// kiwi in the WSL, from the remote shell's home.
    static let remoteKiwi = "\"$HOME\"/.kiwi/bin/kiwi"

    public init(bridge: WindowsBridge, runner: any CommandRunner = ProcessRunner(), mac: MacPaths = MacPaths(), launcher: any CrossingLauncher) {
        self.bridge = bridge
        self.runner = runner
        self.mac = mac
        self.launcher = launcher
        let host = bridge.config.linuxHost
        self.codeSource = { "\(host):code/\($0.project)" }
    }

    // MARK: - Paths

    /// kiwi's own escaping for file names (`safe()` in kiwi-channels `src/config/paths.ts`).
    static func kiwiSafe(_ s: String) -> String {
        let allowed = Set("abcdefghijklmnopqrstuvwxyz0123456789_.-")
        let out = s.unicodeScalars.map { c -> String in
            allowed.contains(Character(c)) ? String(c) : "~\(String(c.value, radix: 16))~"
        }.joined()
        if out == "." { return "~2e~" }
        if out == ".." { return "~2e~~2e~" }
        return out
    }

    /// Claude Code's project folder for a working directory: every character that isn't a letter
    /// or a digit becomes `-`. (`--resume` finds the session in any folder anyway: #840.)
    static func claudeProjectFolder(_ cwd: String) -> String {
        String(cwd.map { $0.isASCII && ($0.isLetter || $0.isNumber) ? $0 : "-" })
    }

    func keyPath(_ a: CrossingAgent) -> String { ".kiwi/identities/\(Self.kiwiSafe(a.roomId))/\(Self.kiwiSafe(a.handle)).json" }
    func cursorPath(_ alias: String, _ a: CrossingAgent) -> String { ".kiwi/cursors/\(Self.kiwiSafe(alias))/\(Self.kiwiSafe(a.handle))" }
    func onMac(_ relative: String) -> String { "\(mac.home)/\(relative)" }

    /// A path for the remote shell: home-relative ones start at "$HOME", the rest are quoted as is.
    static func remote(_ path: String) -> String {
        path.hasPrefix("/") ? Preset.shellQuote(path) : "\"$HOME\"/" + Preset.shellQuote(path)
    }

    func projectDir(_ a: CrossingAgent) -> String { Self.remote("code/\(a.project)") }

    // MARK: - Running things

    func win(_ command: String, stdin: Data? = nil, timeout: Duration = .seconds(30)) async -> CommandResult {
        await bridge.ssh(bridge.config.linuxHost, command, stdin: stdin, timeout: timeout)
    }

    func local(_ program: String, _ arguments: [String], environment: [String: String]? = nil, timeout: Duration = .seconds(30)) async -> CommandResult {
        if let environment {
            let pairs = environment.map { "\($0.key)=\($0.value)" }.sorted()
            return await runner.run("/usr/bin/env", pairs + [program] + arguments, timeout: timeout)
        }
        return await runner.run(program, arguments, timeout: timeout)
    }

    func git(_ a: CrossingAgent, _ arguments: [String], timeout: Duration = .seconds(60)) async -> CommandResult {
        await local(mac.git, ["-C", a.macFolder, "-c", "core.hooksPath=/dev/null"] + arguments, timeout: timeout)
    }

    static func why(_ r: CommandResult) -> String {
        if r.timedOut { return "demorou demais" }
        if r.exitCode == WindowsBridge.sshConnectionFailed { return "o Windows não respondeu (ele está livre, sem os agentes ligados?)" }
        let line = (r.stderr + "\n" + r.stdout).split(whereSeparator: \.isNewline)
            .map { $0.trimmingCharacters(in: .whitespaces) }.first { !$0.isEmpty }
        return line.map { String($0.prefix(200)) } ?? "saída \(r.exitCode)"
    }

    static func fields(_ text: String) -> [String: [String]] {
        var out: [String: [String]] = [:]
        for line in text.split(whereSeparator: \.isNewline) {
            guard let eq = line.firstIndex(of: "=") else { continue }
            out[String(line[..<eq]), default: []].append(String(line[line.index(after: eq)...]))
        }
        return out
    }

    static func isSHA(_ s: String) -> Bool { s.utf8.count == 40 && s.utf8.allSatisfy { (48...57).contains($0) || (97...102).contains($0) } }

    static func isBranch(_ s: String) -> Bool {
        !s.isEmpty && s.count <= 100 && !s.hasPrefix("-") && !s.contains("..")
            && s.allSatisfy { $0.isASCII && ($0.isLetter || $0.isNumber || "._/-".contains($0)) }
    }

    // MARK: - Checks

    public func kiwiVersions() async throws(CrossingError) -> (windows: String, mac: String) {
        async let w = win("\(Self.remoteKiwi) --version")
        async let m = local(mac.kiwi, ["--version"])
        let (wr, mr) = await (w, m)
        guard wr.succeeded else { throw .refused("Não consegui ver o kiwi no Windows: \(Self.why(wr))", twin: false) }
        guard mr.succeeded else { throw .refused("Não consegui ver o kiwi no Mac: \(Self.why(mr))", twin: false) }
        return (wr.stdout.trimmingCharacters(in: .whitespacesAndNewlines), mr.stdout.trimmingCharacters(in: .whitespacesAndNewlines))
    }

    public func preflight(_ a: CrossingAgent) async throws(CrossingError) -> [CrossingFile] {
        let key = keyPath(a), cursor = cursorPath(a.windowsAlias, a)
        let script = """
            cd \(projectDir(a)) 2>/dev/null || { echo project=0; exit 0; }
            echo project=1
            [ -f \(Self.remote(key)) ] && echo key=1 || echo key=0
            [ -f \(Self.remote(cursor)) ] && echo cursor=1 || echo cursor=0
            for f in "$HOME"/.claude/projects/*/\(a.sessionID).jsonl; do [ -f "$f" ] && echo "conversation=$f"; done
            b=$(git symbolic-ref -q --short HEAD) && echo "branch=$b"
            exit 0
            """
        let r = await win(script)
        guard r.succeeded else { throw .refused("Não consegui olhar o Windows: \(Self.why(r))", twin: false) }
        let f = Self.fields(r.stdout)
        guard f["project"] == ["1"] else { throw .refused("O projeto ~/code/\(a.project) não existe no Windows.", twin: false) }
        guard f["key"] == ["1"] else {
            // The key isn't where this kiwi keeps it: the layout changed, or the agent isn't on the Windows.
            throw .refused("Não achei a chave de \(a.handle) no kiwi do Windows.", twin: true)
        }
        let conversations = f["conversation"] ?? []
        guard conversations.count == 1, let conversation = conversations.first else {
            throw .refused(
                conversations.isEmpty
                    ? "Não achei a conversa \(a.sessionID) no Windows." : "A conversa \(a.sessionID) aparece em mais de uma pasta no Windows.", twin: false)
        }
        guard let branch = f["branch"]?.first, Self.isBranch(branch) else {
            throw .refused("O projeto no Windows não está num branch (HEAD solto): ponha num branch antes de mover.", twin: false)
        }

        // The Mac: no key with that name yet, no copy of the conversation, the repo there and clean.
        let fm = FileManager.default
        let macKey = onMac(keyPath(a))
        if fm.fileExists(atPath: macKey) {
            throw .refused("O Mac já tem uma chave de \(a.handle) nesse canal: um agente com esse nome já mora aqui.", twin: false)
        }
        let projects = onMac(".claude/projects")
        let existing = ((try? fm.contentsOfDirectory(atPath: projects)) ?? []).filter { fm.fileExists(atPath: "\(projects)/\($0)/\(a.sessionID).jsonl") }
        if !existing.isEmpty { throw .refused("O Mac já tem uma cópia da conversa \(a.sessionID): nunca duas cópias.", twin: false) }
        var isDir: ObjCBool = false
        guard fm.fileExists(atPath: a.macFolder, isDirectory: &isDir), isDir.boolValue else {
            throw .refused("O projeto não está no Mac (\(a.macFolder)): clone o repo aqui primeiro.", twin: false)
        }
        let status = await git(a, ["status", "--porcelain"])
        guard status.succeeded else { throw .refused("\(a.macFolder) não é um repo git: \(Self.why(status))", twin: false) }
        guard status.stdout.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            throw .refused("O repo no Mac tem mudanças sem commit em \(a.macFolder): o código que vem do Windows precisa de um checkout limpo.", twin: false)
        }

        if let why = await macBranchProblem(a, branch: branch) { throw .refused(why, twin: false) }

        let macConversation = "\(projects)/\(Self.claudeProjectFolder(a.macFolder))/\(a.sessionID).jsonl"
        let macCursor = onMac(cursorPath(a.macAlias, a))
        return [
            CrossingFile(kind: .conversation, windowsPath: conversation, macPath: macConversation),
            CrossingFile(kind: .key, windowsPath: key, macPath: macKey),
            CrossingFile(kind: .cursor, windowsPath: cursor, macPath: macCursor, optional: true),
            CrossingFile(kind: .seen, windowsPath: cursor + ".seen", macPath: macCursor + ".seen", optional: true),
        ]
    }

    // MARK: - The seat on the Windows

    func kiwiAs(_ a: CrossingAgent) -> String { "-c \(Preset.shellQuote(a.windowsAlias)) --as \(Preset.shellQuote(a.handle))" }

    public func holdSeat(_ a: CrossingAgent) async throws(CrossingError) -> String {
        let r = await win("cd \(projectDir(a)) && \(Self.remoteKiwi) seat hold \(kiwiAs(a))")
        guard r.succeeded else { throw .failed(.holdSeat, Self.why(r)) }
        let token = r.stdout.split(whereSeparator: \.isNewline).last.map(String.init)?.trimmingCharacters(in: .whitespaces) ?? ""
        guard CrossingAgent.isToken(token), token.count >= 20 else { throw .failed(.holdSeat, "o kiwi não devolveu o token do assento") }
        return token
    }

    public func giveSeatBack(_ a: CrossingAgent, token: String) async throws(CrossingError) {
        // The token goes on stdin: never on a command line, where `ps` would show it.
        let r = await win(
            "cd \(projectDir(a)) && IFS= read -r KIWI_SEAT_TOKEN && export KIWI_SEAT_TOKEN && \(Self.remoteKiwi) seat bind --harness claude --session \(a.sessionID) \(kiwiAs(a))",
            stdin: Data((token + "\n").utf8))
        guard r.succeeded else { throw .failed(.holdSeat, "não consegui devolver o assento no Windows: \(Self.why(r))") }
    }

    // MARK: - The Claude process on the Windows

    public func stopAgent(_ a: CrossingAgent) async throws(CrossingError) {
        // Only a claude process; already gone is fine. Waits up to 10 s for it to exit.
        let script = """
            p=\(a.pid)
            [ -e /proc/$p ] || exit 0
            grep -qa claude /proc/$p/cmdline || exit 3
            kill -TERM $p
            i=0; while kill -0 $p 2>/dev/null; do i=$((i+1)); [ $i -gt 100 ] && exit 4; sleep 0.1; done
            """
        let r = await win(script, timeout: .seconds(20))
        switch (r.timedOut, r.exitCode) {
        case (false, 0): return
        case (false, 3): throw .failed(.stopAgent, "o processo \(a.pid) não é o Claude do agente (a lista está velha?)")
        case (false, 4): throw .failed(.stopAgent, "o Claude não fechou em 10 s")
        default: throw .failed(.stopAgent, Self.why(r))
        }
    }

    public func restartAgent(_ a: CrossingAgent) async throws(CrossingError) {
        guard let preset = a.preset else {
            throw .failed(.stopAgent, "reabra o agente no Windows com `--resume \(a.sessionID)` (não sei o preset dele)")
        }
        let launch = WindowsAgentLaunch(project: a.project, tab: a.tab, preset: preset, extra: ["--resume", a.sessionID])
        if let problem = await bridge.startAgent(launch) { throw .failed(.stopAgent, "não consegui reabrir o agente no Windows: \(problem)") }
    }

    // MARK: - Code

    public func commitWork(_ a: CrossingAgent) async throws(CrossingError) -> CodeSnapshot {
        // `git add -A` takes what isn't ignored: `.env` and other ignored files never travel.
        let script = """
            cd \(projectDir(a)) || exit 2
            b=$(git symbolic-ref -q --short HEAD) || exit 3
            echo "branch=$b"
            echo "base=$(git rev-parse HEAD)"
            if [ -n "$(git status --porcelain)" ]; then
              git add -A && git -c core.hooksPath=/dev/null -c commit.gpgsign=false commit -q --no-verify -m 'kiwibridge: travessia \(a.sessionID)' || { git reset -q; exit 4; }
              echo "wip=$(git rev-parse HEAD)"
            fi
            """
        let r = await win(script, timeout: .seconds(60))
        guard r.succeeded else {
            throw .failed(.commitWork, r.exitCode == 3 ? "o projeto não está num branch" : r.exitCode == 4 ? "o commit WIP falhou" : Self.why(r))
        }
        let f = Self.fields(r.stdout)
        guard let branch = f["branch"]?.first, Self.isBranch(branch), let base = f["base"]?.first, Self.isSHA(base) else {
            throw .failed(.commitWork, "saída inesperada do git no Windows")
        }
        let wip = f["wip"]?.first
        if let wip, !Self.isSHA(wip) { throw .failed(.commitWork, "saída inesperada do git no Windows") }
        return CodeSnapshot(branch: branch, base: base, wip: wip)
    }

    public func undoCommit(_ a: CrossingAgent, _ code: CodeSnapshot) async throws(CrossingError) {
        guard let wip = code.wip else { return }
        let r = await win("cd \(projectDir(a)) && [ \"$(git rev-parse HEAD)\" = \(wip) ] && git reset -q --mixed \(code.base)")
        guard r.succeeded else { throw .failed(.commitWork, "não consegui desfazer o commit WIP no Windows (o branch andou?): \(Self.why(r))") }
    }

    func incomingRef(_ a: CrossingAgent) -> String { "refs/kiwibridge/chegada/\(a.sessionID)" }
    func checkRef(_ a: CrossingAgent) -> String { "refs/kiwibridge/conferencia/\(a.sessionID)" }

    func fetchBranch(_ a: CrossingAgent, _ branch: String, into ref: String) async -> CommandResult {
        await local(
            mac.git,
            [
                "-C", a.macFolder, "-c", "core.hooksPath=/dev/null", "-c", "transfer.fsckObjects=true", "fetch", "--quiet", "--no-tags",
                codeSource(a), "+refs/heads/\(branch):\(ref)",
            ],
            environment: ["GIT_SSH_COMMAND": "\(mac.ssh) -o BatchMode=yes -o ConnectTimeout=5", "GIT_TERMINAL_PROMPT": "0"],
            timeout: .seconds(300))
    }

    static func losesCommits(_ branch: String) -> String {
        "O branch \(branch) no Mac tem commits que o do Windows não tem: trazer o código do Windows tiraria esses commits do branch. Junte os dois (ou apague o do Mac) antes de mover."
    }

    /// Before anything is touched: the task branch on the Mac, if it exists, must be behind (or at)
    /// the Windows' one, or `checkout -B` would take the Mac's own commits off it. The Windows'
    /// branch is fetched into a ref of its own just to look, and the ref is dropped after.
    func macBranchProblem(_ a: CrossingAgent, branch: String) async -> String? {
        let mine = await git(a, ["rev-parse", "-q", "--verify", "refs/heads/\(branch)"])
        guard mine.succeeded else { return nil }  // no such branch on the Mac: nothing to lose
        let fetch = await fetchBranch(a, branch, into: checkRef(a))
        guard fetch.succeeded else { return "Não consegui olhar o branch \(branch) do Windows: \(Self.why(fetch))" }
        let behind = await git(a, ["merge-base", "--is-ancestor", "refs/heads/\(branch)", checkRef(a)])
        _ = await git(a, ["update-ref", "-d", checkRef(a)])
        switch behind.exitCode {
        case 0: return nil
        case 1: return Self.losesCommits(branch)
        default: return "Não consegui comparar o branch \(branch) do Mac com o do Windows: \(Self.why(behind))"
        }
    }

    public func bringCode(_ a: CrossingAgent, _ code: CodeSnapshot) async throws(CrossingError) -> MacCheckout {
        let symbolic = await git(a, ["symbolic-ref", "-q", "HEAD"])
        let head: String
        if symbolic.succeeded {
            head = symbolic.stdout.trimmingCharacters(in: .whitespacesAndNewlines)
        } else {
            let sha = await git(a, ["rev-parse", "HEAD"])
            guard sha.succeeded else { throw .failed(.bringCode, Self.why(sha)) }
            head = sha.stdout.trimmingCharacters(in: .whitespacesAndNewlines)
        }
        let was = await git(a, ["rev-parse", "-q", "--verify", "refs/heads/\(code.branch)"])
        let checkout = MacCheckout(head: head, branchWas: was.succeeded ? was.stdout.trimmingCharacters(in: .whitespacesAndNewlines) : nil)

        // Straight from the WSL over ssh, never through GitHub.
        let fetch = await fetchBranch(a, code.branch, into: incomingRef(a))
        guard fetch.succeeded else { throw .failed(.bringCode, "não consegui buscar o código do Windows: \(Self.why(fetch))") }
        let got = await git(a, ["rev-parse", incomingRef(a)])
        guard got.succeeded, got.stdout.trimmingCharacters(in: .whitespacesAndNewlines) == code.tip else {
            _ = await git(a, ["update-ref", "-d", incomingRef(a)])
            throw .failed(.bringCode, "o branch no Windows não está no commit esperado (\(code.tip.prefix(10)))")
        }

        // Checked again against the exact commit that came (the preflight looked before the WIP).
        if let before = checkout.branchWas {
            let behind = await git(a, ["merge-base", "--is-ancestor", before, code.tip])
            if behind.exitCode != 0 {
                _ = await git(a, ["update-ref", "-d", incomingRef(a)])
                throw .failed(.bringCode, behind.exitCode == 1 ? Self.losesCommits(code.branch) : Self.why(behind))
            }
        }

        // Checkout, then undo the WIP: the files arrive as they were, uncommitted.
        var steps: [[String]] = [["checkout", "-q", "-B", code.branch, code.tip]]
        if code.wip != nil { steps.append(["reset", "-q", "--mixed", code.base]) }
        steps.append(["update-ref", "-d", incomingRef(a)])
        // A WIP an earlier way back parked here: what it had is in the code that just came.
        steps.append(["update-ref", "-d", parkedRef(a)])
        for args in steps {
            let r = await git(a, args)
            if !r.succeeded {
                try? await undoBringCode(a, code, checkout)
                throw .failed(.bringCode, "git \(args[0]) falhou no Mac: \(Self.why(r))")
            }
        }
        return checkout
    }

    public func undoBringCode(_ a: CrossingAgent, _ code: CodeSnapshot, _ was: MacCheckout) async throws(CrossingError) {
        // The Mac's checkout was clean before (preflight): what's dirty or untracked now came with the
        // crossing, and is still on the Windows. Ignored files are left alone (no -x).
        var steps: [[String]] = [["reset", "-q", "--hard"], ["clean", "-fdq"]]
        let branchRef = "refs/heads/\(code.branch)"
        if was.head == branchRef {
            if let before = was.branchWas { steps += [["reset", "-q", "--hard", before]] }
        } else {
            steps.append(
                was.head.hasPrefix("refs/heads/")
                    ? ["checkout", "-q", "-f", String(was.head.dropFirst("refs/heads/".count))]
                    : ["checkout", "-q", "-f", "--detach", was.head])
            steps.append(was.branchWas.map { ["update-ref", branchRef, $0] } ?? ["update-ref", "-d", branchRef])
        }
        steps.append(["update-ref", "-d", incomingRef(a)])
        var problems: [String] = []
        for args in steps {
            let r = await git(a, args)
            // The incoming ref may already be gone.
            if !r.succeeded, args.first != "update-ref" || args.last != incomingRef(a) { problems.append("git \(args[0]): \(Self.why(r))") }
        }
        if !problems.isEmpty { throw .failed(.bringCode, "não consegui pôr o repo do Mac como estava: \(problems.joined(separator: "; "))") }
    }

    // MARK: - Files

    static func sha256(_ data: Data) -> String { SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined() }

    static func step(_ kind: CrossingFile.Kind) -> CrossingStep {
        switch kind {
        case .conversation: .moveConversation
        case .key: .moveKey
        case .cursor, .seen: .moveCursor
        }
    }

    public func moveToMac(_ file: CrossingFile) async throws(CrossingError) -> Bool {
        let step = Self.step(file.kind)
        let fm = FileManager.default
        // A key or a conversation never lands on top of another; the cursor may (an old one).
        if fm.fileExists(atPath: file.macPath), file.kind == .key || file.kind == .conversation {
            throw .failed(step, "já existe no Mac: \(file.macPath)")
        }
        let path = Self.remote(file.windowsPath)
        let read = await win(
            "f=\(path); [ -f \"$f\" ] || { echo none; exit 0; }; sha256sum < \"$f\" | cut -c1-64; base64 -w0 < \"$f\"; echo", timeout: .seconds(120))
        guard read.succeeded else { throw .failed(step, Self.why(read)) }
        let lines = read.stdout.split(whereSeparator: \.isNewline).map(String.init)
        if lines.first == "none" {
            if file.optional { return false }
            throw .failed(step, "o arquivo sumiu do Windows antes de vir")
        }
        guard lines.count >= 1, lines[0].count == 64 else { throw .failed(step, "saída inesperada do Windows") }
        let encoded = lines.count >= 2 ? lines[1] : ""
        guard let data = Data(base64Encoded: encoded), Self.sha256(data) == lines[0] else {
            throw .failed(step, "o arquivo chegou diferente do que saiu (hash não confere)")
        }
        do { try PrivateFile.write(data, to: file.macPath) } catch {
            throw .failed(step, "não consegui gravar no Mac: \(error.localizedDescription)")
        }

        // Now it leaves the Windows, and we look again to be sure it's gone: never two copies.
        let remove = await win("f=\(path); rm -f -- \"$f\" && [ ! -e \"$f\" ]")
        let gone = remove.succeeded ? await win("[ ! -e \(path) ]") : remove
        guard gone.succeeded else {
            try? fm.removeItem(atPath: file.macPath)
            throw .failed(step, "não consegui apagar no Windows, então desfiz no Mac: \(Self.why(gone))")
        }
        return true
    }

    public func moveToWindows(_ file: CrossingFile) async throws(CrossingError) -> Bool {
        let step = Self.step(file.kind)
        let fm = FileManager.default
        guard let data = fm.contents(atPath: file.macPath) else {
            if file.optional { return false }
            throw .failed(step, "não achei no Mac pra levar: \(file.macPath)")
        }
        let path = Self.remote(file.windowsPath)
        // A key or a conversation never lands on top of another; the cursor may (an old one).
        let keep = file.kind == .key || file.kind == .conversation ? "[ -e \"$f\" ] && exit 5; " : ""
        let script = """
            f=\(path); \(keep)umask 077; mkdir -p "$(dirname "$f")" && base64 -d > "$f.kb" && mv "$f.kb" "$f" && sha256sum < "$f" | cut -c1-64
            """
        let r = await win(script, stdin: Data(data.base64EncodedString().utf8), timeout: .seconds(120))
        guard r.succeeded else {
            throw .failed(step, r.exitCode == 5 ? "já existe no Windows: \(file.windowsPath)" : "não consegui levar ao Windows: \(Self.why(r))")
        }
        guard r.stdout.trimmingCharacters(in: .whitespacesAndNewlines) == Self.sha256(data) else {
            _ = await win("rm -f -- \(path)")
            throw .failed(step, "chegou diferente no Windows (hash não confere)")
        }
        // Gone from the Mac, and looked at again: never two copies.
        try? fm.removeItem(atPath: file.macPath)
        if fm.fileExists(atPath: file.macPath) {
            _ = await win("rm -f -- \(path)")
            throw .failed(step, "não consegui apagar no Mac, então desfiz no Windows: \(file.macPath)")
        }
        return true
    }

    // MARK: - The Mac

    public func startOnMac(_ a: CrossingAgent, prompt: String) async throws(CrossingError) -> String {
        let extra = ["--resume", a.sessionID, prompt]
        let arguments = a.preset?.arguments(extra: extra) ?? extra
        return try await launcher.launch(folder: a.macFolder, tab: a.tab, program: a.preset?.program ?? mac.claude, arguments: arguments)
    }

    public func stopOnMac(_ handle: String) async { await launcher.stop(handle) }

    public func seatBound(_ a: CrossingAgent) async -> Bool {
        // `kiwi seat list --json` (T903, #961), read-only. Before it exists, the seat records in the
        // Mac's kiwi config (only the bindings are read).
        let list = await local(mac.kiwi, ["seat", "list", "--json"], timeout: .seconds(15))
        if list.succeeded, let bound = Self.seatInList(list.stdout, a) { return bound }
        guard let data = FileManager.default.contents(atPath: onMac(".kiwi/config.json")) else { return false }
        return Self.seatInConfig(data, a)
    }

    static func seatInList(_ json: String, _ a: CrossingAgent) -> Bool? {
        struct List: Decodable {
            struct Seat: Decodable { var channel: String?; var handle: String?; var session: String?; var stale: Bool? }
            var version: Int
            var seats: [Seat]
        }
        guard let list = try? JSONDecoder().decode(List.self, from: Data(json.utf8)), list.version == 1 else { return nil }
        // By name and session, not channel: if the Mac wasn't in the channel, `kiwi join` names it
        // there and the name may differ from the one we guessed (#1092). The session is unique.
        return list.seats.contains { $0.handle == a.handle && $0.session == a.sessionID && $0.stale != true }
    }

    static func seatInConfig(_ data: Data, _ a: CrossingAgent) -> Bool {
        struct Binding: Decodable {
            let handle: String?
            let session: String?
            let held: Bool
            enum CodingKeys: String, CodingKey {
                case handle = "as"
                case session
                case hold
            }
            init(from decoder: any Decoder) throws {
                let c = try decoder.container(keyedBy: CodingKeys.self)
                handle = try? c.decodeIfPresent(String.self, forKey: .handle)
                session = try? c.decodeIfPresent(String.self, forKey: .session)
                held = c.contains(.hold)
            }
        }
        struct Bindings: Decodable {
            let records: [Binding]
            init(from decoder: any Decoder) throws {
                if let one = try? Binding(from: decoder) {
                    records = [one]
                } else {
                    records = (try? [Lenient<Binding>](from: decoder))?.values() ?? []
                }
            }
        }
        struct Root: Decodable { let bindings: [String: Bindings] }
        guard let root = JSONDecoder.lenient(Root.self, from: data) else { return false }
        return root.bindings.values.flatMap(\.records).contains {
            $0.handle == a.handle && $0.session == a.sessionID && !$0.held
        }
    }

    // MARK: - After arrival

    public func releaseWindows(_ a: CrossingAgent, _ code: CodeSnapshot) async -> [String] {
        var warnings: [String] = []
        switch await bridge.releaseAgent(sessionID: a.sessionID) {
        case .released, .notFound: break
        case .stillRunning: warnings.append("O Windows diz que a sessão \(a.sessionID) ainda roda lá: confira antes de religar o Windows.")
        case .failed(let why): warnings.append("Não tirei o agente do retrato do Windows (\(why)): o próximo `win up` pode reabrir ele lá.")
        }
        // The WIP is parked in a ref on the Windows and the branch goes back to its base, so the
        // Windows' checkout is clean for the way back. Nothing is lost: the WIP commit stays in the ref.
        if let wip = code.wip {
            let r = await win(
                "cd \(projectDir(a)) && [ \"$(git rev-parse HEAD)\" = \(wip) ] && git update-ref \(parkedRef(a)) \(wip) && git reset -q --hard \(code.base)")
            if !r.succeeded {
                warnings.append("O código do Windows ficou com o commit WIP da travessia (\(wip.prefix(10))): \(Self.why(r)).")
            }
        }
        return warnings
    }
}
