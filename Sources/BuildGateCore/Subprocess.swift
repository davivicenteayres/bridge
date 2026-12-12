import Darwin
import Foundation
import Synchronization

/// What to run. Nothing goes through a shell.
public struct ProcessSpec: Sendable, Equatable {
    public var executable: String
    public var arguments: [String]
    /// `nil` inherits this process's environment.
    public var environment: [String: String]?
    public var currentDirectory: String?
    /// Written to the child's stdin, which is then closed. `nil` gives it an empty stdin.
    public var stdin: Data?
    public var timeout: Duration

    public init(
        _ executable: String, _ arguments: [String] = [], environment: [String: String]? = nil,
        currentDirectory: String? = nil, stdin: Data? = nil, timeout: Duration
    ) {
        self.executable = executable
        self.arguments = arguments
        self.environment = environment
        self.currentDirectory = currentDirectory
        self.stdin = stdin
        self.timeout = timeout
    }
}

public struct ProcessOutput: Sendable, Equatable {
    public var exitCode: Int32
    public var stdout: String
    public var stderr: String
    /// Killed because it ran past its timeout.
    public var timedOut: Bool
    /// Set when it couldn't even start.
    public var launchError: String?

    public init(exitCode: Int32, stdout: String = "", stderr: String = "", timedOut: Bool = false, launchError: String? = nil) {
        self.exitCode = exitCode
        self.stdout = stdout
        self.stderr = stderr
        self.timedOut = timedOut
        self.launchError = launchError
    }

    public var succeeded: Bool { exitCode == 0 && !timedOut && launchError == nil }
}

/// Runs programs. The real one spawns them; tests use a fake.
public protocol Subprocess: Sendable {
    /// `onLine` gets each line of stdout and stderr as it arrives. Cancelling the task kills the program.
    func run(_ spec: ProcessSpec, onLine: (@Sendable (String) -> Void)?) async -> ProcessOutput
}

extension Subprocess {
    public func run(_ spec: ProcessSpec) async -> ProcessOutput { await run(spec, onLine: nil) }
}

/// Spawns with `posix_spawn` in a process group of its own, so a timeout or a cancel kills
/// everything it started (`swift test` and `xcodebuild` start many children).
public struct SpawnSubprocess: Subprocess {
    /// Each stream keeps at most this many bytes, the last ones.
    public var maxOutputBytes: Int
    /// After SIGTERM, how long before SIGKILL.
    public var killGrace: Duration

    public init(maxOutputBytes: Int = 4 << 20, killGrace: Duration = .seconds(5)) {
        self.maxOutputBytes = maxOutputBytes
        self.killGrace = killGrace
    }

    public func run(_ spec: ProcessSpec, onLine: (@Sendable (String) -> Void)?) async -> ProcessOutput {
        let job = SpawnJob(spec: spec, maxOutputBytes: maxOutputBytes, killGrace: killGrace, onLine: onLine)
        return await withTaskCancellationHandler {
            await withCheckedContinuation { continuation in
                DispatchQueue.global(qos: .userInitiated).async {
                    continuation.resume(returning: job.runBlocking())
                }
            }
        } onCancel: {
            job.kill()
        }
    }
}

private final class SpawnJob: @unchecked Sendable {
    let spec: ProcessSpec
    let maxOutputBytes: Int
    let killGrace: Duration
    let onLine: (@Sendable (String) -> Void)?
    /// pid once spawned; `killed` when asked to stop before or after that.
    private let state = Mutex<(pid: pid_t, killed: Bool, timedOut: Bool)>((0, false, false))

    init(spec: ProcessSpec, maxOutputBytes: Int, killGrace: Duration, onLine: (@Sendable (String) -> Void)?) {
        self.spec = spec
        self.maxOutputBytes = maxOutputBytes
        self.killGrace = killGrace
        self.onLine = onLine
    }

    func kill() {
        let pid = state.withLock { s -> pid_t in
            s.killed = true
            return s.pid
        }
        if pid > 0 { terminateGroup(pid) }
    }

    private func terminateGroup(_ pid: pid_t) {
        Darwin.kill(-pid, SIGTERM)
        DispatchQueue.global().asyncAfter(deadline: .now() + killGrace.seconds) {
            Darwin.kill(-pid, SIGKILL)
        }
    }

