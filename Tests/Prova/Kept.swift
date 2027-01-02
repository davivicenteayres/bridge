import Foundation
import TestSupport

@testable import BridgeCore

extension CrossingProof {
    private func gitHub(_ arguments: String...) async throws -> String {
        let ran = await ProcessRunner().run("/usr/bin/git", ["-C", github] + arguments, timeout: .seconds(60))
        try check(ran.succeeded, "git \(arguments.first ?? "") no GitHub da prova: \(ran.stderr)")
        return ran.stdout.trimmingCharacters(in: .newlines)
    }

    func makesGitHub() async throws {
        guard !world.isReal else { return }
        try FileManager.default.createDirectory(atPath: github, withIntermediateDirectories: true)
        _ = try await gitHub("init", "-q", "--bare", "-b", Self.branch)
        _ = try await macGit("remote", "add", "origin", github)
        _ = try await windowsGit("remote", "set-url", "origin", github)
        _ = try await macGit("push", "-q", "origin", Self.branch)
    }

    func onGitHub() async throws -> [String] {
        guard !world.isReal else { return [] }
        return [try await gitHub("for-each-ref"), try await gitHub("cat-file", "--batch-all-objects", "--batch-check")]
    }

    func sendsOnlyTheirs(from side: Side) async throws {
        guard !world.isReal else { return }
        let sent = ["push", "-q", "origin", Self.branch]
        _ = side == .mac ? try await macGit(sent[0], sent[1], sent[2], sent[3]) : try await windowsGit(sent[0], sent[1], sent[2], sent[3])
        let said = try await gitHub("log", "--all", "--format=%ae %s").split(separator: "\n")
        try check(said.count > 1, "a pessoa enviou o trabalho dela e ele não chegou ao GitHub, então isto não prova nada")
        for line in said { try check(line.hasPrefix("kb-prova@example.invalid "), "foi para o GitHub um commit que não é da pessoa: \(line)") }
    }

    func staysWhenMarked(_ sessionID: String, on side: Side) async throws {
        var marked = StayHereList()
        marked.add(macFolder)
        let list = marked
        let before = try await photo(sessionID, on: side)
        let known = try await onGitHub()
        let pid = try await world.ours.look(sessionID, on: side)?.pid

        switch side {
        case .windows:
            let folders = ProjectFoldersStore(url: world.data.appending(path: "pastas-de-projeto.json"))
            try JSONEncoder().encode([name: macFolder]).write(to: folders.url, options: .atomic)
            guard let there = try await world.ours.look(sessionID, on: .windows), let short = there.shortID else {
                throw ProofFailure("o agente não está de pé no Windows")
            }
            let opened = OpenedPresets(url: world.data.appending(path: "presets-do-marcado.json"))
            opened.remember(short, preset: World.presetID)
            let builder = CrossingAgentBuilder(windows: WindowsBridge(), folders: folders, opened: opened, standard: world.ops.standard)
            let shown = Agent(
                pid: there.pid ?? 0, block: sessionID, claudeSessionID: sessionID, cwd: windowsFolder, args: "", source: "windows",
                runningSeconds: 0, sessionName: there.name)
            func resolve(_ list: StayHereList) async -> Result<CrossingAgent, CrossingRefusal> {
                await LiveCrossingResolver(builder: builder, presets: { [World.preset()] }, stayHere: { () throws(StayHereStore.LoadError) in list }).resolve(
                    shown)
            }
            let free = try await resolve(StayHereList()).get()
            try check(free.macFolder == macFolder && !free.neverLeaves, "sem a marca, este agente devia poder ir para \(macFolder)")
            guard case .failure(let refusal) = await resolve(list) else { throw ProofFailure("a Bridge aceitou trazer um agente de um projeto marcado") }
            try check(refusal.reason == Words.Crossing.markedFolder(folder: StayHereList.displayPath(macFolder)), "recusou por outro motivo: \(refusal.reason)")
            var insisted = free
            insisted.neverLeaves = true
            guard case .failure(.refused) = await world.engine.cross(insisted) else { throw ProofFailure("o motor da travessia não recusou o projeto marcado") }
        case .mac:
            let engine = CrossingEngine(
                ops: world.ops, store: world.crossings, stayHere: { list }, leftovers: world.data.appending(path: "sobras"))
            guard case .failure(.refused(let why, _)) = await engine.sendBack(sessionID) else {
                throw ProofFailure("a Bridge aceitou mandar um agente de um projeto marcado")
            }
            try check(why == list.refusal(handle: name, macFolder: macFolder), "recusou por outro motivo: \(why)")
        }

        let now = try await photo(sessionID, on: side)
        try check(
            now.conversation == before.conversation && now.saved == before.saved && now.status == before.status && now.head == before.head,
            "a recusa mexeu na conversa ou no código")
        try check(try await world.ours.look(sessionID, on: side)?.pid == pid, "a recusa parou o agente")
        let other: Side = side == .mac ? .windows : .mac
        try check(try await conversation(sessionID, on: other).isEmpty, "foi uma cópia da conversa para o \(other.rawValue)")
        try check(try await saved(sessionID, on: other).isEmpty, "foram resultados guardados para o \(other.rawValue)")
        try check(try await onGitHub() == known, "a recusa mandou alguma coisa para o GitHub")
    }

