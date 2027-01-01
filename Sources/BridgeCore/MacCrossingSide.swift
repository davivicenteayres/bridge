import CryptoKit
import Foundation

public struct MacPaths: Sendable {
    public var home: String
    public var kiwi: String
    public var git = "/usr/bin/git"
    public var claude = "claude"

    public init(home: String = FileManager.default.homeDirectoryForCurrentUser.path) {
        self.home = home
        self.kiwi = "\(home)/.kiwi/bin/kiwi"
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

    static func kiwiSafe(_ s: String) -> String {
        let allowed = Set("abcdefghijklmnopqrstuvwxyz0123456789_.-")
        let out = s.unicodeScalars.map { c -> String in
            allowed.contains(Character(c)) ? String(c) : "~\(String(c.value, radix: 16))~"
        }.joined()
        if out == "." { return "~2e~" }
        if out == ".." { return "~2e~~2e~" }
        return out
    }

    static func claudeProjectFolder(_ cwd: String) -> String {
        String(cwd.map { $0.isASCII && ($0.isLetter || $0.isNumber) ? $0 : "-" })
    }

    func keyPath(_ a: CrossingAgent, _ seat: CrossingSeat) -> String { ".kiwi/identities/\(Self.kiwiSafe(seat.roomId))/\(Self.kiwiSafe(a.handle)).json" }
    func cursorPath(_ alias: String, _ a: CrossingAgent) -> String { ".kiwi/cursors/\(Self.kiwiSafe(alias))/\(Self.kiwiSafe(a.handle))" }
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

    func macChecks(_ a: CrossingAgent) async throws(CrossingError) {
        let fm = FileManager.default
        if let seat = a.seat, fm.fileExists(atPath: onMac(keyPath(a, seat))) {
            throw .refused("O Mac já tem uma chave de \(a.handle) nesse canal: um agente com esse nome já mora aqui.", twin: false)
        }
        let projects = onMac(".claude/projects")
        let existing = ((try? fm.contentsOfDirectory(atPath: projects)) ?? []).filter { fm.fileExists(atPath: "\(projects)/\($0)/\(a.sessionID).jsonl") }
        if !existing.isEmpty { throw .refused("O Mac já tem uma cópia da conversa \(a.sessionID): nunca duas cópias.", twin: false) }
    }

    func cleanRepo(_ a: CrossingAgent) async throws(CrossingError) {
        let fm = FileManager.default
        var isDir: ObjCBool = false
        guard fm.fileExists(atPath: a.macFolder, isDirectory: &isDir), isDir.boolValue else {
            throw .refused("O projeto não está no Mac (\(a.macFolder)): clone o repo aqui primeiro.", twin: false)
        }
        let status = await git(a, ["status", "--porcelain"])
        guard status.succeeded else { throw .refused("\(a.macFolder) não é um repo git: \(Self.why(status))", twin: false) }
        guard status.stdout.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            throw .refused("O repo no Mac tem mudanças sem commit em \(a.macFolder): o código que vem do Windows precisa de um checkout limpo.", twin: false)
        }
    }

    func incomingRef(_ a: CrossingAgent) -> String { "refs/kiwibridge/chegada/\(a.sessionID)" }

    static func losesCommits(_ branch: String) -> String {
        "O branch \(branch) no Mac tem commits que o do Windows não tem: trazer o código do Windows tiraria esses commits do branch. Junte os dois (ou apague o do Mac) antes de mover."
    }

    func placeCode(
        _ a: CrossingAgent, _ code: CodeSnapshot, fetch: () async throws(CrossingError) -> CommandResult
    ) async throws(CrossingError) -> MacCheckout {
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

        let fetched = try await fetch()
        guard fetched.succeeded else { throw .failed(.bringCode, "não consegui buscar o código do Windows: \(Self.why(fetched))") }
        let got = await git(a, ["rev-parse", incomingRef(a)])
        guard got.succeeded, got.stdout.trimmingCharacters(in: .whitespacesAndNewlines) == code.tip else {
            _ = await git(a, ["update-ref", "-d", incomingRef(a)])
            throw .failed(.bringCode, "o branch no Windows não está no commit esperado (\(code.tip.prefix(10)))")
        }

        if let before = checkout.branchWas {
            let behind = await git(a, ["merge-base", "--is-ancestor", before, code.tip])
            if behind.exitCode != 0 {
                _ = await git(a, ["update-ref", "-d", incomingRef(a)])
                throw .failed(.bringCode, behind.exitCode == 1 ? Self.losesCommits(code.branch) : Self.why(behind))
            }
        }

        var steps: [[String]] = [["checkout", "-q", "-B", code.branch, code.tip]]
        if code.wip != nil { steps.append(["reset", "-q", "--mixed", code.base]) }
        steps.append(["update-ref", "-d", incomingRef(a)])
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

    func undoBringCode(_ a: CrossingAgent, _ code: CodeSnapshot, _ was: MacCheckout) async throws(CrossingError) {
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
            if !r.succeeded, args.first != "update-ref" || args.last != incomingRef(a) { problems.append("git \(args[0]): \(Self.why(r))") }
        }
        if !problems.isEmpty { throw .failed(.bringCode, "não consegui pôr o repo do Mac como estava: \(problems.joined(separator: "; "))") }
    }

    static func sha256(_ data: Data) -> String { SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined() }

    static func step(_ kind: CrossingFile.Kind) -> CrossingStep {
        switch kind {
        case .conversation: .moveConversation
        case .key: .moveKey
        case .cursor, .seen: .moveCursor
        }
    }

    func seatBound(_ a: CrossingAgent) async -> Bool {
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
}
