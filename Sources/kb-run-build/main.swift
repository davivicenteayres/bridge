import BuildGateCore
import Darwin
import Foundation

guard CommandLine.arguments.count == 1 else {
    FileHandle.standardError.write(Data("kb-run-build não aceita argumentos; o pedido vem pela entrada padrão\n".utf8))
    exit(BuildRunner.Code.badJob.rawValue)
}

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