    func comesBackWhenTheMacFails(_ sessionID: String) async throws {
        let before = try await leavesWork(sessionID, round: 0)
        let known = try await onGitHub()
        let broken = world.data.appending(path: "bin/claude-que-nao-retoma")
        let real = world.mac.config.macClaudePath.replacing("'", with: "'\\''")
        try Data("#!/bin/sh\n[ \"$1\" != --resume ] || exit 1\nexec '\(real)' \"$@\"\n".utf8).write(to: broken)
        try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: broken.path)
        var sessions = world.mac.config
        sessions.macClaudePath = broken.path
        let ops = World.ops(world.windows, macHome: world.macHome, sessions: sessions, data: world.data)
        let engine = CrossingEngine(
            ops: ops, store: world.crossings, stayHere: { StayHereList() }, leftovers: world.data.appending(path: "sobras"))
        guard case .failure(.failed(.startOnMac, _)) = await engine.cross(try await agent(sessionID)) else {
            throw ProofFailure("a travessia devia ter falhado ao abrir no Mac")
        }
        try await rests(sessionID, on: .windows)
        try await same(before, sessionID, on: .windows)
        try check(try await onGitHub() == known, "a travessia que falhou mandou alguma coisa para o GitHub")
        try await sendsOnlyTheirs(from: .windows)
    }
}

func changesDefaultFolder(_ world: World) async throws {
    let store = DefaultFolderStore(url: world.data.appending(path: "pasta-padrao.json"), home: world.data)
    let factory = try store.ready()
    let chosen = world.data.appending(path: "outra-pasta").path
    try FileManager.default.createDirectory(atPath: chosen, withIntermediateDirectories: true)
    func opensIn(_ folder: String) async throws {
        let new = NewSession(device: .mac, preset: World.preset(), folder: try store.ready(), name: "kb-prova-pasta", message: "")
        let listed = BackgroundSessionList(device: .mac, sessions: try await world.ours.list(.mac))
        let opened = try await world.ours.open(
            try SessionLaunch.request(new, among: listed, mcpConfig: nil, models: ClaudeModels.shared.list).get(), on: .mac)
        try check(opened.cwd == folder, "abriu em \(opened.cwd), e a pasta padrão é \(folder)")
        if let id = opened.sessionID { try await world.ours.close(id) }
    }
    try check(store.refusal(world.data.path) == DefaultFolderStore.wholeHome, "aceitou a pasta pessoal inteira")
    try check(store.refusal(chosen) == nil, "recusou uma pasta que serve")
    try store.choose(chosen)
    try await opensIn(chosen)
    try FileManager.default.removeItem(atPath: chosen)
    let without = Result { () throws(DefaultFolderProblem) in try store.ready() }
    try check(without == .failure(.gone(chosen, .mac)), "a pasta escolhida sumiu, e a Bridge disse outra coisa: \(without)")
    try store.choose(nil)
    try await opensIn(factory)
}

struct DiskRunner: CommandRunner {
    struct Job: Decodable {
        var exe: String
        var cmdline: String
        var dir: String?
    }

    let disk: DiskWindows

