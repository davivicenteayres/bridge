import Foundation

@testable import BridgeCore

struct Asked {
    var data = ""
    var fake: String?
    var prova: String?
    var real = false
    var windows: String?

    static let usage = """
        kb-prova --data PASTA (--fake CLAUDE --prova KB_PROVA | --real --windows PASTA_NO_WINDOWS)

          --data PASTA      pasta absoluta só da prova, neste Mac
          --fake CLAUDE     o claude de mentira; o Windows é simulado neste Mac
          --prova KB_PROVA  o kb-prova do Windows, compilado para este Mac
          --real            o Claude Code deste Mac e o do Windows, por ssh
          --windows PASTA   pasta da prova no Windows, com o kb-prova.exe dentro (C:\\Users\\nome\\kb-prova)
        """

    init(_ arguments: [String]) throws {
        var left = arguments.makeIterator()
        while let word = left.next() {
            switch word {
            case "--data": data = left.next() ?? ""
            case "--fake": fake = left.next()
            case "--prova": prova = left.next()
            case "--real": real = true
            case "--windows": windows = left.next()
            default: throw ProofFailure("não conheço \(word)\n\n\(Self.usage)")
            }
        }
        try check(data.hasPrefix("/"), "--data tem de ser um caminho absoluto\n\n\(Self.usage)")
        try check(real ? fake == nil && prova == nil && windows != nil : fake != nil && prova != nil && windows == nil, "faltam opções\n\n\(Self.usage)")
    }
}

struct World {
    static let mark = "kb-prova.txt"
    static let presetID = "kb-prova"

    let asked: Asked
    let data: URL
    let isReal: Bool
    let macHome: String
    let mac: BackgroundSessions
    let windows: any NativeWindows
    let ours: Ours
    let ops: NativeCrossingOps
    let engine: CrossingEngine
    let crossings: CrossingStore
    let transport: ProcessEloTransport
    let publicKey: @Sendable () async -> CommandResult
    let linkResult: @Sendable () async throws -> String
    let windowsFolder: String
    let windowsRelative: String
    let patience: Duration
    let calm: Duration
    let removeOnWindows: @Sendable (String) async -> WindowsFiles.Problem?

    static func ownFolder(_ path: String) throws -> URL {
        let files = FileManager.default
        if let inside = try? files.contentsOfDirectory(atPath: path), !inside.isEmpty {
            try check(inside.contains(mark), "\(path) já tem coisas que não são da prova: escolha uma pasta nova")
        }
        try files.createDirectory(atPath: path, withIntermediateDirectories: true)
        guard let real = realpath(path, nil) else { throw ProofFailure("não abri \(path)") }
        defer { free(real) }
        let folder = URL(filePath: String(cString: real), directoryHint: .isDirectory)
        try Data("Pasta da kb-prova. Pode apagar.\n".utf8).write(to: folder.appending(path: mark))
        return folder
    }

    static func preset(openFromOutside: Bool = false) -> Preset {
        var preset = Preset.blank(id: presetID, name: "kb-prova")
        preset.shortcut = "prova"
        preset.model = .haiku
        preset.tools = .full
        preset.openFromOutside = openFromOutside
        return preset
    }

