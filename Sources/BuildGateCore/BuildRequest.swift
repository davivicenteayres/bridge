import Foundation

/// A build request as an agent writes it in a direct message to the `gate`:
///
///     kiwibuild v1
///     repo: kiwinotes
///     commit: 3f2a9c1e0b…   (40 hex)
///     comando: test
///     task: T12              (optional)
///     branch: t12-fix        (optional, only shown)
///
/// It may sit inside a ``` block. Anything else is refused: no free text, no unknown keys.
public struct BuildRequest: Sendable, Equatable, Codable {
    public var repo: String
    public var commit: String
    public var command: String
    public var task: String?
    public var branch: String?

    public init(repo: String, commit: String, command: String, task: String? = nil, branch: String? = nil) {
        self.repo = repo
        self.commit = commit
        self.command = command
        self.task = task
        self.branch = branch
    }

    public static let header = "kiwibuild v1"

    public static let formatHelp = """
        Formato (mensagem direta pro gate):
        ```
        kiwibuild v1
        repo: NOME
        commit: SHA_COMPLETO_DE_40_CARACTERES
        comando: NOME_DA_LISTA
        task: T12
        ```
        """

    public enum ParseResult: Equatable, Sendable {
        /// Not meant as a build request (doesn't start with the header).
        case notARequest
        case invalid(String)
        case request(BuildRequest)
    }

    public static func parse(_ body: String) -> ParseResult {
        var lines = body.replacingOccurrences(of: "\r\n", with: "\n")
            .split(separator: "\n", omittingEmptySubsequences: false)
            .map { $0.trimmingCharacters(in: .whitespaces) }
            .filter { !$0.isEmpty }
        // Code fences, with or without a language.
        if lines.first?.hasPrefix("```") == true { lines.removeFirst() }
        if lines.last == "```" { lines.removeLast() }

        guard let first = lines.first, first.lowercased() == header else { return .notARequest }

        var fields: [String: String] = [:]
        for line in lines.dropFirst() {
            guard let colon = line.firstIndex(of: ":") else { return .invalid("linha sem \"chave: valor\": \(line.prefix(60))") }
            let key = line[..<colon].trimmingCharacters(in: .whitespaces).lowercased()
            let value = line[line.index(after: colon)...].trimmingCharacters(in: .whitespaces)
            let canonical: String
            switch key {
            case "repo": canonical = "repo"
            case "commit", "sha": canonical = "commit"
            case "comando", "command": canonical = "command"
            case "task": canonical = "task"
            case "branch": canonical = "branch"
            default: return .invalid("chave desconhecida: \(key.prefix(30))")
            }
            guard fields[canonical] == nil else { return .invalid("\(canonical) aparece duas vezes") }
            fields[canonical] = value
        }

        guard let repo = fields["repo"], Validate.repo(repo) else {
            return .invalid("repo faltando ou inválido (letras minúsculas, números, . _ -)")
        }
        guard let commit = fields["commit"]?.lowercased(), Validate.commit(commit) else {
            return .invalid("commit faltando ou inválido: precisa do sha completo, 40 caracteres hex")
        }
        guard let command = fields["command"], Validate.commandName(command) else {
            return .invalid("comando faltando ou inválido (o nome de um comando da lista, ex.: test)")
        }
        if let task = fields["task"], !Validate.task(task) { return .invalid("task inválida (ex.: T12)") }
        if let branch = fields["branch"], !Validate.branch(branch) { return .invalid("branch inválido") }
        return .request(BuildRequest(repo: repo, commit: commit, command: command, task: fields["task"], branch: fields["branch"]))
    }
}

/// The same checks on both sides: the app and `kb-run-build`.
public enum Validate {
    public static func repo(_ s: String) -> Bool {
        matches(s, first: "abcdefghijklmnopqrstuvwxyz0123456789", rest: "abcdefghijklmnopqrstuvwxyz0123456789._-", max: 64)
            && !s.contains("..")
    }

    public static func commit(_ s: String) -> Bool {
        s.utf8.count == 40 && s.utf8.allSatisfy { (48...57).contains($0) || (97...102).contains($0) }
    }

    public static func commandName(_ s: String) -> Bool {
        matches(s, first: "abcdefghijklmnopqrstuvwxyz0123456789", rest: "abcdefghijklmnopqrstuvwxyz0123456789_-", max: 32)
    }

    public static func task(_ s: String) -> Bool {
        s.count >= 2 && s.count <= 8 && s.first == "T" && s.dropFirst().allSatisfy { $0.isASCII && $0.isNumber }
    }

    public static func branch(_ s: String) -> Bool {
        let allowed = Set("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789._/-")
        return !s.isEmpty && s.count <= 100 && s.allSatisfy(allowed.contains) && !s.hasPrefix("-")
    }

    private static func matches(_ s: String, first: String, rest: String, max: Int) -> Bool {
        guard let head = s.first, !s.isEmpty, s.count <= max, first.contains(head) else { return false }
        return s.dropFirst().allSatisfy(rest.contains)
    }
}

/// What the app hands `kb-run-build` on stdin. The runner trusts none of it and checks again.
public struct BuildJob: Sendable, Equatable, Codable {
    public var repo: String
    public var commit: String
    public var command: String

    public init(repo: String, commit: String, command: String) {
        self.repo = repo
        self.commit = commit
        self.command = command
    }

    public var isValid: Bool { Validate.repo(repo) && Validate.commit(commit) && Validate.commandName(command) }
}
