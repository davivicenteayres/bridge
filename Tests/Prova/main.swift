import Foundation

@testable import BridgeCore

func ready(_ world: World, _ lines: Lines) async throws -> [Others] {
    if world.isReal { try await readyForReal(world, lines) }
    let version = await world.mac.claude(["--version"], in: nil, timeout: .seconds(20))
    try check(version.succeeded, "o Claude Code do Mac não disse a versão")
    lines.note("Claude Code do Mac: \(version.stdout.trimmingCharacters(in: .whitespacesAndNewlines))")
    if await !world.ours.agents.isEmpty {
        lines.note("a prova anterior deixou agentes abertos: fecho-os")
        try await world.ours.closeAll()
    }
    try readsNothingOutside()
    var before: [Others] = []
    for (side, folder) in [(Side.mac, world.testFolder), (.windows, world.windowsFolder)] {
        before.append(try Others(side, try await world.ours.list(side), testFolder: folder))
    }
    lines.note("agentes alheios, que ficam como estão: \(before.map { "\($0.before.count) no \($0.side.rawValue)" }.joined(separator: ", "))")
    return before
}

func readsNothingOutside() throws {
    for device in [SessionDevice.mac, .windows] {
        let options = SessionLaunch.options(for: World.preset(), mcpConfig: nil, models: ClaudeModels.shared.list, on: device)
        try check(!options.contains { $0.contains("Read(") }, "o agente de teste ia abrir com permissão pra ler fora da pasta")
    }
}

func readyForReal(_ world: World, _ lines: Lines) async throws {
    try check(world.data.path.hasPrefix(world.macHome + "/"), "com --real, --data tem de ser uma pasta de dentro da pessoal")
    let folder = CrossingStore.defaultFolder.path
    let open = ((try? FileManager.default.contentsOfDirectory(atPath: folder)) ?? []).filter { $0.hasSuffix(".json") }
    try check(open.isEmpty, "há \(open.count) agente(s) que a Bridge atravessou e ainda não voltaram: espere, ou mande-os de volta")
    let windows = BackgroundSessions(device: .windows)
    let version = await windows.claude(["--version"], in: nil, timeout: .seconds(20))
    try check(version.exitCode != WindowsBridge.sshConnectionFailed && !version.timedOut, "não alcancei o Windows: está ligado, e na mesma rede?")
    try check(version.succeeded, "o Claude Code do Windows não disse a versão")
    lines.note("Claude Code do Windows: \(version.stdout.trimmingCharacters(in: .whitespacesAndNewlines))")
    let kiwi = try await world.ops.kiwiVersions()
    lines.note("kiwi: \(kiwi.windows) no Windows, \(kiwi.mac) no Mac")
    if let why = CrossingEngine.versionProblem(windows: kiwi.windows, mac: kiwi.mac) { throw ProofFailure(why) }
    let tool = await world.publicKey()
    try check(tool.succeeded, "não achei o kb-prova.exe em \(world.windowsFolder)")
}

func refusesOthers(_ world: World) async throws {
    for side in [Side.mac, .windows] {
        let alive = world.isReal ? [] : try await world.ours.list(side)
        let other = alive.lazy.compactMap(\.sessionID).first ?? "0a0a0a0a-0000-4000-8000-000000000000"
        let tries: [() async throws -> Void] = [
            { try await world.ours.stop(other, on: side) },
            { _ = try await world.ours.say("oi", to: other, on: side) },
            { try await world.ours.close(other) },
        ]
        for attempt in tries {
            do { try await attempt() } catch let refusal as ProofFailure where refusal.description == Ours.notOurs { continue }
            throw ProofFailure("não recusou um agente alheio no \(side.rawValue)")
        }
    }
}

func opensOnMac(_ world: World) async throws {
    let folder = try DefaultFolderStore(url: world.data.appending(path: "pasta-padrao.json"), home: world.data).ready()
    try await opens(world, in: folder, on: .mac)
}

func opens(_ world: World, in folder: String, on side: Side) async throws {
    let device: SessionDevice = side == .mac ? .mac : .windows
    let new = NewSession(device: device, preset: World.preset(), folder: folder, name: "kb-prova-\(side.rawValue.lowercased())", message: "")
    let listed = BackgroundSessionList(device: device, sessions: try await world.ours.list(side))
    let request = try SessionLaunch.request(new, among: listed, mcpConfig: nil, models: ClaudeModels.shared.list).get()
    guard let id = try await world.ours.open(request, on: side).sessionID else { return }
    try await wait(world.patience, for: "ficar à espera da primeira mensagem") { try await world.ours.look(id, on: side)?.state == .fresh }
    func say(_ text: String) async throws -> MessageOutcome { try await world.ours.say(text, to: id, on: side) }
    func answers(_ word: String, waitingInLine: Bool = false) async throws {
        let outcome = try await say("Responda só com esta palavra: \(word) [kb:diz \(word)]")
        try check(waitingInLine ? outcome == .queued : outcome == .delivered || outcome == .queued, "\(word): a mensagem não entrou como devia: \(outcome)")
        try await wait(world.patience, for: "acabar de responder \(word)") {
            guard let session = try await world.ours.look(id, on: side) else { return false }
            guard session.isAlive, session.status == .idle, session.state == .done else { return false }
            if session.listWasStuck { print("       a lista do Claude ficou presa em \"working\" no \(side.rawValue); a Bridge viu que ele acabou") }
            return true
        }
    }
    func stops() async throws {
        try await world.ours.stop(id, on: side)
        try await wait(world.patience, for: "parar") { try await world.ours.look(id, on: side)?.isAlive == false }
    }
    try await answers("KB-ACORDADO")
    let long = try await say("Conte de 1 a 1000, um número por linha. [kb:ocupado]")
    try check(long == .delivered || long == .queued, "o trabalho não entrou: \(long)")
    try await wait(world.patience, for: "começar a trabalhar") { try await world.ours.look(id, on: side)?.status == .busy }
    try await answers("KB-FILA", waitingInLine: true)
    try await stops()
    try await answers("KB-DORMIA")
    try await stops()
    try await world.ours.close(id)
}

