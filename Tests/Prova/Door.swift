import Foundation
import TestSupport

@testable import BridgeCore

struct WindowsDoor {
    struct Asked: Decodable {
        var op: String?
        var exe: String?
        var cmdline: String?
        var argline: String?
        var dir: String?
        var firsts: Bool?
        var pid: Int?
        var branch: String?
        var haves: [String]?
        var out: String?
        var bundle: String?
        var ref: String?
        var path: String?
        var tmp: String?
        var sha: String?
        var replace: String?
        var body: String?
    }

    static let usage = "kb-prova --windows-door CASA CLAUDE REGISTO"
    static let sftp = "/usr/libexec/sftp-server"

    let disk: DiskWindows
    let log: URL
    private var files: FileManager { .default }
    private var data: String { "\(disk.home)/AppData/Roaming/KiwiBridge" }

    static func open(_ arguments: [String]) async -> Int32 {
        let environment = ProcessInfo.processInfo.environment
        guard arguments.count == 3, let command = environment["SSH_ORIGINAL_COMMAND"] else {
            FileHandle.standardError.write(Data("\(usage)\n".utf8))
            return 2
        }
        let home = arguments[0]
        if command == sftp { return serveFiles(home) }
        var config = BackgroundSessionsConfig()
        config.macClaudePath = arguments[1]
        config.macJobs = URL(filePath: home).appending(path: ".claude/jobs")
        let door = WindowsDoor(
            disk: DiskWindows(home: home, claude: BackgroundSessions(device: .mac, config: config), namesAreWindows: true), log: URL(filePath: arguments[2]))
        let said = await door.answer(command)
        FileHandle.standardOutput.write(Data(said.stdout.utf8))
        FileHandle.standardError.write(Data(said.stderr.utf8))
        return said.exitCode
    }

    private static func serveFiles(_ home: String) -> Int32 {
        var words: [UnsafeMutablePointer<CChar>?] = [sftp, "-d", home].map { strdup($0) }
        words.append(nil)
        execv(sftp, words)
        return 1
    }

    private func note(_ line: String) {
        guard let file = fopen(log.path, "a") else { return }
        fputs("\(line)\n", file)
        fclose(file)
    }

    private func input() -> Data { (try? FileHandle.standardInput.readToEnd()) ?? Data() }

    private func asked(_ raw: Data) -> Asked? {
        let text = String(decoding: raw, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines)
        return Data(base64Encoded: text).flatMap { try? JSONDecoder().decode(Asked.self, from: $0) }
    }

    func answer(_ command: String) async -> CommandResult {
        switch command {
        case "exit":
            note("exit")
            return CommandResult(exitCode: 0)
        case PowerShell.commandLine(WindowsBridge.statusScript):
            note("status")
            return CommandResult(exitCode: 0, stdout: "free_kb=8388608\ntotal_kb=33554432\n")
        case KeptOptions.windowsCommand:
            note("opções guardadas")
            return await DiskRunner(disk: disk).run("", [command], stdin: input(), timeout: .seconds(60), onLine: nil)
        case WindowsDefaultFolder.command:
            return folder(String(decoding: input(), as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines))
        default: break
        }
        let known = [
            BackgroundSessions.windowsCommand: "sessões", WindowsCommands.command: "git", WindowsFiles.command: "arquivos",
            WindowsSideFolder.command: "resultados", WindowsParkedJournal.command: "diário",
        ]
        guard let name = known[command] else { return unknown("um comando que não é de nenhum script da Bridge: \(command.prefix(80))") }
        let raw = input()
        guard let job = asked(raw) else { return unknown("\(name): um pedido que não se lê") }
        note("\(name) \(job.op ?? job.cmdline?.split(separator: " ").first.map(String.init) ?? "?")")
        switch command {
        case BackgroundSessions.windowsCommand: return await session(job, command, raw)
        case WindowsCommands.command: return await work(job)
        case WindowsFiles.command: return await file(job)
        case WindowsSideFolder.command: return await results(job, raw)
        default: return journal(job)
        }
    }

