import BridgeCore
import BuildGateCore
import Foundation

public protocol SourceFetching: Sendable {
    func fetch(repo: String, source: String, commit: String) async throws(SourceMirror.FetchError) -> SourceMirror.CommitInfo
}

public protocol WindowsSource: Sendable {
    func mirrorBundle(source: String, haves: [String], to path: String) async -> CommandResult
    func download(_ path: String, to local: String, replace: Bool) async -> Result<WindowsFiles.RemoteFile?, WindowsFiles.Problem>
    func remove(_ path: String) async -> WindowsFiles.Problem?
}

public struct LiveWindowsSource: WindowsSource {
    let commands: WindowsCommands
    let files: WindowsFiles

    public init(bridge: WindowsBridge = WindowsBridge()) {
        commands = WindowsCommands(bridge: bridge)
        files = WindowsFiles(bridge: bridge)
    }

    public func mirrorBundle(source: String, haves: [String], to path: String) async -> CommandResult {
        await commands.mirrorBundle(source: source, haves: haves, to: path)
    }

    public func download(_ path: String, to local: String, replace: Bool) async -> Result<WindowsFiles.RemoteFile?, WindowsFiles.Problem> {
        await files.download(path, to: local, replace: replace)
    }

    public func remove(_ path: String) async -> WindowsFiles.Problem? { await files.remove(path) }
}

public struct SourceMirror: SourceFetching {
    public var root: String
    public var git: String
    let windows: any WindowsSource
    let subprocess: any Subprocess

    public init(
        root: String = "/Users/Shared/kiwibridge/mirrors", git: String = "/usr/bin/git", windows: any WindowsSource = LiveWindowsSource(),
        subprocess: any Subprocess = SpawnSubprocess()
    ) {
        self.root = root
        self.git = git
        self.windows = windows
        self.subprocess = subprocess
    }

    public struct CommitInfo: Sendable, Equatable {
        public var sha: String
        public var subject: String
        public var author: String
        public var date: String

        public init(sha: String, subject: String, author: String, date: String) {
            self.sha = sha
            self.subject = subject
            self.author = author
            self.date = date
        }
    }

    public enum FetchError: Error, Equatable, CustomStringConvertible {
        case windowsUnreachable
        case fetchFailed(String)
        case commitNotFound
        case gitFailed(String)

        public var description: String {
            switch self {
            case .windowsUnreachable:
                "o Windows não respondeu pelo ssh (desligado, fora da rede ou com os agentes estacionados), então não dá pra pegar o código. Peça de novo quando ele voltar."
            case .fetchFailed(let d): "não consegui trazer o repo do Windows: \(d)"
            case .commitNotFound: "esse commit não está em nenhum branch do repo no Windows (fez commit? está num branch?)"
            case .gitFailed(let d): "git falhou no Mac: \(d)"
            }
        }
    }

    static let sshFailed: Int32 = 255
    static let maxBranches = 2000

    public func fetch(repo: String, source: String, commit: String) async throws(FetchError) -> CommitInfo {
        guard Self.isSHA(commit) else { throw .commitNotFound }
        let mirror = "\(root)/\(repo).git"
        if !FileManager.default.fileExists(atPath: "\(mirror)/HEAD") {
            do {
                try FileManager.default.createDirectory(atPath: root, withIntermediateDirectories: true)
            } catch { throw .gitFailed("não consegui criar \(root): \(error.localizedDescription)") }
            try await git(["init", "--quiet", "--bare", mirror], what: "init")
        }

        let before = try await branches(mirror)
        let tag = String(UUID().uuidString.prefix(8)).lowercased()
        let remote = ".kiwibridge/gate-\(tag).bundle"
        let answer = await windows.mirrorBundle(source: source, haves: Array(Set(before.values)).sorted(), to: remote)
        if answer.exitCode == Self.sshFailed { throw .windowsUnreachable }
        let bundled = answer.succeeded
        guard bundled || answer.exitCode == WindowsCommands.nothingNew else {
            if answer.exitCode == 5 { _ = await windows.remove(remote) }
            throw .fetchFailed(Self.why(answer))
        }
        let listed = WindowsCommands.mirrorBranches(answer.stdout)
        guard listed.count <= Self.maxBranches else {
            if bundled { _ = await windows.remove(remote) }
            throw .fetchFailed("o repo tem branches demais (\(listed.count))")
        }
        if bundled { try await fetchBundle(remote, tag: tag, into: mirror) }
        try await align(mirror, to: listed)

        let contains = await subprocess.run(
            ProcessSpec(
                git, ["-C", mirror, "for-each-ref", "--count=1", "--format=%(refname)", "--contains", commit, "refs/heads/"],
                environment: gitEnvironment(), timeout: .seconds(30)))
        guard contains.succeeded, !contains.stdout.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { throw .commitNotFound }

        let log = await subprocess.run(
            ProcessSpec(
                git, ["-C", mirror, "log", "-1", "--format=%H%x00%s%x00%an%x00%cI", commit],
                environment: gitEnvironment(), timeout: .seconds(30)))
        let parts = log.stdout.trimmingCharacters(in: .newlines).components(separatedBy: "\u{0}")
        guard log.succeeded, parts.count == 4, parts[0] == commit else {
            throw .gitFailed("git log: \(Self.firstLine(log.stderr) ?? "saída inesperada")")
        }

        try await git(["-C", mirror, "update-ref", "refs/kb/\(commit)", commit], what: "update-ref")
        return CommitInfo(sha: parts[0], subject: parts[1], author: parts[2], date: parts[3])
    }

