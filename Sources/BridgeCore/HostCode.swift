import Foundation

public struct HostTree: Sendable, Equatable, Codable {
    public let text: String

    public init?(_ text: String) {
        guard text.utf8.count == 40, text.utf8.allSatisfy({ (48...57).contains($0) || (97...102).contains($0) }) else { return nil }
        self.text = text
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        guard let read = Self(try container.decode(String.self)) else {
            throw DecodingError.dataCorruptedError(in: container, debugDescription: "not a tree")
        }
        self = read
    }

    public func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        try container.encode(text)
    }
}

public struct HostCode: Sendable, Equatable, Decodable {
    private struct Offer: Decodable {
        let branch: String
    }

    private enum CodingKeys: CodingKey {
        case folder, offer, seen, new, moreNew, others, someoneElse, through
    }

    public let folder: String
    public let branch: String
    public let seen: HostTree
    public let new: [String]
    public let moreNew: Int
    public let others: Int
    public let someoneElse: Bool
    public let through: [HostMachine]

    public init(
        folder: String = "", branch: String, seen: HostTree, new: [String] = [], moreNew: Int = 0, others: Int = 0, someoneElse: Bool = false,
        through: [HostMachine] = []
    ) {
        self.folder = folder
        self.branch = branch
        self.seen = seen
        self.new = new
        self.moreNew = moreNew
        self.others = others
        self.someoneElse = someoneElse
        self.through = through
    }

    public init(from decoder: any Decoder) throws {
        let read = try decoder.container(keyedBy: CodingKeys.self)
        folder = try read.decode(String.self, forKey: .folder)
        branch = try read.decode(Offer.self, forKey: .offer).branch
        seen = try read.decode(HostTree.self, forKey: .seen)
        new = try read.decode([String].self, forKey: .new)
        moreNew = try read.decode(Int.self, forKey: .moreNew)
        others = try read.decode(Int.self, forKey: .others)
        someoneElse = try read.decode(Bool.self, forKey: .someoneElse)
        through = try read.decode([HostMachine].self, forKey: .through)
    }
}

public struct HostClaudeChange: Sendable, Equatable, Decodable {
    public enum Kind: String, Sendable, Decodable { case added, removed, edited }
    public enum Sign: String, Sendable, Decodable { case comes, goes, stays, skips }

    public struct Line: Sendable, Equatable, Decodable {
        public let sign: Sign
        public let text: String

        public init(_ sign: Sign, _ text: String = "") {
            self.sign = sign
            self.text = text
        }
    }

    public let path: String
    public let kind: Kind
    public let lines: [Line]
    public let come: Int
    public let go: Int
    public let isCut: Bool

    public init(path: String, kind: Kind, lines: [Line], come: Int, go: Int, isCut: Bool = false) {
        self.path = path
        self.kind = kind
        self.lines = lines
        self.come = come
        self.go = go
        self.isCut = isCut
    }
}

public struct HostOrdersAsked: Sendable, Equatable, Decodable {
    public let changes: [HostClaudeChange]
    public let secondsLeft: UInt64

    public init(changes: [HostClaudeChange], secondsLeft: UInt64) {
        self.changes = changes
        self.secondsLeft = secondsLeft
    }
}

public struct HostKeptAside: Sendable, Equatable, Decodable {
    public let crossing: String
    public let name: String?
    public let folder: String
    public let commit: HostTree

    public init(crossing: String, name: String?, folder: String, commit: HostTree) {
        self.crossing = crossing
        self.name = name
        self.folder = folder
        self.commit = commit
    }
}

public struct HostSeat: Sendable, Equatable, Decodable {
    public let channel: String
    public let handle: String
    public let release: String

    public init(channel: String, handle: String, release: String) {
        self.channel = channel
        self.handle = handle
        self.release = release
    }
}

public struct HostMute: Sendable, Equatable, Decodable {
    public let agent: String
    public let name: String?
    public let channel: String

    public init(agent: String, name: String?, channel: String) {
        self.agent = agent
        self.name = name
        self.channel = channel
    }
}
