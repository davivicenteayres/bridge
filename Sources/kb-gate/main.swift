// kb-gate: o porteiro dos pedidos de build, sem tela (o app usa as mesmas peças).
//
//   kb-gate check   confere a lista de comandos (dono root) e a configuração dos canais
//   kb-gate run     fica ouvindo os canais e atende os pedidos, com Touch ID
//
// Canais em ~/Library/Application Support/KiwiBridge/gate.json:
//   {"channels": [{"alias": "kiwinotes", "handle": "gate", "folder": "/Users/…/KiwiBridge/gate/kiwinotes"}]}
import BuildGate
import BuildGateCore
import Foundation

func say(_ text: String) { FileHandle.standardOutput.write(Data((text + "\n").utf8)) }
func fail(_ text: String) -> Never {
    FileHandle.standardError.write(Data(("kb-gate: " + text + "\n").utf8))
    exit(1)
}

let command = CommandLine.arguments.dropFirst().first ?? "check"

let config: GateConfig
do { config = try GateConfig.load() } catch { fail("não consegui ler \(GateConfig.url.path): \(error)") }

switch command {
case "check":
    var ok = true
    do {
        let catalog = try CommandCatalog.load()
        say("lista de comandos: ok (\(CommandCatalog.defaultPath))")
        for (name, repo) in catalog.repos.sorted(by: { $0.key < $1.key }) {
            let commands = repo.commands.sorted { $0.key < $1.key }.map { "\($0.key) = \($0.value.joined(separator: " "))" }
            say("  \(name) · canal \(repo.channel) · win:\(repo.source) · \(commands.joined(separator: " · "))")
            if !config.channels.contains(where: { $0.alias == repo.channel }) {
                say("    aviso: o gate não está no canal \(repo.channel)")
            }
        }
    } catch {
        ok = false
        say("lista de comandos: \(error)")
    }
    for channel in config.channels {
        let exists = FileManager.default.fileExists(atPath: channel.folder)
        say("canal \(channel.alias) como @\(channel.handle) · pasta \(exists ? "ok" : "NÃO EXISTE"): \(channel.folder)")
        ok = ok && exists
    }
    exit(ok ? 0 : 1)

case "run":
    // The app may be answering already; two gates would build every request twice.
    let lock: GateLock
    switch GateLock.acquire(owner: "kb-gate") {
    case .success(let l): lock = l
    case .failure(let failure): fail("\(failure). Feche o outro (ou desligue \"Atender pedidos\" no app) e tente de novo.")
    }
    let transport = KiwiCLI(kiwiPath: config.kiwiPath ?? KiwiCLI.defaultPath)
    let service = BuildGateService(
        transport: transport,
        onEvent: { event in
            switch event {
            case .received(let channel, let seq, let from, let request):
                say("[\(channel) #\(seq)] pedido de @\(from): \(request.repo) \(request.command) @ \(request.commit.prefix(10))")
            case .checked(let channel, let seq, let commit, let argv):
                say("[\(channel) #\(seq)] commit \(commit.sha.prefix(10)) \(commit.subject.prefix(60)) · roda: \(argv.joined(separator: " "))")
            case .waitingForFinger(let channel, let seq, _):
                say("[\(channel) #\(seq)] esperando a digital…")
            case .started(let channel, let seq):
                say("[\(channel) #\(seq)] aprovado, rodando…")
            case .building(_, _, let line):
                say("  │ \(line)")
            case .finished(let channel, let seq, let outcome):
                say("[\(channel) #\(seq)] \(outcome.passed ? "passou" : "falhou (saída \(outcome.exitCode))")")
            case .refused(let channel, let seq, let why):
                say("[\(channel) #\(seq)] recusado: \(why)")
            }
        })
    let watcher = GateWatcher(service: service, transport: transport, channels: config.channels) { problem in
        say("problema: \(problem)")
    }
    say("ouvindo \(config.channels.map(\.alias).joined(separator: ", "))… (Ctrl-C para parar)")
    await watcher.run()
    withExtendedLifetime(lock) {}

default:
    fail("uso: kb-gate check | kb-gate run")
}
