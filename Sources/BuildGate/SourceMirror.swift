import BuildGateCore
import Foundation

/// Gets the requested commit onto the Mac and says what it is.
public protocol SourceFetching: Sendable {
    func fetch(repo: String, source: String, commit: String) async throws(SourceMirror.FetchError) -> SourceMirror.CommitInfo
}

/// The app's side of getting code: bare mirrors in `/Users/Shared/kiwibridge/mirrors`, fetched from
/// the repo inside WSL over `ssh win`, as the owner. Fetching runs nothing from the repo, and the
/// `kiwibuild` user only gets to read the mirror, never the owner's ssh key.
public struct SourceMirror: SourceFetching {
    public var root: String
    public var sshHost: String
    public var git: String
    public var ssh: String
    let subprocess: any Subprocess

    public init(
        root: String = "/Users/Shared/kiwibridge/mirrors", sshHost: String = "win",
        git: String = "/usr/bin/git", ssh: String = "/usr/bin/ssh", subprocess: any Subprocess = SpawnSubprocess()
    ) {
        self.root = root
        self.sshHost = sshHost
        self.git = git
        self.ssh = ssh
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
        /// `ssh win` didn't answer: WSL is off (game mode) or Windows is unreachable.
        case windowsInGameMode
        case fetchFailed(String)
        /// The commit isn't on any branch (or HEAD) of the repo in WSL.
        case commitNotFound
        case gitFailed(String)

        public var description: String {
            switch self {
            case .windowsInGameMode: "o Windows está em modo jogo (WSL desligado), então não dá pra pegar o código. Peça de novo no modo código."
            case .fetchFailed(let d): "não consegui baixar o repo do Windows: \(d)"
            case .commitNotFound: "esse commit não está em nenhum branch do repo no Windows (fez commit? está num branch?)"
            case .gitFailed(let d): "git falhou no Mac: \(d)"
            }
        }
    }

    var sshCommand: String { "\(ssh) -o BatchMode=yes -o ConnectTimeout=5" }

    /// Brings the commit from WSL into the mirror, pins it at `refs/kb/<sha>` for `kb-run-build`,
    /// and returns what the Touch ID screen shows about it.
    public func fetch(repo: String, source: String, commit: String) async throws(FetchError) -> CommitInfo {
        let reach = await subprocess.run(ProcessSpec(ssh, ["-o", "BatchMode=yes", "-o", "ConnectTimeout=5", sshHost, "true"], timeout: .seconds(10)))
        guard reach.succeeded else { throw .windowsInGameMode }

        let mirror = "\(root)/\(repo).git"
        if !FileManager.default.fileExists(atPath: "\(mirror)/HEAD") {
            do {
                try FileManager.default.createDirectory(atPath: root, withIntermediateDirectories: true)
            } catch { throw .gitFailed("não consegui criar \(root): \(error.localizedDescription)") }
            try await git(["init", "--quiet", "--bare", mirror], what: "init")
        }

        let fetch = await subprocess.run(
            ProcessSpec(
                git,
                [
                    "-c", "core.hooksPath=/dev/null", "-c", "transfer.fsckObjects=true",
                    "-C", mirror, "fetch", "--quiet", "--no-tags", "--prune", "--force",
                    "\(sshHost):\(source)", "+refs/heads/*:refs/heads/*", "+HEAD:refs/kb/windows-head",
                ],
                environment: gitEnvironment(), timeout: .seconds(300)))
        guard fetch.succeeded else {
            throw .fetchFailed(Self.firstLine(fetch.launchError ?? fetch.stderr) ?? "erro \(fetch.exitCode)")
        }

        let exists = await subprocess.run(
            ProcessSpec(git, ["-C", mirror, "cat-file", "-e", "\(commit)^{commit}"], environment: gitEnvironment(), timeout: .seconds(30)))
        guard exists.succeeded else { throw .commitNotFound }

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

    private func git(_ arguments: [String], what: String) async throws(FetchError) {
        let result = await subprocess.run(ProcessSpec(git, arguments, environment: gitEnvironment(), timeout: .seconds(60)))
        guard result.succeeded else { throw .gitFailed("\(what): \(Self.firstLine(result.launchError ?? result.stderr) ?? "erro \(result.exitCode)")") }
    }

    func gitEnvironment() -> [String: String] {
        var env = ProcessInfo.processInfo.environment
        env["GIT_SSH_COMMAND"] = sshCommand
        env["GIT_TERMINAL_PROMPT"] = "0"
        return env
    }

    static func firstLine(_ text: String) -> String? {
        text.split(whereSeparator: \.isNewline).map { $0.trimmingCharacters(in: .whitespaces) }.first { !$0.isEmpty }
    }
}
