import Foundation
import Synchronization
import Testing
@testable import BridgeCore

final class FakeEloPipe: EloPipe {
    let incoming: AsyncStream<EloLineEvent>
    let windows: AsyncStream<EloLineEvent>.Continuation
    private let sent = Mutex<[String]>([])
    private let closedFlag = Mutex(false)

    init() {
        (incoming, windows) = AsyncStream.makeStream(of: EloLineEvent.self)
    }

    var lines: [String] { sent.withLock { $0 } }
    var closed: Bool { closedFlag.withLock { $0 } }

    func send(_ line: String) { sent.withLock { $0.append(line) } }

    func close() {
        closedFlag.withLock { $0 = true }
        windows.finish()
    }

    func say(_ line: String) { windows.yield(.line(line)) }

    func waitFor(_ count: Int) async {
        for _ in 0..<500 {
            if lines.count >= count { return }
            try? await Task.sleep(for: .milliseconds(5))
        }
    }
}

final class FakeEloTransport: EloTransport {
    let pipes: Mutex<[(any EloPipe)?]>

    init(_ pipes: [(any EloPipe)?]) {
        self.pipes = Mutex(pipes)
    }

    func connect() async -> (any EloPipe)? {
        pipes.withLock { $0.isEmpty ? nil : $0.removeFirst() }
    }
}

struct GatedMac: EloMac {
    let bridgeVersion = "0.1.0"
    let parkWait: Duration = .seconds(180)
    let gate: AsyncStream<Void>

    func host() async -> MacHostState {
        for await _ in gate { break }
        return await FakeEloMac().host()
    }

    func sessions() async -> BackgroundSessionList { await FakeEloMac().sessions() }
    func seats() async -> ChannelSeats? { nil }
    func history() async -> GameHistory { GameHistory(sessions: []) }
    func settings() async -> MacSettings { await FakeEloMac().settings() }
    func stuck() async -> [CrossingRecord] { [] }
}

@Suite struct EloLinkTests {
    static let hello = EloConversationTests.hello

    static func request(_ id: String, _ action: String) -> String {
        #"{"elo":1,"type":"request","id":"\#(id)","action":"\#(action)","args":{}}"#
    }

    static func ids(_ lines: [String]) -> [String] {
        lines.compactMap { line in line.firstMatch(of: /"id":"([^"]+)"/).map { String($0.1) } }
    }

    @Test func readsLinesAcrossChunksAndDropsTheCarriageReturn() {
        var reader = EloLineReader(limit: 16)
        #expect(reader.feed(Data("ab".utf8)) == [])
        #expect(reader.feed(Data("c\r\nde\n".utf8)) == [.line("abc"), .line("de")])
        #expect(reader.feed(Data("\n".utf8)) == [.line("")])
    }

    @Test func aLineOverTheLimitStopsBeingKeptInMemory() {
        var reader = EloLineReader(limit: 4)
        #expect(reader.feed(Data("abcde".utf8)) == [.tooLong])
        #expect(reader.feed(Data("fghij".utf8)) == [])
        #expect(reader.feed(Data("k\nok\n".utf8)) == [.line("ok")])
    }

    @Test func theRelayChecksThePipeOwnerAndNeverTheCurrentUserOnlyFlag() {
        let script = EloRelay.script
        #expect(script.contains("'kiwibridge-elo'"))
        #expect(script.contains("GetAccessControl().GetOwner([Security.Principal.SecurityIdentifier])"))
        #expect(script.contains("[Security.Principal.WindowsIdentity]::GetCurrent().User"))
        #expect(!script.contains("CurrentUserOnly"))
        #expect(!script.contains("WindowsIdentity]::GetCurrent().Owner"))
        #expect(script.contains("$pipe.Connect(5000)"))
    }

    @Test func theRelayReadsTheMacThroughInputBecauseTheHostAlreadyReadsStdin() {
        let script = EloRelay.script
        #expect(script.contains("foreach ($line in $input)"))
        #expect(script.contains("[Text.Encoding]::ASCII.GetBytes($line + \"`n\")"))
        #expect(!script.contains("OpenStandardInput"))
        #expect(!PowerShell.commandLine(script).contains("-InputFormat"))
    }