    private func unknown(_ what: String) -> CommandResult {
        note("DESCONHECIDO \(what)")
        return CommandResult(exitCode: 97, stderr: "o Windows da prova não conhece \(what)\n")
    }

    private func session(_ job: Asked, _ command: String, _ raw: Data) async -> CommandResult {
        if job.exe == "kiwi" { return CommandResult(exitCode: 127, stderr: "kiwi.exe não encontrado\n") }
        if let folder = job.dir, !files.fileExists(atPath: disk.real(folder)) { return CommandResult(exitCode: 126, stderr: "pasta não existe\n") }
        var ran = await DiskRunner(disk: disk).run("", [command], stdin: raw, timeout: .seconds(120), onLine: nil)
        guard job.firsts == true else { return ran }
        let jobs = disk.claude.config.macJobs
        let ids = ((try? files.contentsOfDirectory(atPath: jobs.path)) ?? []).filter(SessionAttach.isShortID).sorted()
        let first = ids.filter { (BackgroundSessions.read($0, in: jobs) as BackgroundSessions.Asking?)?.needs == BackgroundSessions.firstNeed }
        let over = ids.filter { (BackgroundSessions.read($0, in: jobs) as BackgroundSessions.Job?)?.isOver == true }
        ran.stdout =
            "\(BackgroundSessions.freshPrefix)\(first.joined(separator: ","))\n\(BackgroundSessions.overPrefix)\(over.joined(separator: ","))\n" + ran.stdout
        return ran
    }

    private func work(_ job: Asked) async -> CommandResult {
        let folder = job.dir ?? DiskWindows.user
        guard files.fileExists(atPath: disk.real(folder)) else { return CommandResult(exitCode: WindowsCommands.folderMissing, stderr: "pasta não existe\n") }
        switch job.op {
        case "run":
            guard job.exe == "git", let line = job.argline else { return unknown("o programa \(job.exe ?? "?")") }
            var ran = await disk.git(windowsArgv(line), in: folder)
            ran.stdout = ran.stdout.replacing(disk.home, with: DiskWindows.user.replacing("\\", with: "/"))
            return ran
        case "bundle":
            guard let branch = job.branch, let out = job.out else { return unknown("bundle sem ramo") }
            return await disk.bundle(folder: folder, branch: branch, haves: job.haves ?? [], to: out)
        case "fetch":
            guard let branch = job.branch, let bundle = job.bundle, let ref = job.ref else { return unknown("fetch sem ramo") }
            return await disk.fetchBundle(folder: folder, bundle: bundle, branch: branch, into: ref)
        case "alive":
            return CommandResult(exitCode: 0, stdout: "alive=\(await disk.isRunning(pid: job.pid ?? 0) == true ? 1 : 0)\n")
        default: return unknown("git \(job.op ?? "?")")
        }
    }

    private func file(_ job: Asked) async -> CommandResult {
        guard let path = job.path else { return unknown("arquivos sem caminho") }
        let real = disk.path(path)
        switch job.op {
        case "info":
            guard case .success(let found?) = await disk.info(path) else { return CommandResult(exitCode: 0, stdout: "state=none\n") }
            return CommandResult(exitCode: 0, stdout: "state=file\nsha=\(found.sha256)\nsize=\(found.size)\n")
        case "folder":
            return made { try files.createDirectory(atPath: (real as NSString).deletingLastPathComponent, withIntermediateDirectories: true) }
        case "place":
            guard let half = job.tmp.map(disk.path), files.fileExists(atPath: half) else { return CommandResult(exitCode: WindowsFiles.notThere) }
            guard WindowsFiles.sha256(ofFile: half) == job.sha else {
                try? files.removeItem(atPath: half)
                return CommandResult(exitCode: WindowsFiles.hashDiffers)
            }
            if files.fileExists(atPath: real) {
                guard job.replace == "1" else {
                    try? files.removeItem(atPath: half)
                    return CommandResult(exitCode: WindowsFiles.alreadyThere)
                }
                try? files.removeItem(atPath: real)
            }
            var placed = made { try files.moveItem(atPath: half, toPath: real) }
            placed.stdout = "sha=\(WindowsFiles.sha256(ofFile: real) ?? "")\n"
            return placed
        case "remove", "removeFolder":
            try? files.removeItem(atPath: real)
            return CommandResult(exitCode: files.fileExists(atPath: real) ? WindowsFiles.stillThere : 0)
        default: return unknown("arquivos \(job.op ?? "?")")
        }
    }

