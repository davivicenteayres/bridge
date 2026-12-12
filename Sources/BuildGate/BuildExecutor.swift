import BuildGateCore
import Foundation

public struct BuildOutcome: Sendable, Equatable {
    public var exitCode: Int32
    public var timedOut: Bool
    public var duration: Duration
    /// The whole log, as far as it was kept.
    public var log: String

    public init(exitCode: Int32, timedOut: Bool = false, duration: Duration, log: String) {
        self.exitCode = exitCode
        self.timedOut = timedOut
        self.duration = duration
        self.log = log
    }

    public var passed: Bool { exitCode == 0 && !timedOut }
}

/// Runs an approved job somewhere else than the owner's user.
public protocol BuildExecuting: Sendable {
    func run(_ job: BuildJob, timeout: Duration, onLine: (@Sendable (String) -> Void)?) async -> BuildOutcome
}

/// `sudo -n -u kiwibuild /usr/local/libexec/kiwibridge/kb-run-build`, no arguments, the job on stdin.
/// The sudo rule allows exactly that and nothing else.
public struct SudoBuildExecutor: BuildExecuting {
    public var sudo = "/usr/bin/sudo"
    public var user = "kiwibuild"
    public var runner = "/usr/local/libexec/kiwibridge/kb-run-build"
    let subprocess: any Subprocess

    public init(subprocess: any Subprocess = SpawnSubprocess()) { self.subprocess = subprocess }

    public var arguments: [String] { ["-n", "-u", user, runner] }

    public func run(_ job: BuildJob, timeout: Duration, onLine: (@Sendable (String) -> Void)?) async -> BuildOutcome {
        let clock = ContinuousClock()
        let start = clock.now
        let stdin = (try? JSONEncoder().encode(job)) ?? Data()
        // The runner has its own limit for the command; this one covers the clone too.
        let result = await subprocess.run(
            ProcessSpec(sudo, arguments, environment: ["PATH": "/usr/bin:/bin"], stdin: stdin, timeout: timeout + .seconds(300)),
            onLine: onLine)
        var log = result.stdout
        if !result.stderr.isEmpty { log += (log.isEmpty ? "" : "\n") + result.stderr }
        if let error = result.launchError { log += (log.isEmpty ? "" : "\n") + error }
        return BuildOutcome(exitCode: result.launchError == nil ? result.exitCode : -1, timedOut: result.timedOut, duration: clock.now - start, log: log)
    }
}

extension Duration {
    var seconds: Double {
        let (s, attos) = components
        return Double(s) + Double(attos) / 1e18
    }
}