    @Test func linesToWindowsGoInPlainASCIIAndStillMeanTheSame() throws {
        struct Line: Codable, Equatable { let text: String }
        let original = Line(text: "olá, ação, ã é ç 🥝 \u{7F}\u{80}")
        let raw = String(decoding: try JSONEncoder().encode(original), as: UTF8.self)
        let ascii = EloRelay.asciiOnly(raw)
        #expect(ascii.unicodeScalars.allSatisfy { $0.isASCII })
        #expect(ascii.contains("\\u00e3"))
        #expect(ascii.contains("\\ud83e\\udd5d"))
        #expect(try JSONDecoder().decode(Line.self, from: Data(ascii.utf8)) == original)
        #expect(EloRelay.asciiOnly(#"{"elo":1}"#) == #"{"elo":1}"#)
    }

    @Test func theSSHIsKeptAliveAndOnlyRunsTheRelay() throws {
        var config = BridgeConfig()
        config.windowsHost = "windows"
        let args = EloRelay.sshArguments(config)
        let options = ["-T", "-o", "BatchMode=yes", "-o", "ConnectTimeout=4", "-o", "ServerAliveInterval=15", "-o", "ServerAliveCountMax=3"]
        #expect(Array(args.prefix(9)) == options)
        #expect(args[9] == "windows")
        let command = try #require(args.last)
        #expect(command.hasPrefix("powershell -NoProfile -NonInteractive -OutputFormat Text -EncodedCommand "))
        #expect(args.count == 11)
    }

    @Test func answersGoOutInTheOrderTheyCameEvenWhenTheFirstIsSlow() async {
        let (gate, open) = AsyncStream.makeStream(of: Void.self)
        let mac = GatedMac(gate: gate)
        let pipe = FakeEloPipe()
        let link = EloLink(transport: FakeEloTransport([pipe]), conversation: { EloConversation(mac: mac) })
        let serving = Task { await link.serve(pipe) }
        pipe.say(Self.hello)
        pipe.say(Self.request("r-1", "mac.status"))
        pipe.say(Self.request("r-2", "mac.sessions"))
        try? await Task.sleep(for: .milliseconds(50))
        #expect(Self.ids(pipe.lines) == [])
        open.yield()
        await pipe.waitFor(3)
        #expect(Self.ids(pipe.lines) == ["r-1", "r-2"])
        pipe.close()
        #expect(await serving.value)
    }

    @Test func theNinthWaitingRequestIsBusyAtOnce() async {
        let (gate, open) = AsyncStream.makeStream(of: Void.self)
        let mac = GatedMac(gate: gate)
        let pipe = FakeEloPipe()
        let link = EloLink(transport: FakeEloTransport([pipe]), conversation: { EloConversation(mac: mac) })
        let serving = Task { await link.serve(pipe) }
        pipe.say(Self.hello)
        for _ in 0..<200 where await link.state != .linked(windowsBridge: "0.1.0") {
            try? await Task.sleep(for: .milliseconds(5))
        }
        for n in 1...9 { pipe.say(Self.request("r-\(n)", "mac.status")) }
        await pipe.waitFor(2)
        #expect(pipe.lines.count == 2)
        #expect(pipe.lines.last?.contains(#""code":"busy""#) == true)
        #expect(Self.ids(pipe.lines) == ["r-9"])
        for _ in 1...8 { open.yield() }
        await pipe.waitFor(10)
        #expect(Self.ids(pipe.lines) == ["r-9", "r-1", "r-2", "r-3", "r-4", "r-5", "r-6", "r-7", "r-8"])
        pipe.close()
        _ = await serving.value
    }

    @Test func aLineTooLongClosesTheLink() async {
        let pipe = FakeEloPipe()
        let link = EloLink(transport: FakeEloTransport([pipe]), conversation: { EloConversation(mac: FakeEloMac()) })
        let serving = Task { await link.serve(pipe) }
        pipe.windows.yield(.tooLong)
        #expect(await serving.value == false)
        #expect(pipe.closed)
        #expect(pipe.lines.last == #"{"elo":1,"reason":"too_long","type":"bye"}"#)
    }

    @Test func theMacSpeaksFirst() async {
        let pipe = FakeEloPipe()
        let link = EloLink(transport: FakeEloTransport([pipe]), conversation: { EloConversation(mac: FakeEloMac()) })
        let serving = Task { await link.serve(pipe) }
        await pipe.waitFor(1)
        #expect(pipe.lines.first?.contains(#""type":"hello""#) == true)
        pipe.close()
        #expect(await serving.value == false)
    }

