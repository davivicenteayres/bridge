import Foundation

public enum Elo {
    public static func folderName(_ path: String) -> String {
        path.split(whereSeparator: { $0 == "/" || $0 == "\\" }).last.map(String.init) ?? ""
    }

    public static let sessionsUnread = "Não consegui ler os agentes do Mac."
    public static let historyUnread = "Não consegui ler parte do histórico do Mac."
    public static let warningsOnMac = "Ficaram avisos no Mac: abra a Ponte lá."

    public static let version = 1
    public static let maxLineBytes = 64 * 1024
    public static let maxBadLines = 3

    public enum Action: String, Sendable, CaseIterable, Encodable {
        case macStatus = "mac.status"
        case macSessions = "mac.sessions"
        case macSeats = "mac.seats"
        case macPresets = "mac.presets"
        case macHistory = "mac.history"
        case macStuck = "mac.stuck"
        case macSettings = "mac.settings"
        case buildPending = "build.pending"
        case eloChallenge = "elo.challenge"
        case eloPing = "elo.ping"
        case eloPair = "elo.pair"
        case eloComputer = "elo.computer"
        case sessionStart = "session.start"
        case sessionStop = "session.stop"
        case sessionMessage = "session.message"
        case macPark = "mac.park"
        case macResume = "mac.resume"
        case crossingToWindows = "crossing.toWindows"
        case crossingToMac = "crossing.toMac"
        case crossingToWindowsBatch = "crossing.toWindowsBatch"
        case buildApprove = "build.approve"
        case buildDeny = "build.deny"

        public var changesTheMac: Bool {
            switch self {
            case .macStatus, .macSessions, .macSeats, .macPresets, .macHistory, .macStuck, .macSettings, .buildPending, .eloChallenge, .eloPing,
                .eloPair, .eloComputer:
                false
            case .sessionStart, .sessionStop, .sessionMessage, .macPark, .macResume, .crossingToWindows, .crossingToMac, .crossingToWindowsBatch,
                .buildApprove,
                .buildDeny:
                true
            }
        }
    }

    public enum Code: String, Sendable, Equatable, Encodable {
        case badMessage = "bad_message"
        case badArgs = "bad_args"
        case unknownAction = "unknown_action"
        case notAllowed = "not_allowed"
        case notFound = "not_found"
        case busy
        case needsPerson = "needs_person"
        case failed
    }

    public struct Failure: Error, Sendable, Equatable, Encodable {
        public var code: Code
        public var message: String

        public init(_ code: Code, _ message: String) {
            self.code = code
            self.message = message
        }

        static let tooLong = Failure(.badMessage, "A linha passou de 64 KiB.")
        static let notJSON = Failure(.badMessage, "A linha não é uma mensagem do elo.")
        static let badID = Failure(.badMessage, "O id do pedido não tem uma forma que o Mac aceite.")
        static let badArgs = Failure(.badArgs, "Os dados do pedido não têm a forma dessa ação.")
        static let unknown = Failure(.unknownAction, "Essa ação não existe no elo.")
        static let notServed = Failure(.unknownAction, "Este Mac ainda não atende essa ação.")
        static let noApproval = Failure(.notAllowed, "Essa ação muda o Mac e precisa da aprovação pelo Windows Hello.")
        static let approvalOnRead = Failure(.badArgs, "Uma leitura não leva aprovação.")
        static let notGreeted = Failure(.badMessage, "Falta a apresentação do Windows.")
    }

    public struct Start: Sendable, Equatable, Decodable {
        public var preset: String
        public var project: String?
        public var name: String?
        public var message: String?

        public init(preset: String, project: String? = nil, name: String? = nil, message: String? = nil) {
            self.preset = preset
            self.project = project
            self.name = name
            self.message = message
        }

        public init(from decoder: any Decoder) throws {
            try Strict.only(["preset", "project", "name", "message"], in: decoder)
            let c = try decoder.container(keyedBy: Strict.Key.self)
            preset = try c.decode(String.self, forKey: "preset")
            project = c.contains("project") ? try c.decode(String.self, forKey: "project") : nil
            name = try c.decodeIfPresent(String.self, forKey: "name")
            message = c.contains("message") ? try c.decode(String.self, forKey: "message") : nil
        }

