import Foundation

public enum SessionDevice: String, Sendable, Equatable, CaseIterable {
    case mac
    case windows

    public var label: String {
        switch self {
        case .mac: "Mac"
        case .windows: "Windows"
        }
    }
}

public struct BackgroundSession: Sendable, Equatable {
    public enum Kind: Sendable, Equatable {
        case interactive, background, other(String)

        init(_ raw: String) {
            switch raw {
            case "interactive": self = .interactive
            case "background": self = .background
            default: self = .other(raw)
            }
        }
    }

    public enum State: Sendable, Equatable {
        case fresh, working, blocked, done, failed, stopped, other(String)

        init(_ raw: String) {
            switch raw {
            case "working": self = .working
            case "blocked": self = .blocked
            case "done": self = .done
            case "failed": self = .failed
            case "stopped": self = .stopped
            default: self = .other(raw)
            }
        }
    }

    public enum Status: Sendable, Equatable {
        case busy, waiting, idle, other(String)

        init(_ raw: String) {
            switch raw {
            case "busy": self = .busy
            case "waiting": self = .waiting
            case "idle": self = .idle
            default: self = .other(raw)
            }
        }
    }

    public var shortID: String?
    public var sessionID: String?
    public var name: String?
    public var cwd: String
    public var kind: Kind
    public var state: State?
    public var pid: Int?
    public var status: Status?
    public var waitingFor: String?
    public var startedAt: Date
    public internal(set) var listWasStuck = false

    public init(
        shortID: String? = nil, sessionID: String? = nil, name: String? = nil, cwd: String, kind: Kind, state: State? = nil,
        pid: Int? = nil, status: Status? = nil, waitingFor: String? = nil, startedAt: Date
    ) {
        self.shortID = shortID
        self.sessionID = sessionID
        self.name = name
        self.cwd = cwd
        self.kind = kind
        self.state = state
        self.pid = pid
        self.status = status
        self.waitingFor = waitingFor
        self.startedAt = startedAt
    }

    public var isAlive: Bool { pid != nil }

    public var isAsleep: Bool {
        guard kind == .background, pid == nil, let state else { return false }
        return state == .working || state == .blocked || state == .done
    }
}

public struct BackgroundSessionList: Sendable, Equatable {
    public var device: SessionDevice
    public var sessions: [BackgroundSession]
    public var problem: String?

    public init(device: SessionDevice, sessions: [BackgroundSession] = [], problem: String? = nil) {
        self.device = device
        self.sessions = sessions
        self.problem = problem
    }
}

public struct StartedSession: Sendable, Equatable {
    public var shortID: String
    public var name: String?
    public var note: String?
    public var sessionID: String?
    public var copyOf: String?
    var tookOptions = false
    public var withoutReading: String?

    public init(shortID: String, name: String? = nil, note: String? = nil, sessionID: String? = nil, copyOf: String? = nil) {
        self.shortID = shortID
        self.name = name
        self.note = note
        self.sessionID = sessionID
        self.copyOf = copyOf
    }

    public var isCopy: Bool { copyOf != nil }

    public func copyNotStopped(_ error: SessionError) -> String {
        "o Claude abriu uma cópia (\(shortID)) em vez de retomar o agente, e a cópia não parou: \(error)"
    }
}

public struct SessionStart: Sendable, Equatable {
    public var name: String
    public var folder: String
    public var prompt: String?
    public var options: [String]

    public init(name: String, folder: String, prompt: String? = nil, options: [String] = []) {
        self.name = name
        self.folder = folder
        self.prompt = prompt
        self.options = options
    }
}

public struct SessionResume: Sendable, Equatable {
    public var sessionID: String
    public var folder: String?
    public var message: String
    public var options: [String]
    public var name: String?

    public init(sessionID: String, folder: String? = nil, message: String, options: [String] = [], name: String? = nil) {
        self.sessionID = sessionID
        self.folder = folder
        self.message = message
        self.options = options
        self.name = name
    }
}

public enum SessionError: Error, Sendable, Equatable, CustomStringConvertible {
    case invalid(String)
    case unreachable
    case claudeMissing
    case folderMissing(String)
    case stillRunning(String)
    case notFound(String)
    case timedOut(String)
    case failed(String)

