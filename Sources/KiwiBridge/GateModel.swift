import AppKit
import BuildGate
import BuildGateCore
import Foundation
import Observation
import UserNotifications

/// The build requests (T356) as the app shows them. Live, the app is the gate itself: it reads the
/// channels in `gate.json`, asks for Touch ID and runs the build, like `kb-gate run`. Only one of the
/// two answers at a time (`GateLock`).
@MainActor @Observable
final class GateModel {
    enum State: Equatable {
        /// Turned off in the app: requests wait unanswered.
        case off
        /// Something is missing on the Mac; the setup card says what.
        case notConfigured(String)
        /// `kb-gate run` (or another copy of the app) is answering.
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
    /// The last thing that went wrong reading kiwi; cleared when a request comes through.
    private(set) var problem: String?
    /// Bumped when a request needs the owner: the window comes forward on Pedidos.
    private(set) var attention = 0

    var enabled: Bool {
        didSet {
            guard enabled != oldValue else { return }
            if isDemo {
                state = enabled ? .listening(["kiwinotes", "kiwi-channels"]) : .off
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

    init(demo: Bool) {
        isDemo = demo
        if demo {
            store = nil
            activity = DemoGate.history()
            state = .listening(["kiwinotes", "kiwi-channels"])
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

    /// What the Mac still needs before the gate can answer (shown while it isn't configured).
    var setup: [SetupItem] {
        let fm = FileManager.default
        return [
            SetupItem(
                title: "Usuário kiwibuild e runner", detail: "scripts/install-build-gate.sh (pede a senha de admin)",
                done: fm.fileExists(atPath: SudoBuildExecutor().runner)),
            SetupItem(
                title: "Lista de comandos", detail: CommandCatalog.defaultPath,
                done: fm.fileExists(atPath: CommandCatalog.defaultPath)),
            SetupItem(
                title: "O gate num canal", detail: GateConfig.url.path.replacingOccurrences(of: NSHomeDirectory(), with: "~"),
                done: fm.fileExists(atPath: GateConfig.url.path)),
        ]
    }

    /// Brings the window forward on Pedidos (from the menu bar).
    func focus() { attention += 1 }

    /// Starts answering, if it's on and configured. Called by the window and the menu bar; runs once.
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

        let config: GateConfig
        do {
            config = try GateConfig.load()
        } catch CocoaError.fileReadNoSuchFile {
            state = .notConfigured("Ainda não tem um canal com o gate.")
            return
        } catch {
            state = .notConfigured("Não consegui ler o gate.json: \(error.localizedDescription)")
            return
        }
        guard !config.channels.isEmpty else {
            state = .notConfigured("O gate.json não tem nenhum canal.")
            return
        }

        switch GateLock.acquire(owner: "Kiwi Bridge") {
        case .success(let l):
            lock = l
        case .failure(.heldBy(let who)):
            state = .busyElsewhere(who)
            // When the other one stops, the app takes over by itself.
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
        let service = BuildGateService(transport: transport, onEvent: { continuation.yield(.event($0)) })
        let watcher = GateWatcher(service: service, transport: transport, channels: config.channels) {
            continuation.yield(.problem($0))
        }
        state = .listening(config.channels.map(\.alias))
        watcherTask = Task.detached { await watcher.run() }
        consumerTask = Task { [weak self] in
            for await item in stream {
                self?.handle(item)
            }
        }
    }

    func stop() {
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
            let ended = activity.apply(event)
            if ended, let store {
                try? store.save(activity)
            }
            switch event {
            case .received, .waitingForFinger:
                // The Touch ID dialog is about to show: the details should be right behind it.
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

    // MARK: - Notifications (only inside the .app: a bare binary has no bundle to notify as)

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

/// Fake requests for `--demo`: a short history, and with `--demo-request` one that plays live
/// (Touch ID → build → passed). `--demo-hold finger|building` stops it there, for screenshots.
enum DemoGate {
    static let sha = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678"

    static func history() -> GateActivity {
        let now = Date()
        var activity = GateActivity()
        func at(_ minutesAgo: Double) -> Date { now.addingTimeInterval(-minutesAgo * 60) }

        let fix = BuildRequest(repo: "kiwi-channels", commit: "9f8e7d6c5b4a39281706f5e4d3c2b1a098765432", command: "test", task: "T88", branch: "t88-wake")
        activity.apply(.received(channel: "kiwi-channels", seq: 1201, from: "b1", request: fix), at: at(300))
        activity.apply(.refused(channel: "kiwi-channels", seq: 1201, why: "gameMode"), at: at(300))

        let lint = BuildRequest(repo: "kiwinotes", commit: "0badc0ffee0badc0ffee0badc0ffee0badc0ffee", command: "lint", task: "T120")
        activity.apply(.received(channel: "kiwinotes", seq: 845, from: "rev", request: lint), at: at(130))
        activity.apply(
            .checked(
                channel: "kiwinotes", seq: 845, commit: .init(sha: lint.commit, subject: "Lint: regras novas do SwiftLint", author: "rev", date: ""),
                argv: ["swiftlint", "--strict"]), at: at(130))
        activity.apply(.started(channel: "kiwinotes", seq: 845), at: at(129))
        activity.apply(
            .finished(
                channel: "kiwinotes", seq: 845,
                outcome: BuildOutcome(
                    exitCode: 2, duration: .seconds(34),
                    log: """
                        Linting Swift files in current working directory
                        Linting 'NoteEditor.swift' (41/58)
                        Sources/Notes/NoteEditor.swift:212:1: error: Line Length Violation: Line should be 160 characters or less (line_length)
                        Sources/Notes/Sync.swift:88:9: error: Force Unwrapping Violation (force_unwrapping)
                        Done linting! Found 2 violations, 2 serious in 58 files.
                        """)), at: at(128))

        let test = BuildRequest(repo: "kiwinotes", commit: "3f2a9c1e0b4d5f6a7b8c9d0e1f2a3b4c5d6e7f80", command: "test", task: "T118", branch: "t118-export")
        activity.apply(.received(channel: "kiwinotes", seq: 861, from: "b2", request: test), at: at(26))
        activity.apply(
            .checked(
                channel: "kiwinotes", seq: 861, commit: .init(sha: test.commit, subject: "Exportar notas em Markdown", author: "b2", date: ""),
                argv: ["swift", "test"]), at: at(26))
        activity.apply(.started(channel: "kiwinotes", seq: 861), at: at(25))
        activity.apply(
            .finished(
                channel: "kiwinotes", seq: 861,
                outcome: BuildOutcome(
                    exitCode: 0, duration: .seconds(75),
                    log: """
                        Building for debugging...
                        [312/312] Linking KiwiNotesPackageTests
                        Build complete! (58.20s)
                        ✔ Suite ExportTests passed after 0.214 seconds.
                        ✔ Test run with 143 tests in 21 suites passed after 3.901 seconds.
                        """)), at: at(24))
        return activity
    }

    static let liveLines = [
        "Cloning into '/var/kiwibuild/work/kiwinotes'...",
        "HEAD is now at a1b2c3d4e5 Ditado: pausa automática",
        "Building for debugging...",
        "[1/298] Compiling KiwiNotesCore Note.swift",
        "[96/298] Compiling KiwiNotesCore Sync.swift",
        "[201/298] Compiling Dictation DictationEngine.swift",
        "[298/298] Linking KiwiNotesPackageTests",
        "Build complete! (41.07s)",
        "◇ Test run started.",
        "✔ Suite DictationTests passed after 0.512 seconds.",
        "✔ Suite SyncTests passed after 1.204 seconds.",
        "✔ Test run with 151 tests in 22 suites passed after 4.118 seconds.",
    ]

    @MainActor static func play(into gate: GateModel) {
        let args = CommandLine.arguments
        guard args.contains("--demo-request") || args.contains("--demo-hold") else { return }
        let hold: String? = args.firstIndex(of: "--demo-hold").flatMap { $0 + 1 < args.count ? args[$0 + 1] : nil }
        let request = BuildRequest(repo: "kiwinotes", commit: sha, command: "test", task: "T123", branch: "t123-dictation")
        let channel = "kiwinotes", seq = 902
        func send(_ e: GateEvent) { gate.handle(.event(e)) }

        Task { @MainActor in
            try? await Task.sleep(for: .seconds(1.2))
            send(.received(channel: channel, seq: seq, from: "b1", request: request))
            try? await Task.sleep(for: .seconds(1.4))
            send(
                .checked(
                    channel: channel, seq: seq, commit: .init(sha: sha, subject: "Ditado: pausa automática", author: "b1", date: ""), argv: ["swift", "test"]))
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
