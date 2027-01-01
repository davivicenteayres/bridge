import CryptoKit
import Foundation
import TestSupport

@testable import BridgeCore

struct CrossingProof {
    let world: World
    let name: String
    let macFolder: String
    let windowsFolder: String
    let windowsRelative: String

    static let branch = "prova"
    static let first = "KB-INICIO"

    init(_ world: World, name: String) {
        self.world = world
        self.name = name
        macFolder = world.data.appending(path: name).path
        windowsFolder = "\(world.windowsFolder)\\\(name)"
        windowsRelative = "\(world.windowsRelative)/\(name)"
    }

    static func bigFile(_ round: Int, _ side: Side) -> String { "grande-\(round)-\(side.rawValue.lowercased()).txt" }

    static func word(_ round: Int, _ side: Side) -> String { "KB-\(side == .mac ? "M" : "W")\(round)" }

    func macGit(_ arguments: String...) async throws -> String {
        let ran = await ProcessRunner().run("/usr/bin/git", ["-C", macFolder] + arguments, timeout: .seconds(60))
        try check(ran.succeeded, "git \(arguments.first ?? "") no Mac: \(ran.stderr)")
        return ran.stdout.trimmingCharacters(in: .newlines)
    }

    func windowsGit(_ arguments: String..., in folder: String? = nil) async throws -> String {
        let ran = await world.windows.git(arguments, in: folder ?? windowsFolder)
        try check(ran.succeeded, "git \(arguments.first ?? "") no Windows: \(ran.stderr)")
        return ran.stdout.trimmingCharacters(in: .newlines)
    }

    func prepare() async throws {
        let files = FileManager.default
        try files.createDirectory(atPath: macFolder, withIntermediateDirectories: true)
        _ = try await macGit("init", "-q", "-b", Self.branch)
        try await identify { try await macGit("config", $0, $1) }
        let lines = (1...20_000).map { "linha \($0) da prova da Bridge\n" }.joined()
        for round in 1...2 {
            for side in [Side.windows, .mac] {
                try Data("\(round) no \(side.rawValue)\n\(lines)".utf8).write(to: URL(filePath: "\(macFolder)/\(Self.bigFile(round, side))"))
            }
        }
        try Data("zero\n".utf8).write(to: URL(filePath: "\(macFolder)/a.txt"))
        _ = try await macGit("add", "-A")
        _ = try await macGit("commit", "-q", "-m", "base")
        let bundle = world.data.appending(path: "\(name).bundle").path
        _ = try await macGit("bundle", "create", "-q", bundle, "HEAD", Self.branch)
        if let problem = await world.windows.upload(bundle, to: "\(windowsRelative).bundle", replace: true) { throw problem }
        _ = try await windowsGit("clone", "-q", "\(name).bundle", name, in: world.windowsFolder)
        try await identify { try await windowsGit("config", $0, $1) }
    }

    private func identify(_ set: (String, String) async throws -> String) async throws {
        for (key, value) in [("user.name", "kb-prova"), ("user.email", "kb-prova@example.invalid"), ("core.autocrlf", "false")] {
            _ = try await set(key, value)
        }
    }

    func writeOnWindows(_ file: String, _ text: String) async throws {
        let local = world.data.appending(path: "a-enviar.txt")
        try Data(text.utf8).write(to: local)
        if let problem = await world.windows.upload(local.path, to: "\(windowsRelative)/\(file)", replace: true) { throw problem }
    }

    func conversation(_ sessionID: String, on side: Side) async throws -> Data {
        switch side {
        case .mac:
            let path = "\(world.macHome)/.claude/projects/\(MacCrossingSide.claudeProjectFolder(macFolder))/\(sessionID).jsonl"
            return FileManager.default.contents(atPath: path) ?? Data()
        case .windows:
            let copy = world.data.appending(path: "conversa.jsonl")
            let path = ".claude/projects/\(MacCrossingSide.claudeProjectFolder(windowsFolder))/\(sessionID).jsonl"
            guard try await world.windows.download(path, to: copy.path, replace: true).get() != nil else { return Data() }
            return try Data(contentsOf: copy)
        }
    }

    func saved(_ sessionID: String, on side: Side) async throws -> [String: String] {
        let folder = side == .mac ? macFolder : windowsFolder
        let relative = ".claude/projects/\(MacCrossingSide.claudeProjectFolder(folder))/\(sessionID)"
        let tree = side == .mac ? try SideFolder.tree("\(world.macHome)/\(relative)") : try await world.windows.sideTree(relative).get()
        return Dictionary(tree.files.map { ($0.path, $0.sha) }) { $1 }
    }

    private struct Line: Decodable {
        struct Message: Decodable { let model: String? }
        let type: String?
        let message: Message?
    }

