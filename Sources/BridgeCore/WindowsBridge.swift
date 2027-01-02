import Foundation

public struct BridgeConfig: Sendable {
    public var windowsHost = "windows"
    public var road = HomeRoad()
    public var sshPath: String { road.isUsable ? HomeRoad.ssh : HomeRoad.nowhere }
    public var scpPath: String { road.isUsable ? HomeRoad.scp : HomeRoad.nowhere }
    public var connectTimeoutSeconds = 4
    public var beforeKnockingAgain: Duration = .milliseconds(500)
    public var commandTimeout: Duration = .milliseconds(4500)
    public var historyStore: GameHistoryStore?
    public var parkedStore: (any ParkedJournal)?
    public var turnWaitTimeout: Duration = .seconds(180)
    public var turnPollInterval: Duration = .seconds(5)
    public var waitClock: WaitClock = .real
    public var backWithin: Duration = .seconds(5)
    public var settlesWithin: Duration = .seconds(10)

    public init() {}

    public var turnWaitMinutes: Int { Int((turnWaitTimeout.seconds / 60).rounded()) }

    private static let home = HomeLookup(host: BridgeConfig().windowsHost) {
        HomeWindows.wasThere(keys: EloKeyStore().load(), kept: HomeRoad().kept)
    }

    public static func live() -> BridgeConfig {
        var config = BridgeConfig()
        config.road.leads = Self.home.leads
        config.historyStore = GameHistoryStore()
        config.parkedStore = WindowsParkedJournal(bridge: WindowsBridge(config: config), legacy: ParkedSessionsStore())
        return config
    }

    public func parkedOnWindows() async -> Result<[ParkedSession], ParkedSessionsError> {
        guard let parkedStore else { return .failure(.unreadable(WindowsParkedJournal.place)) }
        do throws(ParkedSessionsError) {
            return .success(try await parkedStore.load()?.sessions ?? [])
        } catch {
            return .failure(error)
        }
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
        guard config.road.isUsable else { return config.road.refusal }
        let words = sshArguments(host, command), limit = timeout ?? config.commandTimeout
        let first = await runner.run(config.sshPath, words, stdin: stdin, timeout: limit, onLine: onLine)
        guard Self.neverGotIn(first), !Task.isCancelled else { return first }
        try? await Task.sleep(for: config.beforeKnockingAgain)
        return await runner.run(config.sshPath, words, stdin: stdin, timeout: limit, onLine: onLine)
    }

    static func neverGotIn(_ r: CommandResult) -> Bool {
        r.exitCode == 255 && r.stdout.isEmpty && r.stderr.contains("kex_exchange_identification")
    }

    public func status() async -> BridgeStatus {
        let clock = ContinuousClock()
        let start = clock.now
        let checkedAt = Date()

        guard config.road.isUsable else {
            var closed = BridgeStatus(windows: .unreachable, problems: config.road.isOpen ? [] : [HomeRoad.closedLine])
            closed.checkedAt = checkedAt
            return closed
        }

        let windows = await BridgeLog.doing(.windows, "status do Windows") {
            await ssh(config.windowsHost, PowerShell.commandLine(Self.statusScript))
        }
        var status = Self.parseWindows(windows)
        if status.windows == .reachable, let store = config.parkedStore { status.parked = await store.presence() }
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
            var problem = Words.SessionErrorsOnMac.unreachable
            if let detail = firstLine(result.stderr) ?? (result.timedOut ? Words.SessionErrorsOnMac.inTime : nil) { problem += " (\(detail))" }
            return BridgeStatus(windows: .unreachable, problems: [problem])
        }

        var status = BridgeStatus(windows: .reachable)
        let values = PowerShell.keyValues(result.stdout)

        if result.exitCode != 0 {
            var problem = Words.SessionErrorsOnMac.powerShell(code: "\(result.exitCode)")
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
