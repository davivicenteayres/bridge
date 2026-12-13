import Darwin
import Foundation

public struct CommandCatalog: Sendable, Equatable, Codable {
    public var version: Int
    public var repos: [String: Repo]

    public struct Repo: Sendable, Equatable, Codable {
        public var channel: String
        public var source: String
        public var timeoutMinutes: Int?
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

    public static func load(path: String = defaultPath, requireRoot: Bool = true) throws(LoadError) -> CommandCatalog {
        var info = stat()
        guard lstat(path, &info) == 0 else { throw .missing(path) }
        if requireRoot {
            guard info.st_mode & S_IFMT == S_IFREG else { throw .notRootOwned(path) }
            var dir = path
            var current = info
            while true {
                guard current.st_uid == 0 else { throw .notRootOwned(dir) }
                guard current.st_mode & (S_IWGRP | S_IWOTH) == 0 else { throw .writableByOthers(dir) }
                let parent = (dir as NSString).deletingLastPathComponent
                if parent == dir || parent.isEmpty { break }
                dir = parent
                guard lstat(dir, &current) == 0 else { throw .unreadable(dir) }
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

    public func lookup(repo name: String, command: String, channel: String?) -> Lookup {
        guard let repo = repos[name] else { return .unknownRepo }
        if let channel, repo.channel != channel { return .wrongChannel(expected: repo.channel) }
        guard let argv = repo.commands[command] else { return .unknownCommand(available: repo.commands.keys.sorted()) }
        return .found(repo, argv: argv)
    }
}
