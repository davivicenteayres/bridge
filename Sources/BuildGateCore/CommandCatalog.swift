import Darwin
import Foundation

/// The closed list of what may run, per repo. Lives in a file owned by `root`
/// (`/usr/local/etc/kiwibridge/commands.json`), never in the repo: changing it takes the admin password.
///
///     {
///       "version": 1,
///       "repos": {
///         "kiwinotes": {
///           "channel": "kiwinotes",
///           "source": "code/kiwinotes",
///           "timeoutMinutes": 20,
///           "commands": { "test": ["swift", "test"] }
///         }
///       }
///     }
public struct CommandCatalog: Sendable, Equatable, Codable {
    public var version: Int
    public var repos: [String: Repo]

    public struct Repo: Sendable, Equatable, Codable {
        /// The kiwi channel whose agents may ask for this repo.
        public var channel: String
        /// Where the repo is inside WSL, relative to the home there (`code/kiwinotes`), for `ssh win`.
        public var source: String
        public var timeoutMinutes: Int?
        /// Name → argv. argv[0] is looked up in the runner's fixed PATH.
        public var commands: [String: [String]]

        public init(channel: String, source: String, timeoutMinutes: Int? = nil, commands: [String: [String]]) {
            self.channel = channel
            self.source = source
            self.timeoutMinutes = timeoutMinutes
            self.commands = commands
        }

        public var timeout: Duration { .seconds(60 * min(max(timeoutMinutes ?? 20, 1), 120)) }
    }

    public init(version: Int = 1, repos: [String: Repo]) {
        self.version = version
        self.repos = repos
    }

    public static let defaultPath = "/usr/local/etc/kiwibridge/commands.json"

    public enum LoadError: Error, Equatable, CustomStringConvertible {
        case missing(String)
        case notRootOwned(String)
        case writableByOthers(String)
        case unreadable(String)
        case invalid(String)

        public var description: String {
            switch self {
            case .missing(let p): "a lista de comandos não existe: \(p)"
            case .notRootOwned(let p): "a lista de comandos tem que ser do root: \(p)"
            case .writableByOthers(let p): "a lista de comandos (ou a pasta dela) não pode ser gravável por outros: \(p)"
            case .unreadable(let p): "não consegui ler a lista de comandos: \(p)"
            case .invalid(let why): "lista de comandos inválida: \(why)"
            }
        }
    }

    /// Loads and checks it. With `requireRoot`, the file and every folder above it must be owned
    /// by root and writable by nobody else, so no one but an admin can change what runs.
    public static func load(path: String = defaultPath, requireRoot: Bool = true) throws(LoadError) -> CommandCatalog {
        var info = stat()
        guard lstat(path, &info) == 0 else { throw .missing(path) }
        if requireRoot {
            guard info.st_mode & S_IFMT == S_IFREG else { throw .notRootOwned(path) }  // no symlinks
            var dir = path
            var current = info
            while true {
                guard current.st_uid == 0 else { throw .notRootOwned(dir) }
                guard current.st_mode & (S_IWGRP | S_IWOTH) == 0 else { throw .writableByOthers(dir) }
                let parent = (dir as NSString).deletingLastPathComponent
                if parent == dir || parent.isEmpty { break }
                dir = parent
                guard lstat(dir, &current) == 0 else { throw .unreadable(dir) }
                // A sticky, world-writable folder like /tmp would let others swap entries.
                if current.st_mode & S_IFMT == S_IFLNK { throw .notRootOwned(dir) }
            }
        }
        guard let data = FileManager.default.contents(atPath: path) else { throw .unreadable(path) }
        let catalog: CommandCatalog
        do { catalog = try JSONDecoder().decode(CommandCatalog.self, from: data) } catch {
            throw .invalid("JSON: \(error)")
        }
        if let problem = catalog.problem { throw .invalid(problem) }
        return catalog
    }

    /// The first thing wrong with it, or nil.
    public var problem: String? {
        guard version == 1 else { return "versão \(version) desconhecida" }
        for (name, repo) in repos {
            guard Validate.repo(name) else { return "nome de repo inválido: \(name)" }
            guard !repo.channel.isEmpty else { return "\(name): falta o canal" }
            guard Self.validSource(repo.source) else { return "\(name): source inválido (caminho relativo, sem ..)" }
            guard !repo.commands.isEmpty else { return "\(name): sem comandos" }
            for (command, argv) in repo.commands {
                guard Validate.commandName(command) else { return "\(name): nome de comando inválido: \(command)" }
                guard let program = argv.first, !program.isEmpty, !program.contains("/") || program.hasPrefix("/") else {
                    return "\(name).\(command): argv vazio ou programa com caminho relativo"
                }
            }
        }
        return nil
    }

    static func validSource(_ s: String) -> Bool {
        let allowed = Set("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789._/-")
        return !s.isEmpty && !s.hasPrefix("/") && !s.hasPrefix("-") && s.allSatisfy(allowed.contains)
            && !s.split(separator: "/").contains("..")
    }

    public enum Lookup: Equatable, Sendable {
        case found(Repo, argv: [String])
        case unknownRepo
        case wrongChannel(expected: String)
        case unknownCommand(available: [String])
    }

    /// Which argv a request from `channel` maps to.
    public func lookup(repo name: String, command: String, channel: String?) -> Lookup {
        guard let repo = repos[name] else { return .unknownRepo }
        if let channel, repo.channel != channel { return .wrongChannel(expected: repo.channel) }
        guard let argv = repo.commands[command] else { return .unknownCommand(available: repo.commands.keys.sorted()) }
        return .found(repo, argv: argv)
    }
}
