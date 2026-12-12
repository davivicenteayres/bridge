// kb-run-build: roda um build aprovado, como o usuário `kiwibuild`.
//
// Instalado com dono root em /usr/local/libexec/kiwibridge/kb-run-build. O app chama
// `sudo -n -u kiwibuild /usr/local/libexec/kiwibridge/kb-run-build`, sem argumento nenhum,
// e manda o pedido em JSON pela entrada padrão: {"repo":…,"commit":…,"command":…}.
// Sai com o código do comando, ou 64–67/124 quando o problema é do próprio runner.
import BuildGateCore
import Darwin
import Foundation

guard CommandLine.arguments.count == 1 else {
    FileHandle.standardError.write(Data("kb-run-build não aceita argumentos; o pedido vem pela entrada padrão\n".utf8))
    exit(BuildRunner.Code.badJob.rawValue)
}

// The home from the user database, not from $HOME: sudo decides the user, not the caller.
guard let entry = getpwuid(getuid()), let homeC = entry.pointee.pw_dir else {
    FileHandle.standardError.write(Data("kb-run-build: não achei a pasta do usuário\n".utf8))
    exit(BuildRunner.Code.badJob.rawValue)
}
let home = String(cString: homeC)
try? FileManager.default.createDirectory(atPath: "\(home)/tmp", withIntermediateDirectories: true)

let input = FileHandle.standardInput.readData(ofLength: 4097)
let runner = BuildRunner(paths: .init(workRoot: "\(home)/work"), home: home)
let work = Task {
    await runner.run(stdin: input) { line in
        FileHandle.standardOutput.write(Data((line + "\n").utf8))
    }
}

// sudo passes SIGTERM/SIGINT/SIGHUP on (the app cancelled or gave up): cancelling the task kills
// the build's whole process group, so nothing keeps running as kiwibuild after we're gone.
var sources: [DispatchSourceSignal] = []
for sig in [SIGTERM, SIGINT, SIGHUP] {
    signal(sig, SIG_IGN)
    let source = DispatchSource.makeSignalSource(signal: sig, queue: .global())
    source.setEventHandler { work.cancel() }
    source.resume()
    sources.append(source)
}

let code = await work.value
exit(work.isCancelled ? 128 + SIGTERM : code)
