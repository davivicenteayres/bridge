import Foundation
import Synchronization

public enum EloLineEvent: Sendable, Equatable {
    case line(String)
    case tooLong
}

public protocol EloPipe: Sendable {
    var incoming: AsyncStream<EloLineEvent> { get }
    func send(_ line: String)
    func close()
}

public protocol EloTransport: Sendable {
    func connect() async -> (any EloPipe)?
}

public struct EloLineReader: Sendable {
    public let limit: Int
    private var pending = Data()
    private var discarding = false

    public init(limit: Int = Elo.maxLineBytes) {
        self.limit = limit
    }

    public mutating func feed(_ chunk: Data) -> [EloLineEvent] {
        var events: [EloLineEvent] = []
        for byte in chunk {
            if byte == UInt8(ascii: "\n") {
                if discarding {
                    discarding = false
                } else {
                    var line = pending
                    if line.last == UInt8(ascii: "\r") { line.removeLast() }
                    events.append(.line(String(decoding: line, as: UTF8.self)))
                }
                pending.removeAll(keepingCapacity: true)
                continue
            }
            guard !discarding else { continue }
            pending.append(byte)
            if pending.count > limit {
                pending.removeAll()
                discarding = true
                events.append(.tooLong)
            }
        }
        return events
    }
}

public enum EloRelay {
    public static let pipeName = "kiwibridge-elo"