    public var description: String {
        switch self {
        case .invalid(let why): why
        case .unreachable: "Não alcancei o Windows. Ele está ligado e na mesma rede de casa?"
        case .claudeMissing: "Não achei o Claude Code nesse computador."
        case .folderMissing(let folder): "A pasta \(folder) não existe nesse computador."
        case .stillRunning(let id): "O agente \(id) ainda está rodando: retomar agora criaria uma cópia."
        case .notFound(let id): "Não achei o agente \(id)."
        case .timedOut(let what): "\(what) passou do tempo."
        case .failed(let why): why
        }
    }
}

public struct BackgroundSessionsConfig: Sendable {
    public var macClaudePath: String = BackgroundSessionsConfig.findClaude()
    public var macJobs: URL = FileManager.default.homeDirectoryForCurrentUser.appending(path: ".claude/jobs")
    public var macKiwiPath: String = LocalChannels.findKiwi() ?? "kiwi"
    public var listTimeout: Duration = .seconds(15)
    public var startTimeout: Duration = .seconds(90)
    public var stopTimeout: Duration = .seconds(30)
    public var stopAllTimeout: Duration = .seconds(60)
    public var accepts: Set<SessionLaunch.PersonStep> = AutoAccept.steps()
    public var instructions: @Sendable () -> [String] = { ((try? PresetStore().load()) ?? []).map(\.extraInstructions) }

    public init() {}

    public static func findClaude() -> String {
        let home = FileManager.default.homeDirectoryForCurrentUser.path
        let candidates = ["\(home)/.local/bin/claude", "/opt/homebrew/bin/claude", "/usr/local/bin/claude"]
        return candidates.first { FileManager.default.isExecutableFile(atPath: $0) } ?? "claude"
    }
}

public struct BackgroundSessions: Sendable {
    public let device: SessionDevice
    public let config: BackgroundSessionsConfig
    let bridge: WindowsBridge

    public init(
        device: SessionDevice, config: BackgroundSessionsConfig = BackgroundSessionsConfig(), bridge: BridgeConfig = BridgeConfig(),
        runner: any CommandRunner = ProcessRunner()
    ) {
        self.device = device
        self.config = config
        self.bridge = WindowsBridge(config: bridge, runner: runner)
    }

    func accepting(_ steps: Set<SessionLaunch.PersonStep>) -> BackgroundSessions {
        var wider = config
        wider.accepts.formUnion(steps)
        return BackgroundSessions(device: device, config: wider, bridge: bridge.config, runner: bridge.runner)
    }

    static let macFolderMissing: Int32 = 126
    static let claudeNotFound: Int32 = 127
    static let maxPrompt = 4000
    static let maxOption = 4000
    static let maxWindowsCommandLine = 30000
    static let forbiddenOptions: Set<String> = [
        "--bg", "--background", "-p", "--print", "--resume", "-r", "--continue", "-c", "--fork-session", "--name", "-n",
    ]

    public func list() async -> BackgroundSessionList {
        let result = await claude(Self.listArguments, in: nil, timeout: config.listTimeout)
        if let error = Self.error(result, doing: "A lista de agentes") {
            return BackgroundSessionList(device: device, problem: error.description)
        }
        guard let sessions = Self.parseList(result.stdout) else {
            return BackgroundSessionList(device: device, problem: "O Claude Code do \(device.label) respondeu num formato que não conheço.")
        }
        return BackgroundSessionList(device: device, sessions: corrected(sessions, output: result.stdout))
    }

    public func start(_ request: SessionStart) async -> Result<StartedSession, SessionError> {
        if let problem = Self.nameProblem(request.name) ?? folderProblem(request.folder) ?? request.prompt.flatMap(Self.promptProblem)
            ?? Self.optionsProblem(request.options)
        {
            return .failure(.invalid(problem))
        }
        let arguments = ["--bg", "--name", request.name] + request.options + (request.prompt.map { [$0] } ?? [])
        return await launch(arguments, in: request.folder, doing: "Abrir o agente") { $0.name == request.name && $0.isAlive }
    }

