import BuildGateCore
import Foundation

public struct GateRecord: Sendable, Equatable, Codable, Identifiable {
    public enum Phase: Sendable, Equatable, Codable {
        case checking
        case authorizingAgent
        case waitingForFinger
        case building
        case passed
        case failed
        case refused(String)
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
    public var request: BuildRequest?
    public var receivedAt: Date
    public var phase: Phase
    public var commit: Commit?
    public var argv: [String]?
    public var startedAt: Date?
    public var finishedAt: Date?
    public var exitCode: Int32?
    public var timedOut = false
    public var durationSeconds: Double?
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

    public var commandLine: String { argv?.joined(separator: " ") ?? request?.command ?? "?" }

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
        case "gameMode": "o Windows não respondeu"
        case "fetch": "não consegui trazer o commit do Windows"
        case "denied": "negado no Mac"
        default: code
        }
    }
}

public struct GateActivity: Sendable, Equatable, Codable {
    public private(set) var records: [GateRecord] = []

    public static let keep = 30
    public static let liveLines = 300
    public static let finalLines = BuildGateService.logTailLines

    public init(records: [GateRecord] = []) { self.records = records }

    public var current: GateRecord? { records.first { $0.phase.isActive } }
    public var activeCount: Int { records.count { $0.phase.isActive } }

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
                $0.commit = .init(
                    sha: commit.sha, subject: BuildGateService.oneLine(commit.subject, max: 120),
                    author: BuildGateService.oneLine(commit.author, max: 40))
                $0.argv = argv
            }
            return false

        case .waitingForFinger(let channel, let seq, _):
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
            guard why != "format" else { return false }
            var record = GateRecord(channel: channel, seq: seq, from: "?", request: nil, receivedAt: date, phase: .refused(why))
            record.finishedAt = date
            records.insert(record, at: 0)
            trim()
            return true
        }
    }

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
