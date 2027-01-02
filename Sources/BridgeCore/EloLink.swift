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
        $out = [Console]::OpenStandardOutput()
        while ($true) {
          $pipe = New-Object System.IO.Pipes.NamedPipeClientStream('.', 'kiwibridge-elo', [System.IO.Pipes.PipeDirection]::InOut, [System.IO.Pipes.PipeOptions]::Asynchronous)
          try { $pipe.Connect(5000) } catch { $pipe.Dispose(); continue }
          $owner = $pipe.GetAccessControl().GetOwner([Security.Principal.SecurityIdentifier])
          if ($owner -eq $me) { break }
          $pipe.Dispose()
          Start-Sleep -Seconds 5
        }
        $down = [PowerShell]::Create()
        $null = $down.AddScript('param($pipe, $out) $buf = New-Object byte[] 65536; try { while (($n = $pipe.Read($buf, 0, $buf.Length)) -gt 0) { $out.Write($buf, 0, $n); $out.Flush() } } finally { [Environment]::Exit(0) }').AddArgument($pipe).AddArgument($out)
        $null = $down.BeginInvoke()
        try { foreach ($line in $input) { $b = [Text.Encoding]::ASCII.GetBytes($line + "`n"); $pipe.Write($b, 0, $b.Length); $pipe.Flush() } } finally { $pipe.Dispose() }
        [Environment]::Exit(0)
        """#

    public static func asciiOnly(_ line: String) -> String {
        var out = String.UnicodeScalarView()
        for unit in line.utf16 {
            if unit < 0x80, let scalar = Unicode.Scalar(unit) {
                out.append(scalar)
            } else {
                out.append(contentsOf: "\\u".unicodeScalars)
                out.append(contentsOf: String(unit, radix: 16).leftPadded(to: 4).unicodeScalars)
            }
        }
        return String(out)
    }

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
    var road: HomeRoad?

    public init(executable: String, arguments: [String]) {
        self.executable = executable
        self.arguments = arguments
    }

    public static func ssh(_ config: BridgeConfig = BridgeConfig()) -> ProcessEloTransport {
        var transport = ProcessEloTransport(executable: HomeRoad.ssh, arguments: EloRelay.sshArguments(config))
        transport.road = config.road
        return transport
    }

    public func connect() async -> (any EloPipe)? {
        guard road?.isUsable != false else { return nil }
        return ProcessEloPipe.start(executable, arguments)
    }
}

final class ProcessEloPipe: EloPipe {
    let incoming: AsyncStream<EloLineEvent>
    private let input: FileHandle
    private let writes = DispatchQueue(label: "com.kiwiinit.kiwibridge.elo.write")
    private let inputClosed = Mutex(false)
    private let life: Mutex<(process: Process, closing: Bool)>

    private init(incoming: AsyncStream<EloLineEvent>, input: FileHandle, process: sending Process) {
        self.incoming = incoming
        self.input = input
        life = Mutex((process, false))
    }

    static func start(
        _ executable: String, _ arguments: [String], limit: Int = Elo.maxLineBytes, telling: [String: String] = [:],
        says: (@Sendable (String) -> Void)? = nil
    ) -> ProcessEloPipe? {
        let process = Process()
        process.executableURL = URL(fileURLWithPath: executable)
        process.arguments = arguments
        if !telling.isEmpty { process.environment = ProcessInfo.processInfo.environment.merging(telling) { $1 } }
        let out = Pipe()
        let inPipe = Pipe()
        process.standardOutput = out
        if let says {
            let errors = Pipe()
            let lines = Mutex(EloLineReader(limit: maxSaidBytes))
            errors.fileHandleForReading.readabilityHandler = { handle in
                let chunk = handle.availableData
                guard !chunk.isEmpty else { return handle.readabilityHandler = nil }
                for case .line(let line) in lines.withLock({ $0.feed(chunk) }) { says(line) }
            }
            process.standardError = errors
        } else {
            process.standardError = FileHandle.nullDevice
        }
        process.standardInput = inPipe
        let (stream, continuation) = AsyncStream.makeStream(of: EloLineEvent.self)
        let reader = Mutex(EloLineReader(limit: limit))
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
        let data = Data((EloRelay.asciiOnly(line) + "\n").utf8)
        writes.async { [self] in
            inputClosed.withLock { closed in
                guard !closed else { return }
                Self.writeAll(data, to: input.fileDescriptor)
            }
        }
    }

    func close() {
        let first = life.withLock { s in
            guard !s.closing else { return false }
            s.closing = true
            return true
        }
        guard first else { return }
        writes.async { [self] in
            inputClosed.withLock { closed in
                closed = true
                try? input.close()
            }
        }
        DispatchQueue.global().asyncAfter(deadline: .now() + Self.exitGrace) { [self] in
            life.withLock { s in
                if s.process.isRunning { s.process.terminate() }
            }
        }
    }

    func leftWell() async -> Bool {
        let started = ContinuousClock.now
        while ContinuousClock.now - started < .seconds(Self.exitGrace) {
            let hasLeft = life.withLock { s in
                s.process.isRunning ? nil : s.process.terminationReason == .exit && s.process.terminationStatus == 0
            }
            if let hasLeft { return hasLeft }
            do { try await Task.sleep(for: .milliseconds(20)) } catch { return false }
        }
        return false
    }

    static let exitGrace: TimeInterval = 3
    static let maxSaidBytes = 1024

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
                await Language.answering(in: await talk.speaks) {
                    pipe.send(EloOut.failure(Self.requestID(line), .busyNow))
                }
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
    static var busyNow: Elo.Failure { Elo.Failure(.busy, Words.LinkLines.tooMany) }
}

public struct LiveEloMac: EloMac {
    public let bridgeVersion: String
    public var parkWait: Duration { MacParker.defaultWaitLimit }
    let stuckCrossings: @Sendable () async -> [CrossingRecord]

    public init(bridgeVersion: String, stuck: @escaping @Sendable () async -> [CrossingRecord]) {
        self.bridgeVersion = bridgeVersion
        self.stuckCrossings = stuck
    }

    public func stuck() async -> [CrossingRecord] { await stuckCrossings() }

    public func host() async -> MacHostState { MacHost.current() }
    public func sessions() async -> BackgroundSessionList { await BackgroundSessions(device: .mac).list() }
    public func history() async -> GameHistory { GameHistory(sessions: GameHistoryStore().load()) }
    public func settings() async -> MacSettings {
        MacSettings(
            liveCrossing: LiveCrossingSwitch.isOn(),
            stayHere: try? StayHereStore().load().entries.map(\.path),
            projectFolders: ProjectFoldersStore().load(), defaultFolder: try? DefaultFolderStore().folder())
    }
}

extension String {
    fileprivate func leftPadded(to width: Int) -> String {
        String(repeating: "0", count: Swift.max(0, width - count)) + self
    }
}
