import CryptoKit
import Foundation

public struct MacPaths: Sendable {
    public var home: String
    public var git = "/usr/bin/git"
    public var claude = "claude"

    public init(home: String = FileManager.default.homeDirectoryForCurrentUser.path) {
        self.home = home
    }
}

public struct MacCrossingSide: Sendable {
    let runner: any CommandRunner
    let mac: MacPaths
    var waitTries = 20
    var waitStep: Duration = .milliseconds(500)

    public init(runner: any CommandRunner = ProcessRunner(), mac: MacPaths = MacPaths()) {
        self.runner = runner
        self.mac = mac
    }

    static func claudeProjectFolder(_ cwd: String) -> String {
        String(cwd.map { $0.isASCII && ($0.isLetter || $0.isNumber) ? $0 : "-" })
    }

    func onMac(_ relative: String) -> String { "\(mac.home)/\(relative)" }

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

    func git(_ a: CrossingAgent, _ arguments: [String], reading input: Data) async -> CommandResult {
        let words = ["-C", a.macFolder, "-c", "core.hooksPath=/dev/null"] + arguments
        return await runner.run(mac.git, words, stdin: input, timeout: .seconds(120), onLine: nil)
    }

    static func why(_ r: CommandResult) -> String {
        if r.timedOut { return Words.Crossing.tookLong }
        if r.exitCode == WindowsBridge.sshConnectionFailed { return Words.Crossing.windowsSilent }
        let line = (r.stderr + "\n" + r.stdout).split(whereSeparator: \.isNewline)
            .map { $0.trimmingCharacters(in: .whitespaces) }.first { !$0.isEmpty }
        return line.map { String($0.prefix(200)) } ?? Words.Crossing.exit(code: "\(r.exitCode)")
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

    func macChecks(_ a: CrossingAgent) async throws(CrossingError) {
        let fm = FileManager.default
        let projects = onMac(".claude/projects")
        let existing = ((try? fm.contentsOfDirectory(atPath: projects)) ?? []).filter { fm.fileExists(atPath: "\(projects)/\($0)/\(a.sessionID).jsonl") }
        if !existing.isEmpty { throw .refused(Words.Crossing.copyOnMac(id: a.sessionID), twin: false) }
    }

    func cleanRepo(_ a: CrossingAgent, orHas same: () async -> Bool) async throws(CrossingError) {
        let fm = FileManager.default
        var isDir: ObjCBool = false
        guard fm.fileExists(atPath: a.macFolder, isDirectory: &isDir), isDir.boolValue else {
            throw .refused(Words.Crossing.projectNotOnMac(folder: a.macFolder), twin: false)
        }
        let status = await git(a, ["status", "--porcelain"])
        guard status.succeeded else { throw .refused(Words.Crossing.notRepo(folder: a.macFolder, why: Self.why(status)), twin: false) }
        if status.stdout.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { return }
        guard await same() else {
            throw .refused(Words.Crossing.dirtyMac(folder: a.macFolder), twin: false)
        }
    }

    func incomingRef(_ a: CrossingAgent) -> String { "refs/kiwibridge/chegada/\(a.sessionID)" }

    static func losesCommits(_ branch: String) -> String {
        Words.Crossing.losesMac(branch: branch)
    }

    func placeCode(
        _ a: CrossingAgent, _ code: CodeSnapshot, fetch: () async throws(CrossingError) -> CommandResult, orHas same: () async -> Bool
    ) async throws(CrossingError) -> MacCheckout {
        let fetched = try await fetch()
        guard fetched.succeeded else { throw .failed(.bringCode, Words.Crossing.codeNotFetched(why: Self.why(fetched))) }
        let got = await git(a, ["rev-parse", incomingRef(a)])
        guard got.succeeded, got.stdout.trimmingCharacters(in: .whitespacesAndNewlines) == code.tip else {
            _ = await git(a, ["update-ref", "-d", incomingRef(a)])
            throw .failed(.bringCode, Words.Crossing.wrongCommit(commit: "\(code.tip.prefix(10))"))
        }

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

        if let before = checkout.branchWas {
            let behind = await git(a, ["merge-base", "--is-ancestor", before, code.tip])
            if behind.exitCode != 0 {
                _ = await git(a, ["update-ref", "-d", incomingRef(a)])
                throw .failed(.bringCode, behind.exitCode == 1 ? Self.losesCommits(code.branch) : Self.why(behind))
            }
        }

        let status = await git(a, ["status", "--porcelain"])
        guard status.succeeded, status.stdout.isEmpty else {
            _ = await git(a, ["update-ref", "-d", incomingRef(a)])
            if status.succeeded, let untouched = checkout.untouched(by: code), await same() {
                _ = await git(a, ["update-ref", "-d", parkedRef(a)])
                return untouched
            }
            let changed = Words.Crossing.dirtyOnArrival
            throw .failed(.bringCode, status.succeeded ? changed : Self.why(status))
        }

        var steps: [[String]] = [["checkout", "-q", "-B", code.branch, code.tip]]
        if code.wip != nil { steps.append(["reset", "-q", "--mixed", code.base]) }
        steps.append(["update-ref", "-d", incomingRef(a)])
        steps.append(["update-ref", "-d", parkedRef(a)])
        for args in steps {
            let r = await git(a, args)
            if !r.succeeded {
                let undone = await ProjectFolder.saying { () async throws(CrossingError) in try await undoBringCode(a, code, checkout) }
                throw .failed(.bringCode, Words.Crossing.gitFailedMac(command: "\(args[0])", why: Self.why(r), undone: undone))
            }
        }
        return checkout
    }

    func undoBringCode(_ a: CrossingAgent, _ code: CodeSnapshot, _ was: MacCheckout) async throws(CrossingError) -> String? {
        guard was.isUntouched != true else { return nil }
        let kept: String?
        do { kept = try await ProjectFolder(place: "Mac") { await git(a, $0) }.keepBeforeUndoing(a, code, was) } catch {
            throw .failed(.bringCode, Words.Crossing.codeKeptMac(why: error.why))
        }
        var steps: [[String]] = [["reset", "-q", "--hard"]]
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
            if !r.succeeded, args.first != "update-ref" || args.last != incomingRef(a) { problems.append("git \(args[0]): \(Self.why(r))") }
        }
        if !problems.isEmpty {
            throw .failed(.bringCode, ProjectFolder.joined(Words.Crossing.repoNotBackMac(why: problems.joined(separator: "; ")), kept))
        }
        return kept
    }

    static func sha256(_ data: Data) -> String { SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined() }
}