func logIsClean(_ world: World) throws {
    let folder = world.data.appending(path: "log")
    let files = try FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil)
    var bytes = 0
    for file in files {
        let said = try Data(contentsOf: file)
        bytes += said.count
        try check(said.firstRange(of: Data("KB-".utf8)) == nil, "achei uma mensagem em \(file.lastPathComponent)")
    }
    try check(bytes > 0, "o log está vazio, então isto não prova nada")
}

func walk(_ world: World, _ crossing: CrossingProof, _ lines: Lines) async {
    func step(_ what: String, when ready: Bool = true, _ work: () async throws -> Void) async -> Bool {
        let passed = await lines.step(what, when: ready, work)
        if !passed, ready { await lines.step("fechar o agente do passo que falhou") { try await world.ours.closeAll() } }
        return passed
    }
    _ = await step("abrir vazio no Mac, na pasta padrão e sem Channels; mensagem acordado, a trabalhar e a dormir; parar") {
        try await opensOnMac(world)
    }
    let prepared = await step("preparar o mesmo repositório nos dois") { try await crossing.prepare() }
    _ = await step("abrir vazio no Windows, a partir do Mac; mensagem acordado, a trabalhar e a dormir; parar", when: prepared) {
        try await opens(world, in: crossing.windowsFolder, on: .windows)
    }
    _ = await step("o Windows abre, manda mensagem e para no Mac, com uma chave de teste") {
        let said = try await LinkProof(world: world).run()
        for line in said { lines.note(line) }
        try check(said.filter { $0.hasPrefix("ok ") }.count == 4 && !said.contains { $0.hasPrefix("FALHOU") }, "nem tudo passou no lado do Windows")
    }
    var id = ""
    var going = await step("abrir no Windows o agente que vai atravessar", when: prepared) {
        let request = SessionStart(
            name: crossing.name, folder: crossing.windowsFolder, prompt: "Responda só com esta palavra: KB-INICIO [kb:diz KB-INICIO]",
            options: SessionLaunch.options(for: World.preset(), mcpConfig: nil, models: ClaudeModels.shared.list, on: .windows))
        id = try await world.ours.open(request, on: .windows).sessionID ?? ""
        try await crossing.answers("KB-INICIO", id, on: .windows)
        try await crossing.rests(id, on: .windows)
    }
    for round in 1...2 {
        going = await step("volta \(round): trabalhar no Windows, com subagente e resultado grande", when: going) {
            try await crossing.work(round, id, on: .windows)
        }
        going = await step("volta \(round): vir pro Mac com git por enviar", when: going) { try await crossing.toTheMac(id, round: round) }
        going = await step("volta \(round): a primeira resposta no Mac cita a tarefa e o último passo", when: going) {
            try await crossing.remembers(round, id, cameFrom: .windows, on: .mac)
        }
        going = await step("volta \(round): trabalhar no Mac, com subagente e resultado grande", when: going) {
            try await crossing.work(round, id, on: .mac)
        }
        going = await step("volta \(round): voltar pro Windows com git por enviar", when: going) { try await crossing.toWindows(id, round: round) }
        going = await step("volta \(round): a primeira resposta no Windows cita a tarefa e o último passo", when: going) {
            try await crossing.remembers(round, id, cameFrom: .mac, on: .windows)
        }
    }
    await lines.step("as mensagens não estão no log") { try logIsClean(world) }
}

func prove(_ world: World) async -> Bool {
    let lines = Lines()
    print(world.isReal ? "kb-prova: este Mac e o Windows, com o Claude Code de verdade" : "kb-prova: Windows simulado neste Mac, com o claude de mentira")
    var before: [Others] = []
    var only: OnlyOne?
    defer { only?.release() }
    let started = await lines.step("conferir antes de começar") {
        only = try OnlyOne(world.lock)
        before = try await ready(world, lines)
    }
    guard started else {
        print("nada foi aberto")
        return false
    }
    let crossing = CrossingProof(world, name: "kb-prova-\(UUID().uuidString.prefix(6).lowercased())")
    if await lines.step("recusar um agente que não é da prova", { try await refusesOthers(world) }) { await walk(world, crossing, lines) }
    await lines.step("fechar só o que a prova abriu") {
        try await world.ours.closeAll()
    }
    for (others, folder) in zip(before, [world.testFolder, world.windowsFolder]) {
        let side = others.side
        await lines.step("nenhum agente da prova ficou por fechar no \(side.rawValue)") {
            try Others.nothingLoose(try await world.ours.list(side), ours: await world.ours.agents, testFolder: folder, on: side)
        }
        await lines.step("a prova não mexeu em nenhum agente alheio no \(side.rawValue)") {
            for warning in try others.compare(try await world.ours.list(side), sent: await world.ours.sent) { print(warning) }
        }
    }
    await lines.step("apagar as pastas e as conversas da prova", when: !lines.failed) { try await world.clean(crossing) }
    if lines.failed { lines.note("ficaram, pra se ver o que falhou: \(world.data.path) e \(world.windowsFolder)") }
    return lines.end()
}

setvbuf(stdout, nil, _IOLBF, 0)
do {
    let world = try World(try Asked(Array(CommandLine.arguments.dropFirst())))
    exit(await prove(world) ? 0 : 1)
} catch {
    FileHandle.standardError.write(Data("kb-prova: \(error)\n".utf8))
    exit(2)
}
