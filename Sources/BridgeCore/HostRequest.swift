import Foundation

public struct HostLanding: Sendable, Equatable, Codable {
    public let name: String
    public let preset: String
    public let project: String?

    public init(name: String, preset: String, project: String? = nil) {
        self.name = name
        self.preset = preset
        self.project = project
    }
}

public struct HostOpening: Sendable, Equatable, Codable {
    public let preset: String
    public let project: String?
    public let name: String
    public let message: String

    public init(preset: String, project: String? = nil, name: String = "", message: String = "") {
        self.preset = preset
        self.project = project
        self.name = name
        self.message = message
    }
}

public enum HostRequest: Sendable, Equatable {
    case agents(on: HostMachine)
    case stop(on: HostMachine, agent: String)
    case open(on: HostMachine, HostOpening)
    case say(on: HostMachine, agent: String, text: String)
    case sendAway(to: HostMachine, agent: String, HostLanding)
    case bringHere(from: HostMachine, agent: String, HostLanding)
    case turnOnHere(agent: String)
    case cancelComing(crossing: String)
    case crossings
    case setUnreadableAside

    public var machine: HostMachine? {
        switch self {
        case .agents(let machine), .stop(let machine, _), .open(let machine, _), .say(let machine, _, _),
            .sendAway(let machine, _, _), .bringHere(let machine, _, _):
            machine
        case .turnOnHere, .cancelComing, .crossings, .setUnreadableAside: nil
        }
    }

    func isAsked(by order: HostOrder) -> Bool {
        guard order.to == machine else { return false }
        switch (self, order.action) {
        case (.agents, .agents): return order.data.isEmpty
        case (.stop(_, let agent), .stop): return isSame(HostWhich(agent: agent), order)
        case (.open(_, let opening), .open): return isSame(opening, order)
        case (.say(_, let agent, let text), .message): return isSame(HostSaying(agent: agent, text: text), order)
        case (.sendAway(_, let agent, let landing), .move):
            guard case .take(let taking) = read(HostMoving.self, order) else { return false }
            return bytes(taking) == bytes(HostTaking(agent: agent, landing: landing))
        case (.bringHere(_, let agent, _), .move):
            guard case .give(let giving) = read(HostMoving.self, order) else { return false }
            return bytes(giving) == bytes(HostWhich(agent: agent))
        default: return false
        }
    }

    private func read<T: Decodable>(_ type: T.Type, _ order: HostOrder) -> T? {
        try? JSONDecoder().decode(type, from: Data(order.data.utf8))
    }

    private func isSame<T: Codable>(_ asked: T, _ order: HostOrder) -> Bool {
        guard let read = read(T.self, order), let read = bytes(read) else { return false }
        return read == bytes(asked)
    }

    private func bytes(_ value: some Encodable) -> Data? {
        let encoder = JSONEncoder()
        encoder.outputFormatting = .sortedKeys
        return try? encoder.encode(value)
    }
}

struct HostWhich: Codable {
    let agent: String
}

struct HostSaying: Codable {
    let agent: String
    let text: String
}

private struct HostTaking: Codable {
    let agent: String
    let landing: HostLanding
}

private enum HostMoving: Decodable {
    case give(HostWhich)
    case take(HostTaking)

    private enum CodingKeys: CodingKey {
        case give, take
    }

    init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        guard container.allKeys.count == 1, let key = container.allKeys.first else {
            throw DecodingError.dataCorrupted(.init(codingPath: container.codingPath, debugDescription: "not one move"))
        }
        switch key {
        case .give: self = .give(try container.decode(HostWhich.self, forKey: .give))
        case .take: self = .take(try container.decode(HostTaking.self, forKey: .take))
        }
    }
}

extension HostRequest: Encodable {
    private struct Name: CodingKey {
        let stringValue: String
        var intValue: Int? { nil }

        init(_ name: String) { stringValue = name }
        init?(stringValue: String) { self.init(stringValue) }
        init?(intValue: Int) { nil }
    }

    public func encode(to encoder: any Encoder) throws {
        func inside(_ name: String, _ fill: (inout KeyedEncodingContainer<Name>) throws -> Void) throws {
            var outer = encoder.container(keyedBy: Name.self)
            var fields = outer.nestedContainer(keyedBy: Name.self, forKey: Name(name))
            try fill(&fields)
        }
        func alone(_ name: String) throws {
            var container = encoder.singleValueContainer()
            try container.encode(name)
        }
        switch self {
        case .agents(let machine):
            try inside("agents") { try $0.encode(machine, forKey: Name("on")) }
        case .stop(let machine, let agent):
            try inside("stop") {
                try $0.encode(machine, forKey: Name("on"))
                try $0.encode(HostWhich(agent: agent), forKey: Name("agent"))
            }
        case .open(let machine, let opening):
            try inside("open") {
                try $0.encode(machine, forKey: Name("on"))
                try $0.encode(opening, forKey: Name("opening"))
            }
        case .say(let machine, let agent, let text):
            try inside("say") {
                try $0.encode(machine, forKey: Name("on"))
                try $0.encode(HostSaying(agent: agent, text: text), forKey: Name("saying"))
            }
        case .sendAway(let machine, let agent, let landing):
            try inside("sendAway") {
                try $0.encode(machine, forKey: Name("to"))
                try $0.encode(agent, forKey: Name("agent"))
                try $0.encode(landing, forKey: Name("landing"))
            }
        case .bringHere(let machine, let agent, let landing):
            try inside("bringHere") {
                try $0.encode(machine, forKey: Name("from"))
                try $0.encode(agent, forKey: Name("agent"))
                try $0.encode(landing, forKey: Name("landing"))
            }
        case .turnOnHere(let agent):
            try inside("turnOnHere") { try $0.encode(agent, forKey: Name("agent")) }
        case .cancelComing(let crossing):
            try inside("cancelComing") { try $0.encode(crossing, forKey: Name("crossing")) }
        case .crossings: try alone("crossings")
        case .setUnreadableAside: try alone("setUnreadableAside")
        }
    }
}