    func run(
        _ executable: String, _ arguments: [String], stdin: Data?, timeout: Duration, onLine: (@Sendable (String) -> Void)?
    ) async -> CommandResult {
        let command = arguments.last ?? ""
        if command == "exit" { return CommandResult(exitCode: 0) }
        let asked = stdin.flatMap { Data(base64Encoded: String(decoding: $0, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines)) } ?? Data()
        if command == KeptOptions.windowsCommand {
            let lines = String(decoding: asked, as: UTF8.self).split(separator: ",").compactMap { id in
                FileManager.default.contents(atPath: disk.path(".claude/jobs/\(id)/state.json")).map {
                    "\(KeptOptions.prefix)\(id) \($0.base64EncodedString())\n"
                }
            }
            return CommandResult(exitCode: 0, stdout: lines.joined())
        }
        guard command == BackgroundSessions.windowsCommand, let job = try? JSONDecoder().decode(Job.self, from: asked), job.exe == "claude" else {
            return CommandResult(exitCode: 1, stderr: "o Windows da prova não conhece esse comando")
        }
        let words = windowsArgv(job.cmdline)
        if words.first == "daemon" { return CommandResult(exitCode: 0) }
        var ran = await disk.claude.claude(words, in: job.dir.map(disk.real) ?? disk.home, timeout: timeout)
        if words.first == "agents" { ran.stdout = ran.stdout.replacing(disk.home, with: DiskWindows.user.replacing("\\", with: "\\\\")) }
        return ran
    }
}

func freesAndReturns(_ main: World, name: String) async throws {
    let world = try main.another("liberar")
    guard let disk = world.windows as? DiskWindows else { throw ProofFailure("só com o Windows simulado") }
    try await world.ours.closeAll()
    let came = CrossingProof(world, name: "\(name)-veio"), stays = CrossingProof(world, name: "\(name)-fica")
    for proof in [came, stays] { try await proof.prepare() }
    let cameID = try await came.opensThere("KB-VEIO"), staysID = try await stays.opensThere("KB-FICA")

    var config = BridgeConfig()
    config.historyStore = nil
    let journal = ParkedSessionsStore(url: world.data.appending(path: "parados-no-windows.json"))
    config.parkedStore = journal
    let bridge = WindowsBridge(config: config, runner: DiskRunner(disk: disk))
    func turns(_ target: ModeTarget) async throws {
        var problems: [String] = []
        for await event in bridge.switchMode(to: target) {
            switch event {
            case .step(let step, .warning(let why)), .step(let step, .failed(let why)): problems.append("\(step.rawValue): \(why)")
            case .finished(false, let why): problems.append(why)
            default: break
            }
        }
        try check(problems.isEmpty, "\(target): \(problems.joined(separator: "; "))")
    }
    func isAlive(_ id: String, _ side: Side) async throws -> Bool { try await world.ours.look(id, on: side)?.isAlive == true }
    func parked() throws -> Set<String> { Set((try journal.load()?.sessions ?? []).map(\.sessionID)) }

    let record = try await world.engine.cross(try await came.agent(cameID)).get()
    try check(record.warnings.isEmpty, "atravessou com avisos: \(record.warnings.joined(separator: "; "))")
    try await came.rests(cameID, on: .mac)

    try await turns(.game(now: true))
    try check(try await !isAlive(staysID, .windows), "liberou o Windows, e o agente de lá continua ligado")
    let held = try parked()
    try check(held == [staysID], "a Bridge guardou para religar quem não devia: \(held)")
    try check(try await isAlive(cameID, .mac), "liberar o Windows parou o agente que já estava no Mac")
    try await turns(.code)
    try await stays.rests(staysID, on: .windows)
    try check(try await !isAlive(cameID, .windows), "religar o Windows reabriu lá o agente que veio para o Mac")
    try check(try await came.conversation(cameID, on: .windows).isEmpty, "apareceu no Windows uma cópia da conversa que veio para o Mac")
    try check(try await isAlive(cameID, .mac), "religar o Windows parou o agente que estava no Mac")
    try check(try parked().isEmpty, "voltaram todos, e o registro de quem parou ficou")

    try await came.rests(cameID, on: .mac)
    _ = try await world.engine.sendBack(cameID).get()
    try await came.rests(cameID, on: .windows)
    try await turns(.game(now: true))
    let both = try parked()
    try check(both == [cameID, staysID], "a Bridge não guardou os dois: \(both)")
    try await turns(.code)
    for (proof, id) in [(came, cameID), (stays, staysID)] { try await proof.rests(id, on: .windows) }

    try await world.ours.closeAll()
    try logIsClean(world)
    for proof in [came, stays] { try await world.clean(proof) }
}
