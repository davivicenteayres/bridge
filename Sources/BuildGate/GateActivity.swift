import BuildGateCore
import Foundation

/// One build request as the app shows it: what was asked, where it is, and how it ended.
public struct GateRecord: Sendable, Equatable, Codable, Identifiable {
    public enum Phase: Sendable, Equatable, Codable {
        /// Received; checking the list of commands and fetching the commit from the Windows.
        case checking
        /// A new agent (or a new key): its first finger, before anything else.
        case authorizingAgent
        /// The Touch ID dialog is up for this build.
        case waitingForFinger
        case building
        case passed
        case failed
        /// Answered without building; the code says why (`denied`, `gameMode`, `unverified`…).
        case refused(String)
        /// The app quit while it was going.
        case interrupted

        public var isActive: Bool {
            switch self {
            case .checking, .authorizingAgent, .waitingForFinger, .building: true
            case .passed, .failed, .refused, .interrupted: false
            }
        }
    }

    public struct Commit: Sendable, Equatable, Codable {
        public var sha: String
        public var subject: String
        public var author: String

        public init(sha: String, subject: String, author: String) {
            self.sha = sha
            self.subject = subject
            self.author = author
        }
    }

    public var channel: String
    public var seq: Int
    public var from: String
    /// Nil when the gate refused it before reading it (bad signature, too old…).
    public var request: BuildRequest?
    public var receivedAt: Date
    public var phase: Phase
    public var commit: Commit?
    /// The command from the Mac's list, as it runs.
    public var argv: [String]?
    public var startedAt: Date?
    public var finishedAt: Date?
    public var exitCode: Int32?
    public var timedOut = false
    public var durationSeconds: Double?
    /// The last lines of the build: live while it runs, the end of the log once it's done.
    public var log: [String] = []

    public var id: String { "\(channel)#\(seq)" }

    public init(channel: String, seq: Int, from: String, request: BuildRequest?, receivedAt: Date, phase: Phase) {
        self.channel = channel
        self.seq = seq
        self.from = from
        self.request = request
        self.receivedAt = receivedAt
        self.phase = phase
    }

    /// `swift test`, or the name from the request while the list wasn't read yet.
    public var commandLine: String { argv?.joined(separator: " ") ?? request?.command ?? "?" }

    /// Why it wasn't built, in a few words for the list.
    public static func refusalText(_ code: String) -> String {
        switch code {
        case "invalid": "pedido mal escrito"
        case "unverified": "assinatura não confere"
        case "expired": "pedido vencido (mais de 30 min)"
        case "catalog": "lista de comandos inválida no Mac"
        case "unknownRepo": "repo fora da lista do Mac"
        case "wrongChannel": "repo não aceita pedido deste canal"
        case "unknownCommand": "comando fora da lista"
        case "agentDenied": "agente não autorizado"
        case "allowlist": "não consegui guardar a autorização"
        case "gameMode": "Windows em modo jogo"
        case "fetch": "não consegui trazer o commit do Windows"
        case "denied": "negado no Mac"
        default: code
        }
    }
}

/// The requests the gate saw, newest first: the one going on now and the last few.
public struct GateActivity: Sendable, Equatable, Codable {
    public private(set) var records: [GateRecord] = []

    public static let keep = 30
    /// Lines kept while a build runs (the screen shows the end).
    public static let liveLines = 300
    /// Lines kept once it's done, like the answer the agent gets.
    public static let finalLines = BuildGateService.logTailLines

    public init(records: [GateRecord] = []) { self.records = records }

    /// The request the gate is busy with, if any.
    public var current: GateRecord? { records.first { $0.phase.isActive } }
    public var activeCount: Int { records.count { $0.phase.isActive } }

