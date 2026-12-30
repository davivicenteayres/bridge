import Foundation

public enum MessageOutcome: Sendable, Equatable {
    case delivered
    case queued
    case queuedBehindPermission
    case needsAnswer
    case notDelivered(String)
    case unsure(String)

    static let toldOnTheMac = "o motivo está na Bridge do Mac: tenta por lá."

    var delivery: (kind: String, why: String?) {
        switch self {
        case .delivered: ("delivered", nil)
        case .queued, .queuedBehindPermission: ("queued", nil)
        case .needsAnswer: ("needsAnswer", nil)
        case .notDelivered(let why): ("notDelivered", AgentMessage.plainReasons.contains(why) ? why : Self.toldOnTheMac)
        case .unsure(let why): ("unsure", AgentMessage.plainReasons.contains(why) ? why : "a resposta do Claude Code não foi clara.")
        }
    }
}

public enum AgentMessage {
    static let maxWindowsCommand = 30000
    static let seconds = 20
    static let timeout: Duration = .seconds(40)
    static let shellPath = "/bin/zsh"
    static let noTerminalCode: Int32 = 5
    static let tooLongCode: Int32 = 4
    static let asCommand = "o Claude Code leria essa mensagem como um comando."
    static let claudeRefused = "o Claude Code recusou a mensagem."
    static let noConversation = "o Claude Code não achou mais essa conversa."
    static let noTerminal = "não consegui abrir o terminal invisível."
    static let notConfirmed = "o Claude Code não confirmou."
    static let agentGone = "não achei mais esse agente."
    static let inTerminal = "esse agente está aberto num terminal."
    static let timedOut = "o Claude Code passou do tempo."
    static let whoWoke = "o Claude Code não disse qual agente acordou."
    static let copyStopped = "o Claude Code abriu uma cópia do agente em vez de acordar ele. Parei a cópia."
    static let plainReasons: Set<String> = [
        asCommand, claudeRefused, noConversation, noTerminal, notConfirmed, agentGone, inTerminal, timedOut, whoWoke, copyStopped,
    ]