        var isWellFormed: Bool {
            Elo.isName(preset) && (project.map(Elo.isProject) ?? true) && (name.map(Elo.isName) ?? true)
                && (message.map { Elo.messageProblem($0) == nil } ?? true)
        }
    }

    public struct Said: Sendable, Equatable, Decodable {
        public var session: String
        public var message: String

        public init(session: String, message: String) {
            self.session = session
            self.message = message
        }

        public init(from decoder: any Decoder) throws {
            try Strict.only(["session", "message"], in: decoder)
            let c = try decoder.container(keyedBy: Strict.Key.self)
            session = try c.decode(String.self, forKey: "session")
            message = try c.decode(String.self, forKey: "message")
        }

        var isWellFormed: Bool { Elo.isSessionID(session) && Elo.messageProblem(message) == nil }
    }

    public struct Park: Sendable, Equatable, Decodable {
        public var now: Bool?

        public init(now: Bool?) { self.now = now }

        public init(from decoder: any Decoder) throws {
            try Strict.only(["now"], in: decoder)
            let c = try decoder.container(keyedBy: Strict.Key.self)
            now = c.contains("now") ? try c.decode(Bool.self, forKey: "now") : nil
        }
    }

    public struct Pair: Sendable, Equatable, Decodable {
        public var key: String
        public var publicKey: String

        public init(key: String, publicKey: String) {
            self.key = key
            self.publicKey = publicKey
        }

        public init(from decoder: any Decoder) throws {
            try Strict.only(["key", "publicKey"], in: decoder)
            let c = try decoder.container(keyedBy: Strict.Key.self)
            key = try c.decode(String.self, forKey: "key")
            publicKey = try c.decode(String.self, forKey: "publicKey")
        }

        var isWellFormed: Bool { Elo.isName(key) && Elo.isBase64(publicKey, max: 4096) }
    }

    public struct OfComputer: Sendable, Equatable, Codable {
        public var isKnown: Bool
        public var computer: String?

        public init(isKnown: Bool = true, computer: String?) { (self.isKnown, self.computer) = (isKnown, computer) }

        public init(from decoder: any Decoder) throws {
            try Strict.only(["computer"], in: decoder)
            let c = try decoder.container(keyedBy: Strict.Key.self)
            isKnown = c.contains("computer")
            computer = try c.decodeIfPresent(String.self, forKey: "computer")
        }

        public func encode(to encoder: any Encoder) throws {
            var c = encoder.container(keyedBy: Strict.Key.self)
            if isKnown { try c.encode(computer, forKey: "computer") }
        }

        var isWellFormed: Bool { computer.map { HostMachine($0) != nil } ?? true }
    }

    public struct Approval: Sendable, Equatable, Decodable {
        public var key: String
        public var nonce: String
        public var signature: String

        public init(key: String, nonce: String, signature: String) {
            self.key = key
            self.nonce = nonce
            self.signature = signature
        }

        public init(from decoder: any Decoder) throws {
            try Strict.only(["key", "nonce", "signature"], in: decoder)
            let c = try decoder.container(keyedBy: Strict.Key.self)
            key = try c.decode(String.self, forKey: "key")
            nonce = try c.decode(String.self, forKey: "nonce")
            signature = try c.decode(String.self, forKey: "signature")
        }

        var isWellFormed: Bool {
            Elo.isName(key) && nonce.wholeMatch(of: /[A-Za-z0-9_-]{43}/) != nil && Elo.isBase64(signature, max: 2048)
        }
    }

    public indirect enum Command: Sendable, Equatable {
        case macStatus, macSessions, macSeats, macPresets, macHistory, macStuck, macSettings, buildPending
        case eloChallenge(Command)
        case eloPing
        case eloPair(Pair)
        case eloComputer(OfComputer)
        case sessionStart(Start)
        case sessionStop(session: String)
        case sessionMessage(Said)
        case macPark(now: Bool?)
        case macResume
        case crossingToWindows(session: String)
        case crossingToMac(session: String)
        case crossingToWindowsBatch(sessions: [String])
        case buildApprove(request: String)
        case buildDeny(request: String)

        public var action: Action {
            switch self {
            case .macStatus: .macStatus
            case .macSessions: .macSessions
            case .macSeats: .macSeats
            case .macPresets: .macPresets
            case .macHistory: .macHistory
            case .macStuck: .macStuck
            case .macSettings: .macSettings
            case .buildPending: .buildPending
            case .eloChallenge: .eloChallenge
            case .eloPing: .eloPing
            case .eloPair: .eloPair
            case .eloComputer: .eloComputer
            case .sessionStart: .sessionStart
            case .sessionStop: .sessionStop
            case .sessionMessage: .sessionMessage
            case .macPark: .macPark
            case .macResume: .macResume
            case .crossingToWindows: .crossingToWindows
            case .crossingToMac: .crossingToMac
            case .crossingToWindowsBatch: .crossingToWindowsBatch
            case .buildApprove: .buildApprove
            case .buildDeny: .buildDeny
            }
        }
    }