    public func resume(_ request: SessionResume) async -> Result<StartedSession, SessionError> {
        guard Self.isValidSessionID(request.sessionID) else { return .failure(.invalid("Agente inválido: \(request.sessionID)")) }
        if let problem = Self.promptProblem(request.message) ?? Self.optionsProblem(request.options) ?? request.name.flatMap(Self.keptNameProblem) {
            return .failure(.invalid(problem))
        }
        let listed = await list()
        if let problem = listed.problem { return .failure(.failed(problem)) }
        let known = listed.sessions.first { $0.sessionID == request.sessionID }
        if known?.isAlive == true { return .failure(.stillRunning(request.sessionID)) }
        guard let folder = request.folder ?? known?.cwd else { return .failure(.notFound(request.sessionID)) }
        if let problem = folderProblem(folder) { return .failure(.invalid(problem)) }
        let named = request.name.map { ["--name", $0] } ?? []
        let flags = known == nil ? named + request.options : []
        let arguments = ["--resume", request.sessionID, "--bg"] + flags + [request.message]
        let result = await launch(arguments, in: folder, doing: "Retomar o agente") { $0.sessionID == request.sessionID && $0.isAlive }
        guard case .success(var started) = result else { return result }
        if request.sessionID.lowercased().hasPrefix(started.shortID.lowercased()) {
            started.sessionID = request.sessionID
            started.tookOptions = known == nil
            return .success(started)
        }
        started.copyOf = request.sessionID
        started.sessionID = await list().sessions.first { $0.shortID == started.shortID }?.sessionID
        return .success(started)
    }

    public func stop(_ id: String) async -> SessionError? {
        guard Self.isValidShortID(id) else { return .invalid("Agente inválido: \(id)") }
        return Self.error(await claude(["stop", id], in: nil, timeout: config.stopTimeout), doing: "Parar o agente")
    }

    public func stopAll() async -> SessionError? {
        Self.error(await claude(["daemon", "stop", "--any"], in: nil, timeout: config.stopAllTimeout), doing: "Desligar os agentes")
    }

    func launch(
        _ asked: [String], in folder: String, doing what: String, opened: (BackgroundSession) -> Bool
    ) async -> Result<StartedSession, SessionError> {
        let (arguments, withoutReading) = await readingChecked(asked)
        if device == .windows, Self.windowsCommandLine(arguments).utf16.count > Self.maxWindowsCommandLine {
            return .failure(.invalid("O comando ficou grande demais pro Windows; encurte o prompt ou as opções."))
        }
        var result = await attempt(arguments, in: folder, doing: what, opened: opened)
        var tried: Set<SessionLaunch.PersonStep> = []
        while case .failure(let error) = result, let step = SessionLaunch.personStep(for: error), config.accepts.contains(step),
            tried.insert(step).inserted, await accept(step, in: folder) == .accepted
        {
            result = await attempt(arguments, in: folder, doing: what, opened: opened)
        }
        guard case .success(var started) = result else { return result }
        started.withoutReading = withoutReading
        return .success(started)
    }

    func attempt(
        _ arguments: [String], in folder: String, doing what: String, opened: (BackgroundSession) -> Bool
    ) async -> Result<StartedSession, SessionError> {
        let result = await claude(arguments, in: folder, timeout: config.startTimeout)
        if result.timedOut {
            if let session = await list().sessions.first(where: opened), let shortID = session.shortID {
                return .success(StartedSession(shortID: shortID, name: session.name))
            }
            return .failure(.failed("\(what) passou do tempo e o agente não apareceu na lista. Confira a lista antes de tentar de novo."))
        }
        if let error = Self.error(result, doing: what, folder: folder) { return .failure(error) }
        guard let started = Self.parseStarted(result.stdout) else {
            return .failure(.failed("\(what): o Claude Code não disse qual agente abriu."))
        }
        return .success(started)
    }

    enum Program: String, Encodable {
        case claude, kiwi
    }

    func claude(_ arguments: [String], in folder: String?, timeout: Duration) async -> CommandResult {
        await run(.claude, arguments, in: folder, timeout: timeout)
    }

    func run(_ program: Program, _ arguments: [String], in folder: String?, seatToken: String? = nil, timeout: Duration) async -> CommandResult {
        let area: LogArea = program == .kiwi ? .assentos : .sessoes
        let text = LogText.command(program.rawValue, arguments, home: NSHomeDirectory()) + " no \(device.label)"
        return await BridgeLog.$hidesOutput.withValue(BridgeLog.hidesOutput || arguments.contains("--bg")) {
            await BridgeLog.doing(area, text) {
                await runUnlogged(program, arguments, in: folder, seatToken: seatToken, timeout: timeout)
            }
        }
    }

