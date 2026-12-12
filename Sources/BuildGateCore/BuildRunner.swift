import Foundation

/// What `kb-run-build` does, as the `kiwibuild` user: takes a job on stdin, checks it against the
/// root-owned list, clones the pinned commit from the mirror into a fresh folder and runs the command.
///
/// Every check the app did is done again here: the app runs as the owner, and this runs as someone else.
public struct BuildRunner: Sendable {
    public struct Paths: Sendable {
        /// Bare repos the app fetched from Windows. `kiwibuild` can read them, not write.
        public var mirrorRoot: String
        /// Where the clones go: inside `kiwibuild`'s home.
        public var workRoot: String
        public var catalogPath: String
        public var requireRootCatalog: Bool
        public var git: String

        public init(
            mirrorRoot: String = "/Users/Shared/kiwibridge/mirrors",
            workRoot: String,
            catalogPath: String = CommandCatalog.defaultPath,
            requireRootCatalog: Bool = true,
            git: String = "/usr/bin/git"
        ) {
            self.mirrorRoot = mirrorRoot
            self.workRoot = workRoot
            self.catalogPath = catalogPath
            self.requireRootCatalog = requireRootCatalog
            self.git = git
        }
    }

    /// Exit codes of `kb-run-build` that are about the runner, not the build.
    public enum Code: Int32, Sendable {
        case badJob = 64
        case badCatalog = 65
        case checkoutFailed = 66
        case commandNotFound = 67
        case timedOut = 124
    }

    /// The only PATH the build sees.
    public static let path = "/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin"

    public let paths: Paths
    let subprocess: any Subprocess
    let home: String

    public init(paths: Paths, home: String, subprocess: any Subprocess = SpawnSubprocess()) {
        self.paths = paths
        self.home = home
        self.subprocess = subprocess
    }

    /// Runs the job. Progress and the build's output go to `say`, line by line. Returns the exit code.
    public func run(stdin: Data, say: @escaping @Sendable (String) -> Void) async -> Int32 {
        guard stdin.count <= 4096, let job = try? JSONDecoder().decode(BuildJob.self, from: stdin), job.isValid else {
            say("kb-run-build: pedido inválido")
            return Code.badJob.rawValue
        }

        let catalog: CommandCatalog
        do { catalog = try CommandCatalog.load(path: paths.catalogPath, requireRoot: paths.requireRootCatalog) } catch {
            say("kb-run-build: \(error)")
            return Code.badCatalog.rawValue
        }
        guard case .found(let repo, let argv) = catalog.lookup(repo: job.repo, command: job.command, channel: nil) else {
            say("kb-run-build: \(job.repo)/\(job.command) não está na lista de comandos")
            return Code.badJob.rawValue
        }

        let mirror = "\(paths.mirrorRoot)/\(job.repo).git"
        let work = "\(paths.workRoot)/\(job.repo)"
        say("▸ checkout \(job.repo) @ \(job.commit)")
        if let problem = await checkout(mirror: mirror, work: work, commit: job.commit) {
            say("kb-run-build: \(problem)")
            return Code.checkoutFailed.rawValue
        }

        guard let program = Self.resolve(argv[0]) else {
            say("kb-run-build: programa não encontrado no PATH: \(argv[0])")
            return Code.commandNotFound.rawValue
        }
        say("▸ \(argv.joined(separator: " "))")
        let result = await subprocess.run(
            ProcessSpec(program, Array(argv.dropFirst()), environment: environment(), currentDirectory: work, timeout: repo.timeout),
            onLine: say)
        if let error = result.launchError {
            say("kb-run-build: \(error)")
            return Code.commandNotFound.rawValue
        }
        if result.timedOut {
            say("kb-run-build: passou do tempo (\(Int(repo.timeout.seconds / 60)) min) e foi cortado")
            return Code.timedOut.rawValue
        }
        return result.exitCode
    }

    /// A fresh clone each time, so nothing a build leaves (files, git hooks) reaches the next one.
    /// Returns what went wrong, or nil.
    func checkout(mirror: String, work: String, commit: String) async -> String? {
        let fm = FileManager.default
        if fm.fileExists(atPath: work) {
            do { try fm.removeItem(atPath: work) } catch { return "não consegui limpar \(work): \(error.localizedDescription)" }
        }
        do { try fm.createDirectory(atPath: paths.workRoot, withIntermediateDirectories: true) } catch {
            return "não consegui criar \(paths.workRoot): \(error.localizedDescription)"
        }

        // The mirror belongs to the owner: safe.directory lets git read it; hooks off everywhere.
        let base = ["-c", "safe.directory=*", "-c", "core.hooksPath=/dev/null", "-c", "protocol.file.allow=always"]
        let steps: [(String, [String])] = [
            ("clone", base + ["clone", "--quiet", "--no-checkout", "--no-hardlinks", mirror, work]),
            ("fetch", base + ["-C", work, "fetch", "--quiet", "--no-tags", "origin", "+refs/kb/\(commit):refs/kb/\(commit)"]),
            ("checkout", base + ["-C", work, "checkout", "--quiet", "--force", "--detach", commit]),
            ("rev-parse", base + ["-C", work, "rev-parse", "HEAD"]),
        ]
        for (name, arguments) in steps {
            let result = await subprocess.run(ProcessSpec(paths.git, arguments, environment: environment(), timeout: .seconds(300)))
            guard result.succeeded else {
                let detail = (result.launchError ?? result.stderr).trimmingCharacters(in: .whitespacesAndNewlines)
                return "git \(name) falhou: \(detail.prefix(300))"
            }
            if name == "rev-parse" {
                let head = result.stdout.trimmingCharacters(in: .whitespacesAndNewlines)
                guard head == commit else { return "o checkout parou em \(head), não em \(commit)" }
            }
        }
        return nil
    }

    func environment() -> [String: String] {
        [
            "HOME": home,
            "PATH": Self.path,
            "LANG": "en_US.UTF-8",
            "TMPDIR": "\(home)/tmp/",
            "USER": "kiwibuild",
            "LOGNAME": "kiwibuild",
            "GIT_TERMINAL_PROMPT": "0",
            "CI": "1",
        ]
    }

    /// argv[0] as an absolute path: as given, or the first match in `path`.
    static func resolve(_ program: String, path: String = BuildRunner.path) -> String? {
        let fm = FileManager.default
        if program.hasPrefix("/") { return fm.isExecutableFile(atPath: program) ? program : nil }
        for dir in path.split(separator: ":") {
            let candidate = "\(dir)/\(program)"
            if fm.isExecutableFile(atPath: candidate) { return candidate }
        }
        return nil
    }
}