    private func results(_ asked: Asked, _ raw: Data) async -> CommandResult {
        struct Side: Decodable {
            var path: String
            var archive: String?
            var files: [SideFile]?
        }
        let text = String(decoding: raw, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines)
        guard let job = Data(base64Encoded: text).flatMap({ try? JSONDecoder().decode(Side.self, from: $0) }) else {
            return unknown("resultados que não se leem")
        }
        let problem: WindowsFiles.Problem?
        switch (asked.op, job.archive) {
        case ("tree", _):
            guard case .success(let tree) = await disk.sideTree(job.path) else { return CommandResult(exitCode: 1, stderr: "não li \(job.path)\n") }
            func coded(_ path: String) -> String { Data(path.utf8).base64EncodedString() }
            let lines =
                ["root \(disk.shown(disk.path(job.path)).count)"] + tree.files.map { "file \($0.sha) \($0.size) \(coded($0.path))" }
                + tree.skipped.map { "skip \(coded($0))" }
            return CommandResult(exitCode: 0, stdout: lines.joined(separator: "\n") + "\n")
        case ("pack", let archive?): problem = await disk.sidePack(job.path, job.files ?? [], to: archive)
        case ("unpack", let archive?): problem = await disk.sideUnpack(archive, job.files ?? [], into: job.path)
        case ("clear", _): problem = await disk.sideClear(job.path, job.files ?? [])
        default: return unknown("resultados \(asked.op ?? "?")")
        }
        return problem.map { CommandResult(exitCode: 1, stderr: "\($0)\n") } ?? CommandResult(exitCode: 0)
    }

    private func journal(_ job: Asked) -> CommandResult {
        let file = "\(data)/game-mode/windows-parked.json"
        switch job.op {
        case "exists": return CommandResult(exitCode: 0, stdout: "state=\(files.fileExists(atPath: file) ? "file" : "none")\n")
        case "read":
            guard let body = files.contents(atPath: file) else { return CommandResult(exitCode: 0, stdout: "state=none\n") }
            return CommandResult(exitCode: 0, stdout: "state=file\nbody=\(body.base64EncodedString())\n")
        case "write":
            guard let body = job.body.flatMap({ Data(base64Encoded: $0) }) else { return unknown("diário sem corpo") }
            var wrote = made {
                try files.createDirectory(atPath: (file as NSString).deletingLastPathComponent, withIntermediateDirectories: true)
                try body.write(to: URL(filePath: file), options: .atomic)
            }
            wrote.stdout = "sha=\(WindowsFiles.sha256(ofFile: file) ?? "")\n"
            return wrote
        case "clear":
            try? files.removeItem(atPath: file)
            return CommandResult(exitCode: files.fileExists(atPath: file) ? WindowsParkedJournal.stillThere : 0)
        default: return unknown("diário \(job.op ?? "?")")
        }
    }

    private func folder(_ op: String) -> CommandResult {
        guard let asked = WindowsDefaultFolder.Op(rawValue: op) else { return unknown("pasta padrão \(op)") }
        note("pasta padrão \(op)")
        let standard = "\(DiskWindows.user)\\Bridge"
        func line(_ name: String, _ text: String) -> String { "\(name)=\(Data(text.utf8).base64EncodedString())\n" }
        var said = CommandResult(exitCode: 0)
        if asked == .ready { said = made { try files.createDirectory(atPath: disk.real(standard), withIntermediateDirectories: true) } }
        said.stdout = line("folder", standard) + line("home", DiskWindows.user)
        return said
    }

    private func made(_ work: () throws -> Void) -> CommandResult {
        do { try work() } catch { return CommandResult(exitCode: 1, stderr: "\(error)\n") }
        return CommandResult(exitCode: 0)
    }
}