    func fetchBundle(_ remote: String, tag: String, into mirror: String) async throws(FetchError) {
        let local = "\(root)/.incoming/\(tag).bundle"
        let got = await windows.download(remote, to: local, replace: false)
        _ = await windows.remove(remote)
        defer { try? FileManager.default.removeItem(atPath: local) }
        switch got {
        case .failure(let problem): throw .fetchFailed("não consegui baixar o pacote do código: \(problem)")
        case .success(nil): throw .fetchFailed("o pacote do código sumiu do Windows")
        case .success: break
        }
        let fetched = await subprocess.run(
            ProcessSpec(
                git,
                [
                    "-c", "core.hooksPath=/dev/null", "-c", "transfer.fsckObjects=true",
                    "-C", mirror, "fetch", "--quiet", "--no-tags", local, "+refs/heads/*:refs/kb-incoming/*",
                ],
                environment: gitEnvironment(), timeout: .seconds(300)))
        guard fetched.succeeded else {
            throw .fetchFailed(Self.firstLine(fetched.launchError ?? fetched.stderr) ?? "erro \(fetched.exitCode)")
        }
    }

    func align(_ mirror: String, to listed: [String: String]) async throws(FetchError) {
        let current = try await branches(mirror)
        let incoming = await subprocess.run(
            ProcessSpec(git, ["-C", mirror, "for-each-ref", "--format=%(refname)", "refs/kb-incoming/"], environment: gitEnvironment(), timeout: .seconds(30)))
        guard incoming.succeeded else { throw .gitFailed("for-each-ref: \(Self.firstLine(incoming.stderr) ?? "erro \(incoming.exitCode)")") }
        var lines = ["start"]
        for (name, sha) in listed.sorted(by: { $0.key < $1.key }) where current[name] != sha { lines.append("update refs/heads/\(name) \(sha)") }
        for name in current.keys.sorted() where listed[name] == nil { lines.append("delete refs/heads/\(name)") }
        for ref in incoming.stdout.split(whereSeparator: \.isNewline) where ref.hasPrefix("refs/kb-incoming/") { lines.append("delete \(ref)") }
        guard lines.count > 1 else { return }
        lines += ["prepare", "commit"]
        let result = await subprocess.run(
            ProcessSpec(
                git, ["-C", mirror, "update-ref", "--stdin"], environment: gitEnvironment(), stdin: Data((lines.joined(separator: "\n") + "\n").utf8),
                timeout: .seconds(60)))
        guard result.succeeded else { throw .gitFailed("update-ref: \(Self.firstLine(result.launchError ?? result.stderr) ?? "erro \(result.exitCode)")") }
    }

    func branches(_ mirror: String) async throws(FetchError) -> [String: String] {
        let r = await subprocess.run(
            ProcessSpec(
                git, ["-C", mirror, "for-each-ref", "--format=%(objectname) %(refname)", "refs/heads/"], environment: gitEnvironment(),
                timeout: .seconds(30)))
        guard r.succeeded else { throw .gitFailed("for-each-ref: \(Self.firstLine(r.stderr) ?? "erro \(r.exitCode)")") }
        var found: [String: String] = [:]
        for line in r.stdout.split(whereSeparator: \.isNewline) {
            let parts = line.split(separator: " ")
            guard parts.count == 2, parts[1].hasPrefix("refs/heads/") else { continue }
            found[String(parts[1].dropFirst("refs/heads/".count))] = String(parts[0])
        }
        return found
    }

    private func git(_ arguments: [String], what: String) async throws(FetchError) {
        let result = await subprocess.run(ProcessSpec(git, arguments, environment: gitEnvironment(), timeout: .seconds(60)))
        guard result.succeeded else { throw .gitFailed("\(what): \(Self.firstLine(result.launchError ?? result.stderr) ?? "erro \(result.exitCode)")") }
    }

    func gitEnvironment() -> [String: String] {
        var env = ProcessInfo.processInfo.environment
        env["GIT_TERMINAL_PROMPT"] = "0"
        return env
    }

    static func isSHA(_ s: String) -> Bool { s.utf8.count == 40 && s.utf8.allSatisfy { (48...57).contains($0) || (97...102).contains($0) } }

    static func why(_ r: CommandResult) -> String {
        switch r.exitCode {
        case 126: "a pasta do repo não existe no Windows"
        case 127: "o git não está instalado no Windows"
        case WindowsCommands.notARepo: "a pasta no Windows não é um repo git"
        default: firstLine(r.stderr) ?? (r.timedOut ? "o Windows demorou demais" : "erro \(r.exitCode)")
        }
    }

    static func firstLine(_ text: String) -> String? {
        text.split(whereSeparator: \.isNewline).map { $0.trimmingCharacters(in: .whitespaces) }.first { !$0.isEmpty }
    }
}