    static func answered(_ conversation: Data, _ word: String, after text: String? = nil) -> Bool {
        var hasAsked = text == nil
        var hasAnswered = false
        for bytes in conversation.split(separator: UInt8(ascii: "\n")) {
            guard let line = try? JSONDecoder().decode(Line.self, from: bytes) else { continue }
            if line.type == "user", let text, bytes.firstRange(of: Data(text.utf8)) != nil { (hasAsked, hasAnswered) = (true, false) }
            guard hasAsked, line.type == "assistant", line.message?.model != "<synthetic>" else { continue }
            if word.isEmpty || bytes.firstRange(of: Data(word.utf8)) != nil { hasAnswered = true }
        }
        return hasAnswered
    }

    struct Kept: Equatable {
        var conversation: Data
        var saved: [String: String]
    }

    struct Misses {
        var count = 0
        var last: WindowsFiles.Problem?
        var said: String { last.map { "; li \(count) vezes sem conseguir: \($0)" } ?? "" }
    }

    private func unlessWriting<T>(_ misses: inout Misses, _ read: () async throws -> T) async throws -> T? {
        do { return try await read() } catch let problem as WindowsFiles.Problem {
            guard case .changed = problem else { throw problem }
            misses.count += 1
            misses.last = problem
            return nil
        }
    }

    func quiet(_ sessionID: String, on side: Side) async throws -> Kept {
        var before: Kept?
        var calm: Duration = .zero
        var waited: Duration = .zero
        var misses = Misses()
        while true {
            let (now, took) = try await WallClock.time { () async throws -> Kept? in
                try await Task.sleep(for: .milliseconds(500))
                guard try await isIdle(sessionID, on: side) else { return nil }
                return try await unlessWriting(&misses) {
                    Kept(conversation: try await conversation(sessionID, on: side), saved: try await saved(sessionID, on: side))
                }
            }
            waited += took
            calm = now != nil && now == before ? calm + took : .zero
            before = now
            if let now, calm >= world.calm { return now }
            try check(
                waited < world.patience,
                "esperei \(Lines.seconds(world.patience)) e a conversa não ficou quieta no \(side.rawValue)\(misses.said)")
        }
    }

    private func isIdle(_ sessionID: String, on side: Side) async throws -> Bool {
        guard let session = try await world.ours.look(sessionID, on: side) else { return false }
        if let what = session.waitingFor { throw ProofFailure("o agente ficou à espera de alguém no \(side.rawValue): \(what)") }
        return session.isAlive && session.status == .idle
    }

    func answers(_ word: String, _ sessionID: String, on side: Side) async throws {
        var misses = Misses()
        try await wait(world.patience, for: "responder \(word) no \(side.rawValue)", or: { misses.said }) {
            guard let now = try await unlessWriting(&misses, { try await conversation(sessionID, on: side) }) else { return false }
            return Self.answered(now, word)
        }
    }

    func rests(_ sessionID: String, on side: Side) async throws {
        try await wait(world.patience, for: "acabar o que fazia no \(side.rawValue)") {
            try await isIdle(sessionID, on: side)
        }
    }

    func work(_ round: Int, _ sessionID: String, on side: Side) async throws {
        let word = Self.word(round, side)
        let file = Self.bigFile(round, side)
        let text = """
            Faça três coisas, por esta ordem: 1) peça a um subagente que responda só "pronto"; 2) mostre o arquivo \(file) inteiro \
            com um único comando `cat \(file)` no terminal; 3) responda só com esta palavra: \(word) \
            [kb:subagente \(word)][kb:guarda \(word).txt 3145745][kb:diz \(word)]
            """
        let before = try await quiet(sessionID, on: side).saved
        let outcome = try await world.ours.say(text, to: sessionID, on: side)
        try check(outcome == .delivered || outcome == .queued, "a mensagem não entrou no \(side.rawValue): \(outcome)")
        try await answers(word, sessionID, on: side)
        let new = Set(try await quiet(sessionID, on: side).saved.keys).subtracting(before.keys)
        try check(new.contains { $0.hasPrefix("subagents/") }, "o subagente não ficou guardado no \(side.rawValue)")
        try check(new.contains { $0.hasPrefix("tool-results/") }, "o resultado grande não ficou guardado no \(side.rawValue)")
    }

    func remembers(_ round: Int, _ sessionID: String, cameFrom: Side, on side: Side) async throws {
        let before = try await quiet(sessionID, on: side).conversation
        let text = """
            Sem abrir nenhum arquivo nem usar o terminal: qual foi a primeira palavra KB- que eu pedi nesta conversa, e com que palavra \
            KB- eu pedi pra acabar a última tarefa de três coisas? Responda só com as duas palavras. [kb:lembra]
            """
        let outcome = try await world.ours.say(text, to: sessionID, on: side)
        try check(outcome == .delivered || outcome == .queued, "a primeira mensagem não entrou no \(side.rawValue): \(outcome)")
        let said = Data(try await quiet(sessionID, on: side).conversation.dropFirst(before.count))
        for what in [Self.first, Self.word(round, cameFrom)] {
            try check(Self.answered(said, what), "a primeira resposta no \(side.rawValue) não citou \(what), de quando estava no \(cameFrom.rawValue)")
        }
    }

