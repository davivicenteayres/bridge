import AppKit
import BridgeCore
import BuildGate
import BuildGateCore
import Foundation
import Observation
import UserNotifications

@MainActor @Observable
final class GateModel {
    enum State: Equatable {
        case off
        case notConfigured(String)
        case busyElsewhere(String)
        case listening([String])
    }

    struct SetupItem: Identifiable, Equatable {
        let title: String
        let detail: String
        let done: Bool
        var id: String { title }
    }

    let isDemo: Bool
    private(set) var activity: GateActivity
    private(set) var state: State
    private(set) var problem: String?
    private(set) var attention = 0

    var enabled: Bool {
        didSet {
            guard enabled != oldValue else { return }
            if isDemo {
                state = enabled ? .listening(DemoGate.serving) : .off
                return
            }
            UserDefaults.standard.set(enabled, forKey: Self.enabledKey)
            if enabled { start() } else { stop() }
        }
    }

    private static let enabledKey = "gateEnabled"
    private let store: GateActivityStore?
    private var lock: GateLock?
    private var watcherTask: Task<Void, Never>?
    private var consumerTask: Task<Void, Never>?
    private var retryTask: Task<Void, Never>?
    private var started = false
    private let builds: BuildApprovals?

    static let nobodyAsks = State.notConfigured("nenhum projeto pede builds a este Mac.")

    static func stateWithout(_ config: Result<GateConfig, any Error>) -> State? {
        switch config {
        case .success(let read): read.channels.isEmpty ? nobodyAsks : nil
        case .failure(CocoaError.fileReadNoSuchFile): nobodyAsks
        case .failure(let error): .notConfigured("Não consegui ler o gate.json: \(error.localizedDescription)")
        }
    }

    init(demo: Bool, channels: Bool = DemoService.hasChannels, builds: BuildApprovals? = nil) {
        isDemo = demo
        self.builds = builds
        if demo {
            store = nil
            activity = channels ? DemoGate.history() : GateActivity()
            state = channels ? .listening(DemoGate.serving) : Self.nobodyAsks
            enabled = true
        } else {
            let store = GateActivityStore()
            self.store = store
            activity = store.load()
            state = .off
            enabled = UserDefaults.standard.object(forKey: Self.enabledKey) as? Bool ?? true
        }
    }

    var current: GateRecord? { activity.current }
    var records: [GateRecord] { activity.records }

    var setup: [SetupItem] {
        let fm = FileManager.default
        return [
            SetupItem(
                title: "Usuário kiwibuild e runner", detail: "scripts/install-build-gate.sh (pede a senha de admin)",
                done: !isDemo && fm.fileExists(atPath: SudoBuildExecutor().runner)),
            SetupItem(
                title: "Lista de comandos", detail: CommandCatalog.defaultPath,
                done: !isDemo && fm.fileExists(atPath: CommandCatalog.defaultPath)),
            SetupItem(
                title: "O gate num canal", detail: GateConfig.url.path.replacingOccurrences(of: NSHomeDirectory(), with: "~"),
                done: !isDemo && fm.fileExists(atPath: GateConfig.url.path)),
        ]
    }

    func focus() { attention += 1 }