    private static func wrapper(_ name: String, claude: String, home: String, in data: URL) throws -> String {
        let folder = data.appending(path: "bin")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let file = folder.appending(path: name)
        let quoted = [home, claude].map { "'\($0.replacingOccurrences(of: "'", with: "'\\''"))'" }
        try Data("#!/bin/sh\nKB_FAKE_CLAUDE_HOME=\(quoted[0]) exec \(quoted[1]) \"$@\"\n".utf8).write(to: file)
        try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: file.path)
        return file.path
    }

    private static func sessions(claude: String?, home: String) -> BackgroundSessions {
        var config = BackgroundSessionsConfig()
        if let claude {
            config.macClaudePath = claude
            config.macKiwiPath = "\(home)/sem-kiwi"
        }
        config.macJobs = URL(filePath: home).appending(path: ".claude/jobs")
        config.accepts = [.trustFolder]
        return BackgroundSessions(device: .mac, config: config)
    }

    func parker(_ journal: URL) -> MacParker {
        MacParker(store: ParkedSessionsStore(url: journal), pollEvery: .milliseconds(500), config: mac.config)
    }

    init(_ asked: Asked) throws {
        let data = try Self.ownFolder(asked.data)
        BridgeLog.start(BridgeLog(file: LogFile(folder: data.appending(path: "log")), toSystem: false))
        self.asked = asked
        self.data = data
        isReal = asked.real
        let bridge = BridgeConfig()
        let windowsComputer: any Computer
        if let fake = asked.fake, let prova = asked.prova {
            let homes = ["mac-home", "windows-home"].map { data.appending(path: $0).path }
            for home in homes { try FileManager.default.createDirectory(atPath: home, withIntermediateDirectories: true) }
            macHome = homes[0]
            mac = Self.sessions(claude: try Self.wrapper("claude-mac", claude: fake, home: homes[0], in: data), home: homes[0])
            let disk = DiskWindows(
                home: homes[1],
                claude: Self.sessions(claude: try Self.wrapper("claude-windows", claude: fake, home: homes[1], in: data), home: homes[1]))
            windows = disk
            windowsComputer = disk
            windowsFolder = "\(DiskWindows.user)\\kb-prova"
            let there = "\(homes[1])/kb-prova/elo"
            transport = ProcessEloTransport(executable: prova, arguments: ["--elo", "--data", there])
            publicKey = { await ProcessRunner().run(prova, ["--elo-key", "--data", there], timeout: .seconds(60)) }
            linkResult = { try String(contentsOfFile: "\(there)/elo.txt", encoding: .utf8) }
            patience = .seconds(20)
            calm = .seconds(1)
            removeOnWindows = { await disk.remove($0) }
        } else {
            let folder = asked.windows ?? ""
            let parts = folder.split(separator: "\\").map(String.init)
            try check(parts.count >= 4 && parts[1].lowercased() == "users", "--windows tem de ser uma pasta de dentro da pessoal de lá")
            try check(WindowsCommands.folderProblem(folder) == nil, "--windows não serve: \(folder)")
            macHome = FileManager.default.homeDirectoryForCurrentUser.path
            mac = Self.sessions(claude: nil, home: macHome)
            var config = BackgroundSessionsConfig()
            config.accepts = [.trustFolder]
            let live = LiveNativeWindows(bridge: bridge)
            windows = live
            windowsComputer = RealComputer(sessions: BackgroundSessions(device: .windows, config: config, bridge: bridge))
            windowsFolder = folder
            let relative = parts[3...].joined(separator: "/")
            func command(_ work: String) -> String {
                PowerShell.commandLine("& \(PowerShell.singleQuoted("\(folder)\\kb-prova.exe")) \(work) --data \(PowerShell.singleQuoted("\(folder)\\elo"))")
            }
            let arguments = ["-T", "-o", "BatchMode=yes", "-o", "ConnectTimeout=\(bridge.connectTimeoutSeconds)", bridge.windowsHost]
            transport = ProcessEloTransport(executable: bridge.sshPath, arguments: arguments + [command("--elo")])
            let ask = arguments + [command("--elo-key")]
            publicKey = { await ProcessRunner().run(bridge.sshPath, ask, timeout: .seconds(60)) }
            linkResult = {
                let copy = data.appending(path: "elo-do-windows.txt")
                guard try await live.download("\(relative)/elo/elo.txt", to: copy.path, replace: true).get() != nil else { return "" }
                return try String(contentsOf: copy, encoding: .utf8)
            }
            patience = .seconds(240)
            calm = .seconds(8)
            removeOnWindows = { await live.files.removeFolder($0) }
        }
        windowsRelative = windowsFolder.split(separator: "\\").dropFirst(3).joined(separator: "/")
        ours = try Ours(mac: RealComputer(sessions: mac), windows: windowsComputer, file: data.appending(path: "agentes.json"))
        ops = Self.ops(windows, macHome: macHome, sessions: mac.config, data: data)
        crossings = CrossingStore(folder: data.appending(path: "crossings"))
        engine = CrossingEngine(
            ops: ops, store: crossings, stayHere: { StayHereList() }, leftovers: data.appending(path: "sobras"))
    }

    static func ops(_ windows: any NativeWindows, macHome: String, sessions: BackgroundSessionsConfig, data: URL) -> NativeCrossingOps {
        var ops = NativeCrossingOps(windows: windows, mac: MacPaths(home: macHome), sessions: sessions, scratch: data.path)
        ops.standard = DefaultFolderStore(url: data.appending(path: "pasta-padrao.json"), home: data)
        ops.trust = ClaudeTrust(url: data.appending(path: "confianca.json"))
        ops.opened = OpenedPresets(url: data.appending(path: "presets-abertos.json"))
        ops.carried = data.appending(path: "resultados")
        return ops
    }

    func another(_ name: String) throws -> World {
        var asked = asked
        asked.data = data.appending(path: name).path
        return try World(asked)
    }

    var testFolder: String { data.path.hasSuffix("/") ? String(data.path.dropLast()) : data.path }
    var lock: String { isReal ? "/tmp/kb-prova-\(getuid()).lock" : "\(testFolder)/prova.lock" }

    func clean(_ crossing: CrossingProof) async throws {
        func conversations(_ folder: String) -> String { ".claude/projects/\(MacCrossingSide.claudeProjectFolder(folder))" }
        for path in [crossing.windowsRelative, "\(crossing.windowsRelative).bundle", conversations(crossing.windowsFolder)] {
            if let problem = await removeOnWindows(path) { throw problem }
        }
        let own = [crossing.macFolder, "\(crossing.macFolder).bundle", crossing.github, data.appending(path: "Bridge").path]
        let talks = [crossing.macFolder, data.appending(path: "Bridge").path].map { "\(macHome)/\(conversations($0))" }
        for path in own + talks where FileManager.default.fileExists(atPath: path) { try FileManager.default.removeItem(atPath: path) }
    }
}