    static let script = #"""
        limit=$1
        agent=$2
        [[ $limit == <-> ]] || exit 2
        zmodload zsh/zpty || exit 5
        args=()
        while IFS= read -r -d '' part; do args+=("$part"); done
        (( ${#args} )) || exit 2
        trap 'zpty -d m 2>/dev/null' EXIT
        trap 'exit 7' TERM INT HUP
        zpty -b m "stty rows 40 cols 200; exec ${(j: :)${(@qq)args}}" || exit 5
        out=
        drain() {
          local chunk
          while zpty -r -t m chunk 2>/dev/null; do
            out+=$chunk
            print -rn -- "$chunk"
          done
        }
        for (( n = 0; n < limit * 20; n++ )); do
          drain
          [[ $out == *"Sent your prompt"*"($agent)"* ]] && exit 0
          if ! zpty -t m 2>/dev/null; then
            drain
            exit 0
          fi
          /bin/sleep 0.05
        done
        exit 4
        """#

    static func shortID(_ sessionID: String) -> String { String(sessionID.prefix(8)).lowercased() }

    static func arguments(to sessionID: String, seconds: Int = seconds) -> [String] {
        ["-f", "-c", script, "kb-message", String(seconds), shortID(sessionID)]
    }

    static func input(_ command: [String]) -> Data {
        Data(command.flatMap { Array($0.utf8) + [0] })
    }

    static func macCommand(_ arguments: [String], folder: String, claudePath: String) -> [String] {
        ["/bin/zsh", "-l", "-c", BackgroundSessions.macScript, "kb-claude", folder, claudePath] + arguments.map(BackgroundSessions.macWord)
    }

    static let windowsScript = #"""
        $ErrorActionPreference = 'Stop'
        $packed = New-Object IO.MemoryStream(,[Convert]::FromBase64String('JOB'))
        $plain = New-Object IO.StreamReader((New-Object IO.Compression.DeflateStream($packed, [IO.Compression.CompressionMode]::Decompress)), [Text.Encoding]::UTF8)
        $job = $plain.ReadToEnd() | ConvertFrom-Json
        $exe = Get-Command claude.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Path
        if (-not $exe) { $exe = Join-Path $env:USERPROFILE '.local\bin\claude.exe' }
        $psi = New-Object System.Diagnostics.ProcessStartInfo
        $psi.FileName = $exe
        $psi.Arguments = $job.cmdline
        $psi.WorkingDirectory = $job.dir
        $psi.UseShellExecute = $false
        $p = [System.Diagnostics.Process]::Start($psi)
        $p.WaitForExit()
        exit $p.ExitCode
        """#

    static func windowsCommand(_ arguments: [String], folder: String, bridge: BridgeConfig) -> [String]? {
        struct Job: Encodable {
            var cmdline: String
            var dir: String
        }
        guard let json = try? JSONEncoder().encode(Job(cmdline: BackgroundSessions.windowsCommandLine(arguments), dir: folder)),
            let packed = try? (json as NSData).compressed(using: .zlib)
        else { return nil }
        let script = windowsScript.replacingOccurrences(of: "JOB", with: (packed as Data).base64EncodedString())
        let command = "powershell -NoProfile -EncodedCommand \(PowerShell.encode(script))"
        guard command.utf16.count <= maxWindowsCommand else { return nil }
        return [
            bridge.sshPath, "-tt", "-o", "BatchMode=yes", "-o", "ConnectTimeout=\(bridge.connectTimeoutSeconds)", bridge.windowsHost, command,
        ]
    }

    static func plain(_ screen: String) -> String {
        screen
            .replacingOccurrences(of: "\u{1B}\\[[0-9]*C", with: " ", options: .regularExpression)
            .replacingOccurrences(of: "\u{1B}\\][^\u{07}\u{1B}]*(\u{07}|\u{1B}\\\\)", with: "", options: .regularExpression)
            .replacingOccurrences(of: "\u{1B}\\[[0-9;?<>=]*[a-zA-Z]", with: "", options: .regularExpression)
            .replacingOccurrences(of: "\u{1B}[()][A-Z0-9]|\u{1B}[=>78]", with: "", options: .regularExpression)
            .split { $0.isWhitespace || $0.unicodeScalars.allSatisfy { $0.properties.generalCategory == .control } }
            .joined(separator: " ")
    }

    static func outcome(_ result: CommandResult, of sessionID: String, busy: Bool) -> MessageOutcome {
        let said = plain(result.stdout)
        if said.contains("Sent your prompt to the background session (\(shortID(sessionID)))") { return busy ? .queued : .delivered }
        if said.contains("prompt was not sent to it") {
            if said.contains("waiting on your answer") { return .needsAnswer }
            if said.contains("would run as a command") { return .notDelivered(asCommand) }
            return .notDelivered(claudeRefused)
        }
        if said.contains("No conversation found") { return .notDelivered(noConversation) }
        if result.exitCode == noTerminalCode { return .notDelivered(noTerminal) }
        if result.exitCode == WindowsBridge.sshConnectionFailed { return .unsure("a conexão com o Windows caiu.") }
        return .unsure(notConfirmed)
    }
}

actor MessageTurns {
    static let shared = MessageTurns()

    private var last: [String: (number: Int, task: Task<MessageOutcome, Never>)] = [:]
    private var count = 0

    func run(_ key: String, _ send: @escaping @Sendable () async -> MessageOutcome) async -> MessageOutcome {
        let before = last[key]?.task
        count += 1
        let number = count
        let task = Task {
            _ = await before?.value
            return await send()
        }
        last[key] = (number, task)
        let outcome = await task.value
        if last[key]?.number == number { last[key] = nil }
        return outcome
    }
}

extension BackgroundSessions {
    public func send(_ text: String, to sessionID: String) async -> MessageOutcome {
        guard Self.isValidSessionID(sessionID) else { return .notDelivered("agente inválido.") }
        if let problem = Elo.messageProblem(text) { return .notDelivered(problem) }
        return await MessageTurns.shared.run("\(device.rawValue) \(sessionID.lowercased())") {
            await BridgeLog.$hidesOutput.withValue(true) { await sendNow(text, to: sessionID) }
        }
    }

    private func sendNow(_ text: String, to sessionID: String) async -> MessageOutcome {
        let listed = await list()
        if let problem = listed.problem { return .notDelivered(problem) }
        guard let session = listed.sessions.first(where: { $0.sessionID?.lowercased() == sessionID.lowercased() }) else {
            return .notDelivered(AgentMessage.agentGone)
        }
        guard session.kind == .background else { return .notDelivered(AgentMessage.inTerminal) }
        if let problem = folderProblem(session.cwd) { return .notDelivered(problem) }
        return session.isAlive ? await type(text, to: sessionID, in: session) : await wake(sessionID, with: text, in: session.cwd)
    }

    private func type(_ text: String, to sessionID: String, in session: BackgroundSession) async -> MessageOutcome {
        let arguments = ["--resume", sessionID, "--", text]
        let command: [String]
        switch device {
        case .mac:
            command = AgentMessage.macCommand(arguments, folder: session.cwd, claudePath: config.macClaudePath)
        case .windows:
            guard let built = AgentMessage.windowsCommand(arguments, folder: session.cwd, bridge: bridge.config) else {
                return .notDelivered("a mensagem ficou grande demais pro Windows.")
            }
            command = built
        }
        let result = await BridgeLog.doing(.sessoes, "claude --resume \(sessionID) ‹mensagem› no \(device.label)") {
            await bridge.runner.run(
                AgentMessage.shellPath, AgentMessage.arguments(to: sessionID), stdin: AgentMessage.input(command), timeout: AgentMessage.timeout, onLine: nil)
        }
        let outcome = AgentMessage.outcome(result, of: sessionID, busy: session.status != .idle)
        return outcome == .queued && session.asksPermission ? .queuedBehindPermission : outcome
    }

    private func wake(_ sessionID: String, with text: String, in folder: String) async -> MessageOutcome {
        let arguments = ["--resume", sessionID, "--bg", "--", text]
        if device == .windows, Self.windowsCommandLine(arguments).utf16.count > Self.maxWindowsCommandLine {
            return .notDelivered("a mensagem ficou grande demais pro Windows.")
        }
        let result = await claude(arguments, in: folder, timeout: config.startTimeout)
        if result.timedOut { return .unsure(AgentMessage.timedOut) }
        if let error = Self.error(result, doing: "Acordar o agente", folder: folder) {
            return error == .unreachable ? .unsure(error.description) : .notDelivered("o Claude Code não acordou o agente (erro \(result.exitCode)).")
        }
        guard let started = Self.parseStarted(result.stdout) else { return .unsure(AgentMessage.whoWoke) }
        if sessionID.lowercased().hasPrefix(started.shortID.lowercased()) { return .delivered }
        if let error = await stop(started.shortID) {
            return .notDelivered("o Claude Code abriu uma cópia (\(started.shortID)), e ela não parou: \(error)")
        }
        return .notDelivered(AgentMessage.copyStopped)
    }
}