    func start() {
        if isDemo {
            guard !started else { return }
            started = true
            DemoGate.play(into: self)
            return
        }
        guard enabled else { state = .off; return }
        guard watcherTask == nil else { return }
        started = true
        retryTask?.cancel()
        retryTask = nil

        let read = Result { try GateConfig.load() }
        if let without = Self.stateWithout(read) { state = without }
        guard case .success(let config) = read, !config.channels.isEmpty else { return }

        switch GateLock.acquire(owner: "Bridge") {
        case .success(let l):
            lock = l
        case .failure(.heldBy(let who)):
            state = .busyElsewhere(who)
            retryTask = Task { [weak self] in
                try? await Task.sleep(for: .seconds(30))
                guard !Task.isCancelled, let self, self.enabled, self.watcherTask == nil else { return }
                self.start()
            }
            return
        case .failure(let failure):
            state = .notConfigured(failure.description)
            return
        }

        askForNotifications()
        let (stream, continuation) = AsyncStream<Item>.makeStream()
        let transport = KiwiCLI(kiwiPath: config.kiwiPath ?? KiwiCLI.defaultPath)
        let service = BuildGateService(transport: transport, builds: builds, onEvent: { continuation.yield(.event($0)) })
        let watcher = GateWatcher(service: service, transport: transport, channels: config.channels) {
            continuation.yield(.problem($0))
        }
        state = .listening(config.channels.map(\.alias))
        builds?.serve(true)
        watcherTask = Task.detached { await watcher.run() }
        consumerTask = Task { [weak self] in
            for await item in stream {
                self?.handle(item)
            }
        }
    }

    func stop() {
        builds?.serve(false)
        retryTask?.cancel()
        retryTask = nil
        watcherTask?.cancel()
        watcherTask = nil
        consumerTask?.cancel()
        consumerTask = nil
        lock = nil
        problem = nil
        state = .off
    }

    enum Item: Sendable {
        case event(GateEvent)
        case problem(String)
    }

    func handle(_ item: Item) {
        switch item {
        case .problem(let text):
            problem = text
        case .event(let event):
            problem = nil
            if let line = Self.logLine(event) { BridgeLog.write(.info, .pedidos, line) }
            let ended = activity.apply(event)
            if ended, let store {
                try? store.save(activity)
            }
            switch event {
            case .received, .waitingForFinger:
                attention += 1
                NSApp.activate()
            case .finished(let channel, let seq, _), .refused(let channel, let seq, _):
                if let record = activity.records.first(where: { $0.channel == channel && $0.seq == seq }) {
                    notifyEnd(record)
                }
            default:
                break
            }
        }
    }

    static func logLine(_ event: GateEvent) -> String? {
        switch event {
        case .received(let channel, let seq, let from, _): "pedido \(channel)#\(seq) de \(from)"
        case .checked(let channel, let seq, let commit, _): "pedido \(channel)#\(seq) conferido: commit \(commit.sha.prefix(12))"
        case .waitingForFinger(let channel, let seq, let reason): "pedido \(channel)#\(seq) esperando o Touch ID: \(reason)"
        case .started(let channel, let seq): "pedido \(channel)#\(seq) começou o build"
        case .building: nil
        case .finished(let channel, let seq, let outcome):
            "pedido \(channel)#\(seq) terminou: \(outcome.timedOut ? "passou do tempo" : "saiu com \(outcome.exitCode)") em \(LogText.duration(outcome.duration))"
        case .refused(let channel, let seq, let why): "pedido \(channel)#\(seq) recusado: \(why)"
        }
    }

    private var canNotify: Bool { !isDemo && Bundle.main.bundleIdentifier != nil }

    private func askForNotifications() {
        guard canNotify else { return }
        UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound]) { _, _ in }
    }

    private func notifyEnd(_ record: GateRecord) {
        guard canNotify, !NSApp.isActive else { return }
        let content = UNMutableNotificationContent()
        content.title = RequestStyle.title(record)
        content.body = "\(record.commandLine) · \(record.request?.repo ?? record.channel) · pedido por @\(record.from)"
        let request = UNNotificationRequest(identifier: record.id, content: content, trigger: nil)
        UNUserNotificationCenter.current().add(request)
    }
}

enum DemoGate {
    static let requests = DemoService.story.requests

    static var serving: [String] { requests?.serving ?? [] }

    static func request(_ told: DemoStory.Build) -> BuildRequest {
        BuildRequest(repo: told.repo, commit: told.commit, command: told.command, task: told.task, branch: told.branch)
    }