    public static let script = #"""
        $ErrorActionPreference = 'Stop'
        $me = [Security.Principal.WindowsIdentity]::GetCurrent().User
        $in = [Console]::OpenStandardInput()
        $out = [Console]::OpenStandardOutput()
        while ($true) {
          $pipe = New-Object System.IO.Pipes.NamedPipeClientStream('.', 'kiwibridge-elo', [System.IO.Pipes.PipeDirection]::InOut, [System.IO.Pipes.PipeOptions]::Asynchronous)
          try { $pipe.Connect(5000) } catch { $pipe.Dispose(); continue }
          $owner = $pipe.GetAccessControl().GetOwner([Security.Principal.SecurityIdentifier])
          if ($owner -eq $me) { break }
          $pipe.Dispose()
          Start-Sleep -Seconds 5
        }
        $up = $in.CopyToAsync($pipe)
        $down = $pipe.CopyToAsync($out)
        [void][Threading.Tasks.Task]::WaitAny(@($up, $down))
        $pipe.Dispose()
        """#

    public static func sshArguments(_ config: BridgeConfig) -> [String] {
        [
            "-T", "-o", "BatchMode=yes", "-o", "ConnectTimeout=\(config.connectTimeoutSeconds)",
            "-o", "ServerAliveInterval=15", "-o", "ServerAliveCountMax=3",
            config.windowsHost, PowerShell.commandLine(script),
        ]
    }
}

public struct ProcessEloTransport: EloTransport {
    let executable: String
    let arguments: [String]

    public init(executable: String, arguments: [String]) {
        self.executable = executable
        self.arguments = arguments
    }

    public static func ssh(_ config: BridgeConfig = BridgeConfig()) -> ProcessEloTransport {
        ProcessEloTransport(executable: config.sshPath, arguments: EloRelay.sshArguments(config))
    }

    public func connect() async -> (any EloPipe)? {
        ProcessEloPipe.start(executable, arguments)
    }
}

final class ProcessEloPipe: EloPipe {
    let incoming: AsyncStream<EloLineEvent>
    private let input: FileHandle
    private let writes = DispatchQueue(label: "com.kiwiinit.kiwibridge.elo.write")
    private let onQueue: Mutex<(process: Process, inputClosed: Bool)>
    private let closing = Mutex(false)

    private init(incoming: AsyncStream<EloLineEvent>, input: FileHandle, process: sending Process) {
        self.incoming = incoming
        self.input = input
        onQueue = Mutex((process, false))
    }

    static func start(_ executable: String, _ arguments: [String]) -> ProcessEloPipe? {
        let process = Process()
        process.executableURL = URL(fileURLWithPath: executable)
        process.arguments = arguments
        let out = Pipe()
        let inPipe = Pipe()
        process.standardOutput = out
        process.standardError = FileHandle.nullDevice
        process.standardInput = inPipe
        let (stream, continuation) = AsyncStream.makeStream(of: EloLineEvent.self)
        let reader = Mutex(EloLineReader())
        out.fileHandleForReading.readabilityHandler = { handle in
            let chunk = handle.availableData
            guard !chunk.isEmpty else {
                handle.readabilityHandler = nil
                continuation.finish()
                return
            }
            for event in reader.withLock({ $0.feed(chunk) }) {
                continuation.yield(event)
                if event == .tooLong {
                    handle.readabilityHandler = nil
                    continuation.finish()
                    return
                }
            }
        }
        do {
            try process.run()
        } catch {
            // ssh didn't even start: the link treats it like a refused connection and tries again later.
            out.fileHandleForReading.readabilityHandler = nil
            continuation.finish()
            return nil
        }
        _ = fcntl(inPipe.fileHandleForWriting.fileDescriptor, F_SETNOSIGPIPE, 1)
        let pipe = ProcessEloPipe(incoming: stream, input: inPipe.fileHandleForWriting, process: process)
        continuation.onTermination = { _ in pipe.close() }
        return pipe
    }

    func send(_ line: String) {
        let data = Data((line + "\n").utf8)
        writes.async { [self] in
            onQueue.withLock { s in
                guard !s.inputClosed else { return }
                Self.writeAll(data, to: input.fileDescriptor)
            }
        }
    }

    func close() {
        let first = closing.withLock { closing in
            guard !closing else { return false }
            closing = true
            return true
        }
        guard first else { return }
        writes.async { [self] in
            onQueue.withLock { s in
                s.inputClosed = true
                try? input.close()
            }
        }
        writes.asyncAfter(deadline: .now() + Self.exitGrace) { [self] in
            onQueue.withLock { s in
                if s.process.isRunning { s.process.terminate() }
            }
        }
    }

    static let exitGrace: TimeInterval = 3

    static func writeAll(_ data: Data, to fd: Int32) {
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
    }
}

public actor EloLink {
    public enum State: Sendable, Equatable {
        case off
        case connecting
        case waitingForWindows
        case linked(windowsBridge: String)
        case retrying(after: Duration)
    }

    public static let maxQueue = 8
    public static let firstDelay: Duration = .seconds(2)
    public static let maxDelay: Duration = .seconds(60)

    let transport: any EloTransport
    let conversation: @Sendable () -> EloConversation
    let pause: @Sendable (Duration) async -> Void
    let onState: @Sendable (State) -> Void
    public private(set) var state: State = .off

    public init(
        transport: any EloTransport, conversation: @escaping @Sendable () -> EloConversation,
        pause: @escaping @Sendable (Duration) async -> Void = { try? await Task.sleep(for: $0) },
        onState: @escaping @Sendable (State) -> Void = { _ in }
    ) {
        self.transport = transport
        self.conversation = conversation
        self.pause = pause
        self.onState = onState
    }

    public func run() async {
        var delay = Self.firstDelay
        while !Task.isCancelled {
            set(.connecting)
            if let pipe = await transport.connect() {
                set(.waitingForWindows)
                BridgeLog.write(.info, .elo, "elo: ssh aberto, esperando a Bridge do Windows")
                if await serve(pipe) { delay = Self.firstDelay }
                pipe.close()
                BridgeLog.write(.info, .elo, "elo: a conexão caiu")
            } else {
                BridgeLog.write(.error, .elo, "elo: o ssh não abriu")
            }
            guard !Task.isCancelled else { break }
            set(.retrying(after: delay))
            await pause(delay)
            delay = min(delay * 2, Self.maxDelay)
        }
        set(.off)
    }

    func serve(_ pipe: any EloPipe) async -> Bool {
        let talk = conversation()
        let pending = Mutex(0)
        let (work, queue) = AsyncStream.makeStream(of: String.self)
        pipe.send(talk.opening())
        let worker = Task {
            var greeted = false
            for await line in work {
                let reply = await talk.receive(line, emit: { pipe.send($0) })
                for out in reply.lines { pipe.send(out) }
                pending.withLock { $0 -= 1 }
                if !greeted, let bridge = await talk.windowsBridge {
                    greeted = true
                    self.set(.linked(windowsBridge: bridge))
                    BridgeLog.write(.info, .elo, "elo: ligado à Bridge do Windows \(bridge)")
                }
                if reply.close {
                    pipe.close()
                    break
                }
            }
            return greeted
        }
        for await event in pipe.incoming {
            switch event {
            case .tooLong:
                BridgeLog.write(.error, .elo, "elo: linha maior que 64 KiB, conexão fechada")
                pipe.send(EloOut.line(EloOut.Bye(reason: "too_long")))
                pipe.close()
            case .line(let line):
                let full = pending.withLock { count in
                    guard count < Self.maxQueue else { return true }
                    count += 1
                    return false
                }
                guard full else {
                    queue.yield(line)
                    continue
                }
                pipe.send(EloOut.failure(Self.requestID(line), .busyNow))
            }
        }
        queue.finish()
        return await worker.value
    }

    static func requestID(_ line: String) -> String? {
        switch Elo.parse(line) {
        case .request(let request): request.id
        case .invalid(let id, _): id
        case .hello, .otherVersion: nil
        }
    }

    private func set(_ new: State) {
        state = new
        onState(new)
    }
}

extension Elo.Failure {
    static let busyNow = Elo.Failure(.busy, "O Mac já tem 8 pedidos na fila. Tente de novo daqui a pouco.")
}

public struct LiveEloMac: EloMac {
    public let bridgeVersion: String

    public init(bridgeVersion: String) {
        self.bridgeVersion = bridgeVersion
    }

    public func host() async -> MacHostState { MacHost.current() }
    public func sessions() async -> BackgroundSessionList { await BackgroundSessions(device: .mac).list() }
    public func seats() async -> ChannelSeats? { await LocalChannels().seats() }
    public func history() async -> GameHistory { GameHistory(sessions: GameHistoryStore().load()) }
}
