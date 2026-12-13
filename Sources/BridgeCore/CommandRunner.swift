import Foundation
import Synchronization

/// What a finished command left behind.
public struct CommandResult: Sendable, Equatable {
    public var exitCode: Int32
    public var stdout: String
    public var stderr: String
    /// True when the runner killed the command because it ran past its timeout.
    public var timedOut: Bool

    public init(exitCode: Int32, stdout: String = "", stderr: String = "", timedOut: Bool = false) {
        self.exitCode = exitCode
        self.stdout = stdout
        self.stderr = stderr
        self.timedOut = timedOut
    }

    public var succeeded: Bool { exitCode == 0 && !timedOut }
}

/// Runs a program and waits for it. The real one spawns a process; tests use a fake.
public protocol CommandRunner: Sendable {
    /// Cancelling the calling task kills the command. `onLine` gets each line of stdout and stderr
    /// as it arrives, for showing progress; the full text still comes back in the result.
    /// `stdin` is written to the command and then closed; nil means stdin is closed from the start.
    /// What goes there never shows in `ps`, unlike the arguments.
    func run(
        _ executable: String, _ arguments: [String], stdin: Data?, timeout: Duration,
        onLine: (@Sendable (String) -> Void)?
    ) async -> CommandResult
}

extension CommandRunner {
    public func run(_ executable: String, _ arguments: [String], timeout: Duration) async -> CommandResult {
        await run(executable, arguments, stdin: nil, timeout: timeout, onLine: nil)
    }

    public func run(
        _ executable: String, _ arguments: [String], timeout: Duration, onLine: (@Sendable (String) -> Void)?
    ) async -> CommandResult {
        await run(executable, arguments, stdin: nil, timeout: timeout, onLine: onLine)
    }
}

/// Spawns a real process and kills it after `timeout` or when the task is cancelled.
public struct ProcessRunner: CommandRunner {
    public init() {}

    public func run(
        _ executable: String, _ arguments: [String], stdin: Data?, timeout: Duration,
        onLine: (@Sendable (String) -> Void)?
    ) async -> CommandResult {
        let box = ProcessBox(executable: executable, arguments: arguments, stdin: stdin)
        return await withTaskCancellationHandler {
            await withCheckedContinuation { continuation in
                DispatchQueue.global(qos: .userInitiated).async {
                    continuation.resume(returning: box.runBlocking(timeout: timeout, onLine: onLine))
                }
            }
        } onCancel: {
            box.kill()
        }
    }
}

/// Owns one Process. Process isn't Sendable, so every touch from another thread goes through the lock.
private final class ProcessBox: Sendable {
    private let executable: String
    private let arguments: [String]
    private let input: Data?
    private let state = Mutex<(pid: pid_t, killed: Bool, timedOut: Bool, exited: Bool)>((0, false, false, false))

    init(executable: String, arguments: [String], stdin: Data? = nil) {
        self.executable = executable
        self.arguments = arguments
        self.input = stdin
    }

    func kill() {
        state.withLock { s in
            s.killed = true
            if s.pid > 0, !s.exited { Darwin.kill(s.pid, SIGTERM) }
        }
    }

    func runBlocking(timeout: Duration, onLine: (@Sendable (String) -> Void)?) -> CommandResult {
        let process = Process()
        process.executableURL = URL(fileURLWithPath: executable)
        process.arguments = arguments
        let out = Pipe()
        let err = Pipe()
        process.standardOutput = out
        process.standardError = err
        let inPipe = input.map { _ in Pipe() }
        process.standardInput = inPipe ?? FileHandle.nullDevice

        let launchError: (any Error)? = state.withLock { s in
            if s.killed { return CancellationError() }
            do { try process.run() } catch { return error }
            s.pid = process.processIdentifier
            return nil
        }
        if let launchError {
            let name = process.executableURL?.path ?? "?"
            return CommandResult(exitCode: -1, stderr: "não consegui rodar \(name): \(launchError.localizedDescription)")
        }
        if let inPipe, let input {
            // On its own thread: a command that doesn't read stdin mustn't block the output readers.
            DispatchQueue.global().async { Self.feed(input, to: inPipe.fileHandleForWriting) }
        }

        let killer = DispatchWorkItem { [self] in
            state.withLock { s in
                if s.pid > 0, !s.exited {
                    s.timedOut = true
                    Darwin.kill(s.pid, SIGTERM)
                }
            }
        }
        DispatchQueue.global().asyncAfter(deadline: .now() + timeout.seconds, execute: killer)

        // Read both pipes at the same time, so a full stderr buffer can't block stdout.
        let errData = Mutex(Data())
        let group = DispatchGroup()
        group.enter()
        DispatchQueue.global().async {
            let data = Self.drain(err.fileHandleForReading, onLine: onLine)
            errData.withLock { $0 = data }
            group.leave()
        }
        let outData = Self.drain(out.fileHandleForReading, onLine: onLine)
        group.wait()
        process.waitUntilExit()
        state.withLock { $0.exited = true }
        killer.cancel()

        return CommandResult(
            exitCode: process.terminationStatus,
            stdout: String(decoding: outData, as: UTF8.self),
            stderr: errData.withLock { String(decoding: $0, as: UTF8.self) },
            timedOut: state.withLock { $0.timedOut }
        )
    }
}

extension ProcessBox {
    /// Writes everything, then closes. If the command exits without reading, the write gets EPIPE
    /// instead of a SIGPIPE that would kill the whole app (F_SETNOSIGPIPE, macOS).
    static func feed(_ data: Data, to handle: FileHandle) {
        let fd = handle.fileDescriptor
        _ = fcntl(fd, F_SETNOSIGPIPE, 1)
        data.withUnsafeBytes { (raw: UnsafeRawBufferPointer) in
            guard var p = raw.baseAddress else { return }
            var left = raw.count
            while left > 0 {
                let n = write(fd, p, left)
                if n < 0 {
                    if errno == EINTR { continue }
                    return
                }
                p += n
                left -= n
            }
        }
        try? handle.close()
    }

    /// Reads until EOF, handing each finished line to `onLine` as soon as it arrives.
    static func drain(_ handle: FileHandle, onLine: (@Sendable (String) -> Void)?) -> Data {
        guard let onLine else { return handle.readDataToEndOfFile() }
        var all = Data()
        var pending = Data()
        while true {
            let chunk = handle.availableData  // blocks until data or EOF
            if chunk.isEmpty { break }
            all.append(chunk)
            pending.append(chunk)
            while let nl = pending.firstIndex(of: UInt8(ascii: "\n")) {
                onLine(cleanLine(pending[pending.startIndex..<nl]))
                pending.removeSubrange(pending.startIndex...nl)
            }
        }
        if !pending.isEmpty { onLine(cleanLine(pending[...])) }
        return all
    }

    private static func cleanLine(_ bytes: Data.SubSequence) -> String {
        var line = String(decoding: bytes, as: UTF8.self)
        if line.hasSuffix("\r") { line.removeLast() }
        return line
    }
}

extension Duration {
    /// The duration as seconds, for Dispatch and for printing.
    public var seconds: Double {
        let (s, attos) = components
        return Double(s) + Double(attos) / 1e18
    }
}