    static func checked(_ told: DemoStory.Build) -> GateEvent {
        .checked(
            channel: told.repo, seq: told.seq, commit: .init(sha: told.commit, subject: told.subject ?? "", author: told.from, date: ""),
            argv: told.argv ?? [told.command])
    }

    static var playing: Bool {
        CommandLine.arguments.contains("--demo-request") || CommandLine.arguments.contains("--demo-hold")
    }

    static func history() -> GateActivity {
        let now = Date()
        var activity = GateActivity()
        func at(_ minutesAgo: Double) -> Date { now.addingTimeInterval(-minutesAgo * 60) }
        for told in (requests?.done ?? []).reversed() {
            let when = told.minutesAgo ?? 0
            activity.apply(.received(channel: told.repo, seq: told.seq, from: told.from, request: request(told)), at: at(when))
            if let why = told.refused {
                activity.apply(.refused(channel: told.repo, seq: told.seq, why: why), at: at(when))
                continue
            }
            activity.apply(checked(told), at: at(when))
            activity.apply(.started(channel: told.repo, seq: told.seq), at: at(when - 1))
            activity.apply(
                .finished(
                    channel: told.repo, seq: told.seq,
                    outcome: BuildOutcome(
                        exitCode: told.exitCode ?? 0, duration: .seconds(told.seconds ?? 0), log: (told.log ?? []).joined(separator: "\n"))),
                at: at(when - 2))
        }
        if let pending = requests?.pending, !playing {
            activity.apply(.received(channel: pending.repo, seq: pending.seq, from: pending.from, request: request(pending)), at: at(1))
            activity.apply(checked(pending), at: at(1))
            activity.apply(.waitingForFinger(channel: pending.repo, seq: pending.seq, reason: ""), at: at(1))
        }
        return activity
    }

    static let liveLines = [
        "Cloning into '/var/kiwibuild/work/web-server'...",
        "HEAD is now at 3f2a9c1e0b Busca: ignora acentos",
        "Building for debugging...",
        "[1/298] Compiling ServerCore Route.swift",
        "[96/298] Compiling ServerCore Cache.swift",
        "[201/298] Compiling Search SearchIndex.swift",
        "[298/298] Linking WebServerPackageTests",
        "Build complete! (41.07s)",
        "◇ Test run started.",
        "✔ Suite SearchTests passed after 0.512 seconds.",
        "✔ Suite CacheTests passed after 1.204 seconds.",
        "✔ Test run with 151 tests in 22 suites passed after 4.118 seconds.",
    ]

    @MainActor static func play(into gate: GateModel) {
        let args = CommandLine.arguments
        guard playing, let pending = requests?.pending else { return }
        let hold: String? = args.firstIndex(of: "--demo-hold").flatMap { $0 + 1 < args.count ? args[$0 + 1] : nil }
        let request = request(pending)
        let channel = pending.repo, seq = pending.seq
        func send(_ e: GateEvent) { gate.handle(.event(e)) }

        Task { @MainActor in
            try? await Task.sleep(for: .seconds(1.2))
            send(.received(channel: channel, seq: seq, from: "b1", request: request))
            try? await Task.sleep(for: .seconds(1.4))
            send(checked(pending))
            send(.waitingForFinger(channel: channel, seq: seq, reason: ""))
            if hold == "finger" { return }
            try? await Task.sleep(for: .seconds(3.5))
            send(.started(channel: channel, seq: seq))
            for (i, line) in liveLines.enumerated() {
                if hold == "building", i == 7 { return }
                try? await Task.sleep(for: .milliseconds(i < 3 ? 500 : 800))
                send(.building(channel: channel, seq: seq, line: line))
            }
            try? await Task.sleep(for: .seconds(0.6))
            send(.finished(channel: channel, seq: seq, outcome: BuildOutcome(exitCode: 0, duration: .seconds(63), log: liveLines.joined(separator: "\n"))))
        }
    }
}