    public struct Request: Sendable, Equatable {
        public var id: String
        public var command: Command
        public var approval: Approval?
    }

    public enum Incoming: Sendable, Equatable {
        case hello(bridge: String)
        case request(Request)
        case invalid(id: String?, Failure)
        case otherVersion
    }

    public static func parse(_ line: String) -> Incoming {
        let data = Data(line.utf8)
        guard data.count <= maxLineBytes else { return .invalid(id: nil, .tooLong) }
        let decoder = JSONDecoder()
        let head: Head
        do {
            head = try decoder.decode(Head.self, from: data)
        } catch {
            // Not even the envelope decodes: nothing in it can be trusted, not even the id.
            return .invalid(id: nil, .notJSON)
        }
        guard head.elo == version else { return .otherVersion }
        switch head.type {
        case "hello":
            return hello(data, decoder)
        case "request":
            guard let id = head.id, isRequestID(id) else { return .invalid(id: nil, .badID) }
            return request(id: id, data, decoder)
        default:
            return .invalid(id: head.id.flatMap { isRequestID($0) ? $0 : nil }, .notJSON)
        }
    }

    static func hello(_ data: Data, _ decoder: JSONDecoder) -> Incoming {
        do {
            let hello = try decoder.decode(HelloIn.self, from: data)
            guard hello.side == "windows", hello.bridge.wholeMatch(of: /[0-9A-Za-z.+-]{1,32}/) != nil else {
                return .invalid(id: nil, .notJSON)
            }
            return .hello(bridge: hello.bridge)
        } catch {
            // A hello with the wrong shape is a bad line like any other; the conversation counts it.
            return .invalid(id: nil, .notJSON)
        }
    }

    static func request(id: String, _ data: Data, _ decoder: JSONDecoder) -> Incoming {
        let head: RequestHead
        do {
            head = try decoder.decode(RequestHead.self, from: data)
        } catch {
            // The envelope had a request id but the rest is off: answer that id with bad_message.
            return .invalid(id: id, .notJSON)
        }
        guard let action = Action(rawValue: head.action) else { return .invalid(id: id, .unknown) }
        guard let command = command(action, data, decoder) else { return .invalid(id: id, startRefusal(action, data, decoder) ?? .badArgs) }
        let approval: Approval?
        do {
            approval = try decoder.decode(ApprovalField.self, from: data).approval
        } catch {
            // An approval that doesn't decode is the same as a forged one: refuse the request.
            return .invalid(id: id, .badArgs)
        }
        if let approval, !approval.isWellFormed { return .invalid(id: id, .badArgs) }
        if !action.changesTheMac, approval != nil { return .invalid(id: id, .approvalOnRead) }
        return .request(Request(id: id, command: command, approval: approval))
    }