    private func runUnlogged(_ program: Program, _ arguments: [String], in folder: String?, seatToken: String?, timeout: Duration) async
        -> CommandResult
    {
        switch device {
        case .mac where program == .kiwi:
            let marker = seatToken == nil ? [] : ["--token"]
            return await bridge.runner.run(
                "/bin/sh", ["-c", Self.macKiwiScript, "kb-kiwi", folder ?? "~"] + marker + [config.macKiwiPath] + arguments,
                stdin: seatToken.map { Data(($0 + "\n").utf8) }, timeout: timeout, onLine: nil)
        case .mac:
            guard seatToken == nil else { return CommandResult(exitCode: -1, stderr: "o token do assento só vai pro kiwi") }
            return await bridge.runner.run(
                "/bin/zsh", ["-l", "-c", Self.macScript, "kb-claude", folder ?? "~", config.macClaudePath] + arguments.map(Self.macWord), timeout: timeout)
        case .windows:
            let firsts = program == .claude && arguments == Self.listArguments
            guard let job = Self.windowsJob(program, commandLine: Self.windowsCommandLine(arguments), folder: folder, seatToken: seatToken, firsts: firsts)
            else {
                return CommandResult(exitCode: -1, stderr: "não consegui montar o pedido pro Windows")
            }
            return await bridge.ssh(bridge.config.windowsHost, Self.windowsCommand, stdin: job, timeout: timeout)
        }
    }

    static let windowsCommand = PowerShell.commandLine(windowsScript)