    /// Folds one event from the service in. Returns true when a request ended (worth saving).
    @discardableResult
    public mutating func apply(_ event: GateEvent, at date: Date = Date()) -> Bool {
        switch event {
        case .received(let channel, let seq, let from, let request):
            records.removeAll { $0.channel == channel && $0.seq == seq }
            records.insert(GateRecord(channel: channel, seq: seq, from: from, request: request, receivedAt: date, phase: .checking), at: 0)
            trim()
            return false

        case .checked(let channel, let seq, let commit, let argv):
            update(channel, seq) {
                // Subject and author come from the repo: cleaned like any text from outside.
                $0.commit = .init(
                    sha: commit.sha, subject: BuildGateService.oneLine(commit.subject, max: 120),
                    author: BuildGateService.oneLine(commit.author, max: 40))
                $0.argv = argv
            }
            return false

        case .waitingForFinger(let channel, let seq, _):
            // Before the commit is checked, the finger is for the agent itself.
            update(channel, seq) { $0.phase = $0.commit == nil ? .authorizingAgent : .waitingForFinger }
            return false

        case .started(let channel, let seq):
            update(channel, seq) {
                $0.phase = .building
                $0.startedAt = date
            }
            return false

        case .building(let channel, let seq, let line):
            update(channel, seq) {
                if $0.startedAt == nil { $0.startedAt = date }
                $0.phase = .building
                $0.log.append(line)
                if $0.log.count > Self.liveLines { $0.log.removeFirst($0.log.count - Self.liveLines) }
            }
            return false

        case .finished(let channel, let seq, let outcome):
            update(channel, seq) {
                $0.phase = outcome.passed ? .passed : .failed
                $0.exitCode = outcome.exitCode
                $0.timedOut = outcome.timedOut
                $0.durationSeconds = outcome.duration.seconds
                $0.finishedAt = date
                let tail = BuildGateService.logTail(outcome.log, lines: Self.finalLines)
                $0.log = tail.isEmpty ? [] : tail.components(separatedBy: "\n")
            }
            return true

        case .refused(let channel, let seq, let why):
            if records.contains(where: { $0.channel == channel && $0.seq == seq }) {
                update(channel, seq) {
                    $0.phase = .refused(why)
                    $0.finishedAt = date
                }
                return true
            }
            // Chat sent to the gate isn't a request: no card for it.
            guard why != "format" else { return false }
            var record = GateRecord(channel: channel, seq: seq, from: "?", request: nil, receivedAt: date, phase: .refused(why))
            record.finishedAt = date
            records.insert(record, at: 0)
            trim()
            return true
        }
    }

    /// After a restart nothing is running anymore: whatever was going is marked as cut short.
    public mutating func markInterrupted() {
        for i in records.indices where records[i].phase.isActive {
            records[i].phase = .interrupted
        }
    }

    private mutating func update(_ channel: String, _ seq: Int, _ change: (inout GateRecord) -> Void) {
        guard let i = records.firstIndex(where: { $0.channel == channel && $0.seq == seq }) else { return }
        change(&records[i])
    }

    private mutating func trim() {
        if records.count > Self.keep { records.removeLast(records.count - Self.keep) }
    }
}

/// The list on disk, so the last requests are still there after a restart. Private to the owner.
public struct GateActivityStore: Sendable {
    public let url: URL

    public init(url: URL = GateActivityStore.defaultURL) { self.url = url }

    public static var defaultURL: URL {
        URL.applicationSupportDirectory.appending(path: "KiwiBridge/requests.json")
    }

    public func load() -> GateActivity {
        guard let data = try? Data(contentsOf: url),
            var activity = try? Self.decoder.decode(GateActivity.self, from: data)
        else { return GateActivity() }
        activity.markInterrupted()
        return activity
    }

    public func save(_ activity: GateActivity) throws {
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        try Self.encoder.encode(activity).write(to: url, options: .atomic)
        try FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: url.path)
    }

    static let encoder: JSONEncoder = {
        let e = JSONEncoder()
        e.dateEncodingStrategy = .iso8601
        return e
    }()

    static let decoder: JSONDecoder = {
        let d = JSONDecoder()
        d.dateDecodingStrategy = .iso8601
        return d
    }()
}
