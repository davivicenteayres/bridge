import Foundation

@testable import BridgeCore

struct WorktreeProof {
    let world: World
    let folder: String

    init(_ world: World, name: String) {
        self.world = world
        folder = world.data.appending(path: "\(name)-arvore").path
    }

    private func git(_ arguments: String..., in place: String? = nil) async throws -> String {
        let ran = await ProcessRunner().run("/usr/bin/git", ["-C", place ?? folder] + arguments, timeout: .seconds(60))
        try check(ran.succeeded, "git \(arguments.first ?? ""): \(ran.stderr)")
        return ran.stdout.trimmingCharacters(in: .newlines)
    }

    func run() async throws -> [String] {
        try FileManager.default.createDirectory(atPath: folder, withIntermediateDirectories: true)
        _ = try await git("init", "-q", "-b", "prova")
        for (key, value) in [("user.name", "kb-prova"), ("user.email", "kb-prova@example.invalid")] { _ = try await git("config", key, value) }
        try Data(".env\n.claude/\n".utf8).write(to: URL(filePath: "\(folder)/.gitignore"))
        _ = try await git("add", "-A")
        _ = try await git("commit", "-q", "-m", "base")
        let options = SessionLaunch.options(for: World.preset(), mcpConfig: nil, models: ClaudeModels.shared.list, on: .mac)
        let opened = try await world.ours.open(
            SessionStart(
                name: "kb-prova-arvore", folder: folder, prompt: "Responda só com esta palavra: KB-ARVORE [kb:diz KB-ARVORE]",
                options: options + ["--worktree", "kb-prova"]), on: .mac)
        guard let id = opened.sessionID, let short = opened.shortID else { throw ProofFailure("o agente abriu sem id") }
        try await wait(world.patience, for: "acabar a primeira resposta") {
            guard let now = try await world.ours.look(id, on: .mac) else { return false }
            return now.isAlive && now.status == .idle && now.state == .done
        }
        let trees = try await git("worktree", "list", "--porcelain").split(separator: "\n").filter { $0.hasPrefix("worktree ") }.map { $0.dropFirst(9) }
        try check(trees.count == 2, "devia haver um worktree do Claude, e há \(trees.count - 1)")
        let tree = String(trees[1])
        try Data("SEGREDO=inventado\n".utf8).write(to: URL(filePath: "\(tree)/.env"))
        try Data("por enviar\n".utf8).write(to: URL(filePath: "\(tree)/novo.txt"))
        _ = try await git("add", "novo.txt", in: tree)
        _ = try await git("commit", "-q", "-m", "por enviar", in: tree)
        try Data("por guardar\n".utf8).write(to: URL(filePath: "\(tree)/solto.txt"))
        let head = try await git("rev-parse", "HEAD", in: tree)
        let job = world.mac.config.macJobs.appending(path: "\(short)/state.json")
        let state = try JSONDecoder().decode([String: JSONPiece].self, from: Data(contentsOf: job))
        let names = state.filter { $0.key.lowercased().contains("worktree") && $0.value != .null }.keys.sorted()

        guard let session = try await world.ours.look(id, on: .mac) else { throw ProofFailure("o agente saiu da lista antes de parar") }
        try await world.ours.mayStop(id)
        let ended = await world.mac.end(session)
        func stays(_ when: String) async throws {
            for file in [".env", "novo.txt", "solto.txt"] {
                try check(FileManager.default.fileExists(atPath: "\(tree)/\(file)"), "\(when) apagou \(file) do worktree")
            }
            try check(try await git("rev-parse", "HEAD", in: tree) == head, "\(when) perdeu o commit por enviar")
        }
        try await stays("Parar")
        guard case .stoppedButListed(let why) = ended.state, why.contains("worktree") else { throw ProofFailure("Parar não disse porque o deixou: \(ended)") }
        try await wait(world.patience, for: "parar") { try await world.ours.look(id, on: .mac)?.isAlive == false }
        guard let stopped = try await world.ours.look(id, on: .mac) else { throw ProofFailure("parou e saiu da lista") }
        try check(SessionEnd.action(for: stopped) == "Tirar da lista", "o agente parado não deixa tirar da lista")
        guard case .failed = await world.mac.end(stopped).state else { throw ProofFailure("Tirar da lista não recusou") }
        try await stays("Tirar da lista")

        await world.ours.mayBeGone(short)
        func remove() async -> CommandResult { await world.mac.claude(["rm", short], in: nil, timeout: .seconds(60)) }
        let refused = await !remove().succeeded
        if refused {
            try FileManager.default.removeItem(atPath: "\(tree)/solto.txt")
            _ = try await git("init", "-q", "--bare", "remoto.git")
            _ = try await git("remote", "add", "origin", "\(folder)/remoto.git")
            _ = try await git("push", "-q", "-u", "origin", "prova")
            _ = try await git("push", "-q", "-u", "origin", "HEAD", in: tree)
            let removed = await remove()
            try check(removed.succeeded, "não limpei o agente da prova: \(removed.stdout) \(removed.stderr)")
        }
        try await world.ours.forget(id)
        try FileManager.default.removeItem(atPath: folder)
        return [
            "o estado que o Claude guarda tem: \(names.isEmpty ? "nenhum campo de worktree" : names.joined(separator: ", "))",
            "com trabalho por guardar, o `claude rm` sozinho \(refused ? "recusou" : "apagou o worktree")",
        ]
    }
}