    @Test func itRetriesWithAGrowingWaitAndStartsOverAfterAGoodConnection() async {
        let good = FakeEloPipe()
        let transport = FakeEloTransport([nil, nil, nil, good, nil])
        let waits = Mutex<[Duration]>([])
        let runner = Mutex<Task<Void, Never>?>(nil)
        let link = EloLink(
            transport: transport, conversation: { EloConversation(mac: FakeEloMac()) },
            pause: { wait in
                let count = waits.withLock {
                    $0.append(wait)
                    return $0.count
                }
                if count == 5 { runner.withLock { $0?.cancel() } }
            })
        good.say(Self.hello)
        Task {
            await good.waitFor(1)
            for _ in 0..<200 where await link.state != .linked(windowsBridge: "0.1.0") {
                try? await Task.sleep(for: .milliseconds(5))
            }
            good.close()
        }
        let task = Task { await link.run() }
        runner.withLock { $0 = task }
        await task.value
        #expect(waits.withLock { $0 } == [.seconds(2), .seconds(4), .seconds(8), .seconds(2), .seconds(4)])
        #expect(await link.state == .off)
    }

    @Test func theWaitNeverPassesAMinute() async {
        let waits = Mutex<[Duration]>([])
        let runner = Mutex<Task<Void, Never>?>(nil)
        let link = EloLink(
            transport: FakeEloTransport([]), conversation: { EloConversation(mac: FakeEloMac()) },
            pause: { wait in
                let count = waits.withLock {
                    $0.append(wait)
                    return $0.count
                }
                if count == 8 { runner.withLock { $0?.cancel() } }
            })
        let task = Task { await link.run() }
        runner.withLock { $0 = task }
        await task.value
        #expect(waits.withLock { $0 } == [2, 4, 8, 16, 32, 60, 60, 60].map { .seconds($0) })
    }

    @Test func aRealProcessCarriesLinesBothWays() async throws {
        let pipe = try #require(await ProcessEloTransport(executable: "/bin/cat", arguments: []).connect())
        pipe.send(#"{"elo":1,"type":"hello"}"#)
        var iterator = pipe.incoming.makeAsyncIterator()
        let watchdog = Task {
            try? await Task.sleep(for: .seconds(5))
            pipe.close()
        }
        #expect(await iterator.next() == .line(#"{"elo":1,"type":"hello"}"#))
        pipe.close()
        watchdog.cancel()
    }

    @Test func aRealProcessThatSendsAHugeLineIsCutOff() async throws {
        let transport = ProcessEloTransport(executable: "/bin/sh", arguments: ["-c", "head -c 70000 /dev/zero | tr '\\000' a; echo; echo depois"])
        let pipe = try #require(await transport.connect())
        let watchdog = Task {
            try? await Task.sleep(for: .seconds(5))
            pipe.close()
        }
        var events: [EloLineEvent] = []
        for await event in pipe.incoming { events.append(event) }
        #expect(events == [.tooLong])
        pipe.close()
        watchdog.cancel()
    }

    @Test func theSettingsSayWhereTheLinkIs() throws {
        #expect(EloSwitch.says(.off) == "Desligado: o Mac não abre a conexão.")
        #expect(EloSwitch.says(.linked(windowsBridge: "0.1.0")) == "Ligado à Bridge do Windows (0.1.0).")
        #expect(EloSwitch.says(.retrying(after: .seconds(8))) == "O Windows não respondeu. Tento de novo em 8 s.")
        let fresh = try #require(UserDefaults(suiteName: "elo-\(UUID().uuidString)"))
        #expect(!EloSwitch.isOn(in: fresh))
    }

    @Test func linesSentAtTheSameTimeNeverMix() async throws {
        let pipe = try #require(await ProcessEloTransport(executable: "/bin/cat", arguments: []).connect())
        let letters = Array("abcdefghijklmnopqrst")
        await withTaskGroup(of: Void.self) { group in
            for letter in letters {
                group.addTask { pipe.send(String(repeating: letter, count: 30_000)) }
            }
        }
        let watchdog = Task {
            try? await Task.sleep(for: .seconds(10))
            pipe.close()
        }
        var seen: [Character] = []
        for await event in pipe.incoming {
            guard case .line(let line) = event, let first = line.first else {
                Issue.record("veio \(event)")
                break
            }
            #expect(line.count == 30_000)
            #expect(line.allSatisfy { $0 == first })
            seen.append(first)
            if seen.count == letters.count { break }
        }
        #expect(Set(seen) == Set(letters))
        pipe.close()
        watchdog.cancel()
    }

    @Test func aLineSentRightBeforeClosingStillGoesOut() async throws {
        let pipe = try #require(await ProcessEloTransport(executable: "/bin/cat", arguments: []).connect())
        pipe.send("bye")
        pipe.close()
        var events: [EloLineEvent] = []
        for await event in pipe.incoming { events.append(event) }
        #expect(events == [.line("bye")])
    }
}
