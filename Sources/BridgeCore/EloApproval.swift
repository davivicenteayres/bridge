import CryptoKit
import Foundation

extension Elo {
    public struct Line: Sendable, Equatable {
        public var name: String
        public var value: String

        public init(_ name: String, _ value: String) {
            self.name = name
            self.value = value
        }

        public var text: String { "\(name):\(value)" }
    }

    public struct Checked: Sendable, Equatable {
        public var summary: [String]
        public var signed: [Line]
        public var message: String?
        public var folder: String?
        public var holds: [String]?

        public init(summary: [String], signed: [Line] = [], message: String? = nil, folder: String? = nil, holds: [String]? = nil) {
            self.summary = summary
            self.signed = signed
            self.message = message
            self.folder = folder
            self.holds = holds
        }
    }
}

public enum EloApproval {
    public static let header = "kiwibridge-elo-action-v1"
    public static let nonceLifetime: TimeInterval = 120
    public static let maxOpenNonces = 8

    public static func args(of command: Elo.Command) -> [Elo.Line] {
        let lines: [Elo.Line]
        switch command {
        case .sessionStart(let start):
            lines =
                [Elo.Line("preset", start.preset), folderLine(start.project), messageLine(start.message)]
                + (start.name.map { [Elo.Line("name", $0)] } ?? [])
        case .sessionStop(let session), .crossingToWindows(let session), .crossingToMac(let session):
            lines = [Elo.Line("session", session)]
        case .sessionMessage(let said):
            lines = [Elo.Line("session", said.session), messageLine(said.message)]
        case .crossingToWindowsBatch(let sessions):
            lines = [Elo.Line("sessions", sessions.joined(separator: ","))]
        case .buildApprove(let request), .buildDeny(let request):
            lines = [Elo.Line("request", request)]
        case .macPark(let now):
            lines = now.map { [Elo.Line("now", $0 ? "true" : "false")] } ?? []
        case .macResume, .macStatus, .macSessions, .macSeats, .macPresets, .macHistory, .macStuck, .macSettings, .buildPending, .eloChallenge,
            .eloPing, .eloPair, .eloComputer:
            lines = []
        }
        return lines.sorted { Array($0.name.utf8).lexicographicallyPrecedes(Array($1.name.utf8)) }
    }

    static func folderLine(_ project: String?) -> Elo.Line {
        project.map { Elo.Line("project", $0) } ?? Elo.Line("folder", "default")
    }

    static func messageLine(_ message: String?) -> Elo.Line {
        message.map { Elo.Line("message.sha256", sha256Hex($0)) } ?? Elo.Line("message", "none")
    }

    public static func body(_ command: Elo.Command, checked: Elo.Checked) -> String? {
        let lines = [Elo.Line("action", command.action.rawValue)] + args(of: command) + checked.signed
        guard lines.allSatisfy({ isClean($0.name) && isClean($0.value) }) else { return nil }
        return header + "\n" + lines.map { $0.text + "\n" }.joined()
    }

    static func isClean(_ text: String) -> Bool {
        !text.unicodeScalars.contains { CharacterSet.controlCharacters.contains($0) }
    }

    public static func text(body: String, nonce: String) -> String {
        body + "nonce:\(nonce)\n"
    }

    public static func newNonce() -> String {
        var generator = SystemRandomNumberGenerator()
        return base64URL(Data((0..<32).map { _ in UInt8.random(in: .min ... .max, using: &generator) }))
    }

    public static func base64URL(_ data: Data) -> String {
        data.base64EncodedString().replacingOccurrences(of: "+", with: "-").replacingOccurrences(of: "/", with: "_")
            .replacingOccurrences(of: "=", with: "")
    }

    static func sha256Hex(_ text: String) -> String {
        SHA256.hash(data: Data(text.utf8)).map { String(format: "%02x", $0) }.joined()
    }
}

public struct EloNonces: Sendable {
    struct Open: Sendable {
        var nonce: String
        var body: String
        var folder: String?
        var holds: [String]?
        var issuedAt: Date
    }

    private var open: [Open] = []

    public init() {}

    public var count: Int { open.count }

    public mutating func issue(
        for body: String, folder: String? = nil, holds: [String]? = nil, at now: Date, nonce: String = EloApproval.newNonce()
    ) -> String {
        open.append(Open(nonce: nonce, body: body, folder: folder, holds: holds, issuedAt: now))
        if open.count > EloApproval.maxOpenNonces { open.removeFirst(open.count - EloApproval.maxOpenNonces) }
        return nonce
    }

    public mutating func dropIfMoved(_ nonce: String, checked: Elo.Checked) -> Elo.Failure? {
        guard let index = open.firstIndex(where: { $0.nonce == nonce }) else { return nil }
        let asked = open[index]
        guard asked.folder != checked.folder || asked.holds != checked.holds else { return nil }
        open.remove(at: index)
        return asked.folder != checked.folder ? EloSessionRules.standardMoved : EloSessionRules.agentChanged
    }

    public mutating func spend(_ nonce: String, for body: String, at now: Date) -> Bool {
        guard let index = open.firstIndex(where: { $0.nonce == nonce }) else { return false }
        let found = open.remove(at: index)
        let age = now.timeIntervalSince(found.issuedAt)
        return found.body.utf8.elementsEqual(body.utf8) && age >= 0 && age <= EloApproval.nonceLifetime
    }
}