    static func command(_ action: Action, _ data: Data, _ decoder: JSONDecoder) -> Command? {
        do {
            switch action {
            case .macStatus: return try none(data, decoder, .macStatus)
            case .macSessions: return try none(data, decoder, .macSessions)
            case .macSeats: return try none(data, decoder, .macSeats)
            case .macPresets: return try none(data, decoder, .macPresets)
            case .macHistory: return try none(data, decoder, .macHistory)
            case .macStuck: return try none(data, decoder, .macStuck)
            case .macSettings: return try none(data, decoder, .macSettings)
            case .buildPending: return try none(data, decoder, .buildPending)
            case .eloPing: return try none(data, decoder, .eloPing)
            case .macPark: return .macPark(now: try decoder.decode(Body<Park>.self, from: data).args.now)
            case .macResume: return try none(data, decoder, .macResume)
            case .sessionStop: return try session(data, decoder).map { .sessionStop(session: $0) }
            case .sessionMessage:
                let said = try decoder.decode(Body<Said>.self, from: data).args
                return said.isWellFormed ? .sessionMessage(said) : nil
            case .crossingToWindows: return try session(data, decoder).map { .crossingToWindows(session: $0) }
            case .crossingToMac: return try session(data, decoder).map { .crossingToMac(session: $0) }
            case .crossingToWindowsBatch: return try sessions(data, decoder).map { .crossingToWindowsBatch(sessions: $0) }
            case .buildApprove: return try request(data, decoder).map { .buildApprove(request: $0) }
            case .buildDeny: return try request(data, decoder).map { .buildDeny(request: $0) }
            case .sessionStart:
                let start = try decoder.decode(Body<Start>.self, from: data).args
                return start.isWellFormed ? .sessionStart(start) : nil
            case .eloPair:
                let pair = try decoder.decode(Body<Pair>.self, from: data).args
                return pair.isWellFormed ? .eloPair(pair) : nil
            case .eloComputer:
                let said = try decoder.decode(Body<OfComputer>.self, from: data).args
                return said.isWellFormed ? .eloComputer(said) : nil
            case .eloChallenge:
                let inner = try decoder.decode(Body<ChallengeArgs>.self, from: data).args
                guard let asked = Action(rawValue: inner.action), asked.changesTheMac else { return nil }
                let nested = try JSONEncoder().encode(Nested(action: inner.action, args: inner.args))
                return command(asked, nested, decoder).map { .eloChallenge($0) }
            }
        } catch {
            // Args that fail the strict decode are bad_args; the caller says so to the Windows.
            return nil
        }
    }

    static func none(_ data: Data, _ decoder: JSONDecoder, _ command: Command) throws -> Command {
        _ = try decoder.decode(Body<NoArgs>.self, from: data)
        return command
    }

    static func session(_ data: Data, _ decoder: JSONDecoder) throws -> String? {
        let id = try decoder.decode(Body<One>.self, from: data).args.value(for: "session")
        return id.flatMap { isSessionID($0) ? $0 : nil }
    }

    public static let maxBatch = 16

    static func sessions(_ data: Data, _ decoder: JSONDecoder) throws -> [String]? {
        let ids = try decoder.decode(Body<Many>.self, from: data).args.sessions
        guard (1...maxBatch).contains(ids.count), ids.allSatisfy(isSessionID), Set(ids).count == ids.count else { return nil }
        return ids
    }

    static func request(_ data: Data, _ decoder: JSONDecoder) throws -> String? {
        let id = try decoder.decode(Body<One>.self, from: data).args.value(for: "request")
        return id.flatMap { isRequestID($0) ? $0 : nil }
    }

    public static func isRequestID(_ text: String) -> Bool {
        text.wholeMatch(of: /[A-Za-z0-9_-]{1,64}/) != nil
    }