    func agent(_ sessionID: String) async throws -> CrossingAgent {
        guard let there = try await world.ours.look(sessionID, on: .windows), let pid = there.pid else {
            throw ProofFailure("o agente não está de pé no Windows")
        }
        return CrossingAgent(
            handle: name, sessionID: sessionID, pid: pid, project: name, macFolder: macFolder, tab: name, preset: World.preset(),
            windowsFolder: windowsFolder)
    }

    struct Before {
        var conversation: Data
        var saved: [String: String]
        var status: String
        var head: String
    }

    func photo(_ sessionID: String, on side: Side) async throws -> Before {
        func git(_ words: String...) async throws -> String {
            words.count == 2 ? (side == .mac ? try await macGit(words[0], words[1]) : try await windowsGit(words[0], words[1])) : ""
        }
        let kept = try await quiet(sessionID, on: side)
        return Before(
            conversation: kept.conversation, saved: kept.saved, status: try await git("status", "--porcelain"), head: try await git("rev-parse", "HEAD"))
    }

    func same(_ before: Before, _ sessionID: String, on side: Side) async throws {
        let other: Side = side == .mac ? .windows : .mac
        let now = try await photo(sessionID, on: side)
        try check(!before.status.isEmpty, "não havia nada por enviar no git, então isto não prova nada")
        try check(now.status == before.status, "o git status mudou: \(before.status) virou \(now.status)")
        try check(now.head == before.head, "o último commit mudou: a travessia deixou o dela no histórico")
        try check(now.conversation.starts(with: before.conversation), "a conversa que chegou ao \(side.rawValue) não é a que saiu")
        for (path, sha) in before.saved { try check(now.saved[path] == sha, "\(path) não chegou igual ao \(side.rawValue)") }
        try check(try await conversation(sessionID, on: other).isEmpty, "ficou uma cópia da conversa no \(other.rawValue)")
        try check(try await saved(sessionID, on: other).isEmpty, "ficaram resultados guardados no \(other.rawValue)")
        try check(try await world.ours.look(sessionID, on: other)?.isAlive != true, "há dois agentes vivos com a mesma conversa")
    }

    func opensThere(_ word: String) async throws -> String {
        let request = SessionStart(
            name: name, folder: windowsFolder, prompt: "Responda só com esta palavra: \(word) [kb:diz \(word)]",
            options: SessionLaunch.options(for: World.preset(), mcpConfig: nil, models: ClaudeModels.shared.list, on: .windows))
        guard let id = try await world.ours.open(request, on: .windows).sessionID else { throw ProofFailure("o agente abriu sem id") }
        try await answers(word, id, on: .windows)
        try await rests(id, on: .windows)
        return id
    }

    func leavesWork(_ sessionID: String, round: Int) async throws -> Before {
        try await writeOnWindows("a.txt", (0...round).map { "\($0) no Windows\n" }.joined())
        _ = try await windowsGit("commit", "-q", "-a", "-m", "por enviar \(round)")
        try await writeOnWindows("a.txt", (0...round).map { "\($0) no Windows, sem commit\n" }.joined())
        try await writeOnWindows("novo-\(round).txt", "novo \(round)\n")
        return try await photo(sessionID, on: .windows)
    }

    func toTheMac(_ sessionID: String, round: Int) async throws {
        let before = try await leavesWork(sessionID, round: round)
        let record = try await world.engine.cross(try await agent(sessionID)).get()
        try check(record.warnings.isEmpty, "atravessou com avisos: \(record.warnings.joined(separator: "; "))")
        try await rests(sessionID, on: .mac)
        try await same(before, sessionID, on: .mac)
    }

    static func bringsAll(_ travellers: [(proof: CrossingProof, id: String)]) async throws {
        var before: [Before] = []
        for one in travellers { before.append(try await one.proof.leavesWork(one.id, round: 1)) }
        for (place, one) in travellers.enumerated() {
            let record = try await one.proof.world.engine.cross(try await one.proof.agent(one.id)).get()
            try check(record.warnings.isEmpty, "o \(place + 1)º atravessou com avisos: \(record.warnings.joined(separator: "; "))")
            for next in travellers.dropFirst(place + 1) {
                try check(try await next.proof.world.ours.look(next.id, on: .windows)?.isAlive == true, "quem esperava a vez parou no Windows")
            }
        }
        for (one, was) in zip(travellers, before) {
            try await one.proof.rests(one.id, on: .mac)
            try await one.proof.same(was, one.id, on: .mac)
        }
    }

    func toWindows(_ sessionID: String, round: Int) async throws {
        try Data("mexido no Mac, volta \(round)\n".utf8).write(to: URL(filePath: "\(macFolder)/a.txt"))
        try Data("do Mac \(round)\n".utf8).write(to: URL(filePath: "\(macFolder)/do-mac-\(round).txt"))
        let before = try await photo(sessionID, on: .mac)
        let record = try await world.engine.sendBack(sessionID).get()
        try check(record.warnings.isEmpty, "voltou com avisos: \(record.warnings.joined(separator: "; "))")
        try await rests(sessionID, on: .windows)
        try await same(before, sessionID, on: .windows)
    }
}
