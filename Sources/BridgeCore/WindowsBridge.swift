import Foundation

public struct BridgeConfig: Sendable {
    public var windowsHost = "windows"
    public var sshPath = "/usr/bin/ssh"
    public var scpPath = "/usr/bin/scp"
    public var connectTimeoutSeconds = 4
    public var commandTimeout: Duration = .milliseconds(4500)
    public var historyStore: GameHistoryStore?
    public var parkedStore: WindowsParkedStore?
    public var turnWaitTimeout: Duration = .seconds(180)
    public var turnPollInterval: Duration = .seconds(5)
    public var rexPath: String? = BridgeConfig.findRex()

    public init() {}

    public static func live() -> BridgeConfig {
        var config = BridgeConfig()
        config.parkedStore = WindowsParkedStore()
        config.historyStore = GameHistoryStore()
        return config
    }

    public static func findRex() -> String? {
        let home = FileManager.default.homeDirectoryForCurrentUser.path
        let candidates = [
            "\(home)/Library/Application Support/com.superlogical.rex/RexServer/Versions/Current/Rex Server.app/Contents/MacOS/rex",
            "/opt/homebrew/bin/rex",
            "/usr/local/bin/rex",
            "\(home)/.local/bin/rex",
        ]
        return candidates.first { FileManager.default.isExecutableFile(atPath: $0) }
    }
}

public struct WindowsBridge: Sendable {
    public let config: BridgeConfig
    let runner: any CommandRunner

    public init(config: BridgeConfig = BridgeConfig(), runner: any CommandRunner = ProcessRunner()) {
        self.config = config
        self.runner = runner
    }

    static let sshConnectionFailed: Int32 = 255

    static let statusScript = #"""
        $os = Get-CimInstance Win32_OperatingSystem
        "free_kb=" + $os.FreePhysicalMemory
        "total_kb=" + $os.TotalVisibleMemorySize
        """#

    func sshArguments(_ host: String, _ command: String) -> [String] {
        ["-o", "BatchMode=yes", "-o", "ConnectTimeout=\(config.connectTimeoutSeconds)", host, command]
    }

    func ssh(
        _ host: String, _ command: String, stdin: Data? = nil, timeout: Duration? = nil,
        onLine: (@Sendable (String) -> Void)? = nil
    ) async -> CommandResult {
        await runner.run(
            config.sshPath, sshArguments(host, command), stdin: stdin, timeout: timeout ?? config.commandTimeout, onLine: onLine)
    }

    public func status() async -> BridgeStatus {
        let clock = ContinuousClock()
        let start = clock.now
        let checkedAt = Date()

        let windows = await ssh(config.windowsHost, PowerShell.commandLine(Self.statusScript))
        var status = Self.parseWindows(windows)
        if status.windows == .reachable, let store = config.parkedStore { status.parked = store.exists }
        status.checkedAt = checkedAt
        status.elapsedSeconds = (clock.now - start).seconds
        return status
    }

    public func updates(every interval: Duration = .seconds(10)) -> AsyncStream<BridgeStatus> {
        AsyncStream { continuation in
            let task = Task {
                while !Task.isCancelled {
                    continuation.yield(await status())
                    try? await Task.sleep(for: interval)
                }
                continuation.finish()
            }
            continuation.onTermination = { _ in task.cancel() }
        }
    }

    static func parseWindows(_ result: CommandResult) -> BridgeStatus {
        if result.timedOut || result.exitCode == sshConnectionFailed {
            var problem = "Não alcancei o Windows. Ele está ligado e na mesma rede de casa?"
            if let detail = firstLine(result.stderr) { problem += " (\(detail))" } else if result.timedOut { problem += " (sem resposta em tempo)" }
            return BridgeStatus(windows: .unreachable, problems: [problem])
        }

        var status = BridgeStatus(windows: .reachable)
        let values = PowerShell.keyValues(result.stdout)

        if result.exitCode != 0 {
            var problem = "O PowerShell do Windows saiu com erro \(result.exitCode)"
            if let detail = firstLine(result.stderr) { problem += ": \(detail)" }
            status.problems.append(problem)
        }

        if let free = values["free_kb"].flatMap(UInt64.init), let total = values["total_kb"].flatMap(UInt64.init),
            total >= free
        {
            status.windowsMemory = Memory(usedBytes: (total - free) * 1024, totalBytes: total * 1024)
        }
        return status
    }

    static func firstLine(_ text: String) -> String? {
        text.split(whereSeparator: \.isNewline)
            .map { $0.trimmingCharacters(in: .whitespaces) }
            .first { !$0.isEmpty }
    }
}