    public static func isSessionID(_ text: String) -> Bool {
        text.wholeMatch(of: /[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/) != nil
    }

    public static func isName(_ text: String) -> Bool {
        text.wholeMatch(of: /[A-Za-z0-9._-]{1,64}/) != nil && !text.hasPrefix("-") && !text.hasPrefix(".")
    }

    public static func isProject(_ text: String) -> Bool {
        let parts = text.split(separator: "/", omittingEmptySubsequences: false)
        return text.utf8.count <= 256 && (1...8).contains(parts.count) && parts.allSatisfy { isName(String($0)) }
    }

    public static func isFolder(_ text: String) -> Bool {
        guard text.hasPrefix("/"), text.utf8.count <= 1024 else { return false }
        guard !text.unicodeScalars.contains(where: { CharacterSet.controlCharacters.contains($0) }) else { return false }
        return !text.split(separator: "/").contains { $0 == ".." || $0 == "." }
    }

    static func isBase64(_ text: String, max: Int) -> Bool {
        text.utf8.count <= max && text.wholeMatch(of: /(?:[A-Za-z0-9+\/]{4})*(?:[A-Za-z0-9+\/]{2}==|[A-Za-z0-9+\/]{3}=)?/) != nil
            && !text.isEmpty
    }

    struct Head: Decodable {
        var elo: Int
        var type: String
        var id: String?
    }

    struct HelloIn: Decodable {
        var side: String
        var bridge: String

        init(from decoder: any Decoder) throws {
            try Strict.only(["elo", "type", "side", "bridge"], in: decoder)
            let c = try decoder.container(keyedBy: Strict.Key.self)
            side = try c.decode(String.self, forKey: "side")
            bridge = try c.decode(String.self, forKey: "bridge")
        }
    }

    struct RequestHead: Decodable {
        var action: String

        init(from decoder: any Decoder) throws {
            try Strict.only(["elo", "type", "id", "action", "args", "approval"], in: decoder)
            action = try decoder.container(keyedBy: Strict.Key.self).decode(String.self, forKey: "action")
        }
    }

    struct ApprovalField: Decodable {
        var approval: Approval?
    }

    struct Body<A: Decodable>: Decodable {
        var args: A
    }

    struct NoArgs: Decodable {
        init(from decoder: any Decoder) throws {
            try Strict.only([], in: decoder)
        }
    }

    struct One: Decodable {
        var values: [String: String]

        init(from decoder: any Decoder) throws {
            let c = try decoder.container(keyedBy: Strict.Key.self)
            guard c.allKeys.count == 1 else { throw Strict.extra(decoder) }
            var values: [String: String] = [:]
            for key in c.allKeys { values[key.stringValue] = try c.decode(String.self, forKey: key) }
            self.values = values
        }

        func value(for key: String) -> String? { values[key] }
    }

    struct Many: Decodable {
        var sessions: [String]

        init(from decoder: any Decoder) throws {
            try Strict.only(["sessions"], in: decoder)
            sessions = try decoder.container(keyedBy: Strict.Key.self).decode([String].self, forKey: "sessions")
        }
    }

    struct ChallengeArgs: Decodable {
        var action: String
        var args: Strict.Raw

        init(from decoder: any Decoder) throws {
            try Strict.only(["action", "args"], in: decoder)
            let c = try decoder.container(keyedBy: Strict.Key.self)
            action = try c.decode(String.self, forKey: "action")
            args = try c.decode(Strict.Raw.self, forKey: "args")
        }
    }

    struct Nested: Encodable {
        var action: String
        var args: Strict.Raw
    }
}

enum Strict {
    struct Key: CodingKey, ExpressibleByStringLiteral {
        var stringValue: String
        var intValue: Int? { nil }

        init(stringValue: String) { self.stringValue = stringValue }
        init?(intValue: Int) { nil }
        init(stringLiteral value: String) { stringValue = value }
    }

    static func only(_ allowed: Set<String>, in decoder: any Decoder) throws {
        let keys = try decoder.container(keyedBy: Key.self).allKeys
        guard keys.allSatisfy({ allowed.contains($0.stringValue) }) else { throw extra(decoder) }
    }

    static func extra(_ decoder: any Decoder) -> DecodingError {
        .dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "campo que a ação não tem"))
    }

    indirect enum Raw: Codable, Sendable, Equatable {
        case string(String)
        case number(Double)
        case bool(Bool)
        case null
        case array([Raw])
        case object([String: Raw])

        init(from decoder: any Decoder) throws {
            if let c = try? decoder.container(keyedBy: Key.self) {
                var object: [String: Raw] = [:]
                for key in c.allKeys { object[key.stringValue] = try c.decode(Raw.self, forKey: key) }
                self = .object(object)
                return
            }
            if var c = try? decoder.unkeyedContainer() {
                var array: [Raw] = []
                while !c.isAtEnd { array.append(try c.decode(Raw.self)) }
                self = .array(array)
                return
            }
            let c = try decoder.singleValueContainer()
            if c.decodeNil() {
                self = .null
            } else if let value = try? c.decode(Bool.self) {
                self = .bool(value)
            } else if let value = try? c.decode(Double.self) {
                self = .number(value)
            } else {
                self = .string(try c.decode(String.self))
            }
        }

        func encode(to encoder: any Encoder) throws {
            switch self {
            case .string(let value):
                var c = encoder.singleValueContainer()
                try c.encode(value)
            case .number(let value):
                var c = encoder.singleValueContainer()
                try c.encode(value)
            case .bool(let value):
                var c = encoder.singleValueContainer()
                try c.encode(value)
            case .null:
                var c = encoder.singleValueContainer()
                try c.encodeNil()
            case .array(let values):
                var c = encoder.unkeyedContainer()
                for value in values { try c.encode(value) }
            case .object(let values):
                var c = encoder.container(keyedBy: Key.self)
                for (key, value) in values { try c.encode(value, forKey: Key(stringValue: key)) }
            }
        }
    }
}