    static func windowsJob(_ program: Program = .claude, commandLine: String, folder: String?, seatToken: String? = nil, firsts: Bool = false, kept: [String]? = nil)
        -> Data?
    {
        struct Job: Encodable {
            var exe: Program
            var cmdline: String
            var dir: String?
            var token: String?
            var firsts: Bool?
            var kept: [String]?
        }
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys]
        guard let json = try? encoder.encode(Job(exe: program, cmdline: commandLine, dir: folder, token: seatToken, firsts: firsts ? true : nil, kept: kept)) else {
            return nil
        }
        return Data((json.base64EncodedString() + "\n").utf8)
    }

    static let macScript = #"""
        dir=$1; shift
        [ "$dir" = "~" ] && dir=$HOME
        cd -- "$dir" 2>/dev/null || exit 126
        words=()
        for word in "$@"; do
          case $word in
            kb64:*) word=$(printf %s "${word#kb64:}" | /usr/bin/base64 -D; printf x); word=${word%x} ;;
          esac
          words+=("$word")
        done
        exec "${words[@]}"
        """#

    static func macWord(_ argument: String) -> String {
        let plain = argument.utf8.allSatisfy { $0 < 0x80 } && !argument.hasPrefix("kb64:")
        return plain ? argument : "kb64:" + Data(argument.utf8).base64EncodedString()
    }

    static let macKiwiScript = #"""
        dir=$1; shift
        [ "$dir" = "~" ] && dir=$HOME
        cd -- "$dir" 2>/dev/null || exit 126
        if [ "$1" = "--token" ]; then
          shift
          IFS= read -r KIWI_SEAT_TOKEN || exit 2
          export KIWI_SEAT_TOKEN
        fi
        [ -x "$1" ] || command -v -- "$1" >/dev/null 2>&1 || exit 127
        exec "$@"
        """#

    static let windowsScript = """
        $ErrorActionPreference = 'Stop'
        [Console]::OutputEncoding = [Text.Encoding]::UTF8
        $job = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String([Console]::In.ReadToEnd().Trim())) | ConvertFrom-Json
        if (-not $job.cmdline) { [Console]::Error.WriteLine('pedido vazio'); exit 2 }
        if ($job.kept) {
          foreach ($id in $job.kept) {
            if ($id -cnotmatch '^[0-9a-f]{8}$') { continue }
            try { $j = Get-Content -LiteralPath (Join-Path $env:USERPROFILE ".claude\\jobs\\$id\\state.json") -Raw -Encoding UTF8 | ConvertFrom-Json } catch { continue }
            $o = [ordered]@{ respawnFlags = $j.respawnFlags }
            foreach ($n in $j.PSObject.Properties) { if ($n.Name -like '*worktree*') { $o[$n.Name] = $n.Value } }
            $t = ConvertTo-Json -InputObject $o -Compress -Depth 4
            [Console]::Out.Write('\(KeptOptions.prefix)' + $id + ' ' + [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($t)) + "`n")
          }
          exit 0
        }
        if ($job.exe -eq 'kiwi') { $name = 'kiwi.exe'; $local = Join-Path $env:USERPROFILE '.kiwi\\bin\\kiwi.exe' }
        else { $name = 'claude.exe'; $local = Join-Path $env:USERPROFILE '.local\\bin\\claude.exe' }
        $exe = Get-Command $name -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Path
        if (-not $exe -and (Test-Path -LiteralPath $local -PathType Leaf)) { $exe = $local }
        if (-not $exe) { [Console]::Error.WriteLine("$name não encontrado"); exit 127 }
        $psi = New-Object System.Diagnostics.ProcessStartInfo
        $psi.FileName = $exe
        $psi.Arguments = $job.cmdline
        if ($job.dir) {
          if (-not (Test-Path -LiteralPath $job.dir -PathType Container)) { [Console]::Error.WriteLine('pasta não existe'); exit 126 }
          $psi.WorkingDirectory = $job.dir
        } else {
          $psi.WorkingDirectory = $env:USERPROFILE
        }
        $psi.UseShellExecute = $false
        if ($job.token) { $psi.EnvironmentVariables['KIWI_SEAT_TOKEN'] = $job.token }
        $psi.RedirectStandardInput = $true
        $psi.RedirectStandardOutput = $true
        $psi.RedirectStandardError = $true
        $psi.StandardOutputEncoding = [Text.Encoding]::UTF8
        $psi.StandardErrorEncoding = [Text.Encoding]::UTF8
        $p = [System.Diagnostics.Process]::Start($psi)
        $p.StandardInput.Close()
        $err = $p.StandardError.ReadToEndAsync()
        $out = $p.StandardOutput.ReadToEnd()
        $p.WaitForExit()
        if ($job.firsts) {
          $first = @(); $over = @()
          foreach ($d in Get-ChildItem -LiteralPath (Join-Path $env:USERPROFILE '.claude\\jobs') -Directory -ErrorAction SilentlyContinue) {
            if ($d.Name -cnotmatch '^[0-9a-f]{8}$') { continue }
            try { $j = Get-Content -LiteralPath (Join-Path $d.FullName 'state.json') -Raw -Encoding UTF8 | ConvertFrom-Json } catch { continue }
            if ($j.needs -ceq '\(firstNeed)') { $first += $d.Name }
            $f = $j.inFlight
            if ($j.tempo -ceq 'idle' -and $f.tasks -eq 0 -and $f.queued -eq 0 -and $f.drainableMonitors -eq 0 -and -not $j.children) { $over += $d.Name }
          }
          [Console]::Out.Write('\(freshPrefix)' + ($first -join ',') + "`n\(overPrefix)" + ($over -join ',') + "`n")
        }
        [Console]::Out.Write($out)
        [Console]::Error.Write($err.Result)
        exit $p.ExitCode
        """

    static func windowsCommandLine(_ arguments: [String]) -> String {
        arguments.map(windowsQuote).joined(separator: " ")
    }

    static func windowsQuote(_ argument: String) -> String {
        let special: Set<Character> = [" ", "\t", "\n", "\u{0B}", "\""]
        if !argument.isEmpty, !argument.contains(where: special.contains) { return argument }
        var quoted = "\""
        var backslashes = 0
        for character in argument {
            if character == "\\" {
                backslashes += 1
                continue
            }
            if character == "\"" {
                quoted += String(repeating: "\\", count: backslashes * 2 + 1) + "\""
            } else {
                quoted += String(repeating: "\\", count: backslashes) + String(character)
            }
            backslashes = 0
        }
        return quoted + String(repeating: "\\", count: backslashes * 2) + "\""
    }

    static func error(_ result: CommandResult, doing what: String, folder: String? = nil) -> SessionError? {
        if result.timedOut { return .timedOut(what) }
        switch result.exitCode {
        case 0: return nil
        case WindowsBridge.sshConnectionFailed: return .unreachable
        case claudeNotFound: return .claudeMissing
        case macFolderMissing: return .folderMissing(folder ?? "?")
        default:
            var why = "\(what) saiu com erro \(result.exitCode)"
            if let detail = WindowsBridge.firstLine(result.stderr) ?? WindowsBridge.firstLine(result.stdout) { why += ": \(detail)" }
            return .failed(why)
        }
    }

    struct RawSession: Decodable {
        var id: String?
        var sessionId: String?
        var name: String?
        var cwd: String
        var kind: String
        var state: String?
        var pid: Int?
        var status: String?
        var waitingFor: String?
        var startedAt: Double

        var session: BackgroundSession {
            BackgroundSession(
                shortID: id, sessionID: sessionId, name: name, cwd: cwd, kind: .init(kind), state: state.map(BackgroundSession.State.init),
                pid: pid, status: status.map(BackgroundSession.Status.init), waitingFor: waitingFor,
                startedAt: Date(timeIntervalSince1970: startedAt / 1000))
        }
    }

    static func parseList(_ output: String) -> [BackgroundSession]? {
        let lines = output.split(separator: "\n", omittingEmptySubsequences: false)
        guard let start = lines.firstIndex(where: { $0.trimmingCharacters(in: .whitespaces).hasPrefix("[") }) else { return nil }
        let json = lines[start...].joined(separator: "\n")
        guard let raw = JSONDecoder.lenient([Lenient<RawSession>].self, from: Data(json.utf8)) else { return nil }
        return raw.values().map(\.session)
    }

    static func parseStarted(_ output: String) -> StartedSession? {
        var started: StartedSession?
        var notes: [String] = []
        for line in output.split(whereSeparator: \.isNewline) {
            let text = line.trimmingCharacters(in: .whitespaces)
            if text.lowercased().hasPrefix("note:") {
                notes.append(String(text.dropFirst(5)).trimmingCharacters(in: .whitespaces))
                continue
            }
            let parts = text.split(separator: "·").map { $0.trimmingCharacters(in: .whitespaces) }
            guard started == nil, parts.count >= 2, parts[0] == "backgrounded", isValidShortID(parts[1]) else { continue }
            started = StartedSession(shortID: parts[1], name: parts.count > 2 && !parts[2].isEmpty ? parts[2] : nil)
        }
        if !notes.isEmpty { started?.note = notes.joined(separator: " ") }
        return started
    }

    static func nameProblem(_ name: String) -> String? {
        isValidShortID(name) ? nil : "Nome de agente inválido: use letras, números, ponto, - e _ (até 64), começando com letra ou número."
    }

    static func keptNameProblem(_ name: String) -> String? {
        let blank = name.trimmingCharacters(in: .whitespaces).isEmpty
        return blank || name.unicodeScalars.count > 200 || name.hasPrefix("-") || hasControl(name, allowing: []) ? "Nome de agente inválido." : nil
    }

    func folderProblem(_ folder: String) -> String? { Self.folderProblem(folder, on: device) }

    static func folderProblem(_ folder: String, on device: SessionDevice) -> String? {
        let bad = "Pasta inválida: \(folder)"
        guard !folder.isEmpty, folder.count <= 1024, !hasControl(folder, allowing: []) else { return bad }
        switch device {
        case .mac:
            guard folder.hasPrefix("/") else { return bad }
            return folder.split(separator: "/").contains("..") ? bad : nil
        case .windows:
            let chars = Array(folder)
            guard chars.count >= 3, chars[0].isASCII, chars[0].isLetter, chars[1] == ":", chars[2] == "\\" || chars[2] == "/",
                !folder.contains("\"")
            else { return bad }
            return folder.split(whereSeparator: { $0 == "\\" || $0 == "/" }).contains("..") ? bad : nil
        }
    }

    static func promptProblem(_ prompt: String) -> String? {
        if prompt.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { return "O recado do agente está vazio." }
        if prompt.count > maxPrompt { return "O recado do agente passou de \(maxPrompt) caracteres." }
        if prompt.hasPrefix("-") { return "O recado do agente não pode começar com -." }
        if hasControl(prompt, allowing: ["\n", "\t"]) { return "O recado do agente tem um caractere de controle." }
        return nil
    }

    static func optionsProblem(_ options: [String]) -> String? {
        for option in options {
            if forbiddenOptions.contains(option) || forbiddenOptions.contains(where: { option.hasPrefix($0 + "=") }) {
                return "A opção \(option) é da Bridge, não do preset."
            }
            if option.count > maxOption || hasControl(option, allowing: ["\n", "\t"]) {
                return "Uma opção do preset é longa demais ou tem caractere de controle."
            }
        }
        return nil
    }

    static func hasControl(_ text: String, allowing allowed: Set<Character>) -> Bool {
        text.contains { character in
            !allowed.contains(character) && character.unicodeScalars.contains { $0.properties.generalCategory == .control }
        }
    }

    static func isValidShortID(_ id: String) -> Bool {
        guard let first = id.first, first.isASCII, first.isLetter || first.isNumber, id.count <= 64 else { return false }
        return id.allSatisfy { $0.isASCII && ($0.isLetter || $0.isNumber || "._-".contains($0)) }
    }

    static func isValidSessionID(_ id: String) -> Bool {
        WindowsBridge.isValidSessionID(id)
    }
}