    func runBlocking() -> ProcessOutput {
        var inPipe: [Int32] = [-1, -1], outPipe: [Int32] = [-1, -1], errPipe: [Int32] = [-1, -1]
        guard pipe(&inPipe) == 0, pipe(&outPipe) == 0, pipe(&errPipe) == 0 else {
            return ProcessOutput(exitCode: -1, launchError: "pipe: \(String(cString: strerror(errno)))")
        }
        // Our ends must not leak into other children spawned meanwhile.
        for fd in [inPipe[1], outPipe[0], errPipe[0]] { _ = fcntl(fd, F_SETFD, FD_CLOEXEC) }
        // A child that exits before reading stdin must not kill us with SIGPIPE.
        _ = fcntl(inPipe[1], F_SETNOSIGPIPE, 1)

        var actions: posix_spawn_file_actions_t?
        posix_spawn_file_actions_init(&actions)
        defer { posix_spawn_file_actions_destroy(&actions) }
        posix_spawn_file_actions_adddup2(&actions, inPipe[0], 0)
        posix_spawn_file_actions_adddup2(&actions, outPipe[1], 1)
        posix_spawn_file_actions_adddup2(&actions, errPipe[1], 2)
        if let dir = spec.currentDirectory {
            posix_spawn_file_actions_addchdir(&actions, dir)
        }

        var attr: posix_spawnattr_t?
        posix_spawnattr_init(&attr)
        defer { posix_spawnattr_destroy(&attr) }
        // Own process group, every other fd closed, default signal handlers.
        posix_spawnattr_setflags(&attr, Int16(POSIX_SPAWN_SETPGROUP | POSIX_SPAWN_CLOEXEC_DEFAULT | POSIX_SPAWN_SETSIGDEF | POSIX_SPAWN_SETSIGMASK))
        posix_spawnattr_setpgroup(&attr, 0)
        var allSignals = sigset_t()
        sigfillset(&allSignals)
        posix_spawnattr_setsigdefault(&attr, &allSignals)
        var noSignals = sigset_t()
        sigemptyset(&noSignals)
        posix_spawnattr_setsigmask(&attr, &noSignals)

        let argv = [spec.executable] + spec.arguments
        let env = (spec.environment ?? ProcessInfo.processInfo.environment).map { "\($0.key)=\($0.value)" }

        var pid: pid_t = 0
        let launch: Int32 = state.withLock { s in
            if s.killed { return ECANCELED }
            let rc = withCStrings(argv) { cArgv in
                withCStrings(env) { cEnv in
                    posix_spawn(&pid, spec.executable, &actions, &attr, cArgv, cEnv)
                }
            }
            if rc == 0 { s.pid = pid }
            return rc
        }
        close(inPipe[0]); close(outPipe[1]); close(errPipe[1])
        guard launch == 0 else {
            close(inPipe[1]); close(outPipe[0]); close(errPipe[0])
            return ProcessOutput(exitCode: -1, launchError: "não consegui rodar \(spec.executable): \(String(cString: strerror(launch)))")
        }

        let stdinWrite = inPipe[1], stdoutRead = outPipe[0], stderrRead = errPipe[0]
        let timer = DispatchWorkItem { [self] in
            state.withLock { $0.timedOut = true }
            terminateGroup(pid)
        }
        DispatchQueue.global().asyncAfter(deadline: .now() + spec.timeout.seconds, execute: timer)

        let group = DispatchGroup()
        let input = spec.stdin ?? Data()
        group.enter()
        DispatchQueue.global().async {
            writeAll(stdinWrite, input)
            close(stdinWrite)
            group.leave()
        }
        let errBuffer = Mutex(Data())
        group.enter()
        DispatchQueue.global().async { [self] in
            let data = drain(stderrRead)
            errBuffer.withLock { $0 = data }
            group.leave()
        }
        let outData = drain(stdoutRead)
        group.wait()
        close(stdoutRead); close(stderrRead)

        var status: Int32 = 0
        while waitpid(pid, &status, 0) == -1 && errno == EINTR {}
        timer.cancel()

        let exitCode: Int32
        if status & 0x7f == 0 {
            exitCode = (status >> 8) & 0xff  // exited
        } else {
            exitCode = 128 + (status & 0x7f)  // killed by a signal, as shells report it
        }
        return ProcessOutput(
            exitCode: exitCode,
            stdout: String(decoding: outData, as: UTF8.self),
            stderr: errBuffer.withLock { String(decoding: $0, as: UTF8.self) },
            timedOut: state.withLock { $0.timedOut })
    }

    /// Reads to EOF, keeping the last `maxOutputBytes`, handing each line to `onLine`.
    private func drain(_ fd: Int32) -> Data {
        var kept = Data()
        var pending = Data()
        var chunk = [UInt8](repeating: 0, count: 64 * 1024)
        while true {
            let n = chunk.withUnsafeMutableBytes { read(fd, $0.baseAddress, $0.count) }
            if n < 0 && errno == EINTR { continue }
            if n <= 0 { break }
            let bytes = chunk[0..<n]
            kept.append(contentsOf: bytes)
            if kept.count > maxOutputBytes { kept.removeFirst(kept.count - maxOutputBytes) }
            guard let onLine else { continue }
            pending.append(contentsOf: bytes)
            while let nl = pending.firstIndex(of: UInt8(ascii: "\n")) {
                onLine(Self.line(pending[pending.startIndex..<nl]))
                pending.removeSubrange(pending.startIndex...nl)
            }
            if pending.count > 64 * 1024 {  // a "line" that never ends
                onLine(Self.line(pending[...]))
                pending.removeAll()
            }
        }
        if let onLine, !pending.isEmpty { onLine(Self.line(pending[...])) }
        return kept
    }

    private static func line(_ bytes: Data.SubSequence) -> String {
        var line = String(decoding: bytes, as: UTF8.self)
        if line.hasSuffix("\r") { line.removeLast() }
        return line
    }
}

private func writeAll(_ fd: Int32, _ data: Data) {
    data.withUnsafeBytes { buffer in
        guard var pointer = buffer.baseAddress else { return }
        var left = buffer.count
        while left > 0 {
            let n = write(fd, pointer, left)
            if n < 0 && errno == EINTR { continue }
            if n <= 0 { return }  // the child closed its stdin
            pointer += n
            left -= n
        }
    }
}

/// A NULL-terminated `char *[]` for the duration of `body`.
private func withCStrings<R>(_ strings: [String], _ body: ([UnsafeMutablePointer<CChar>?]) -> R) -> R {
    var pointers: [UnsafeMutablePointer<CChar>?] = strings.map { strdup($0) }
    pointers.append(nil)
    defer { for p in pointers { free(p) } }
    return body(pointers)
}

extension Duration {
    var seconds: Double {
        let (s, attos) = components
        return Double(s) + Double(attos) / 1e18
    }
}
