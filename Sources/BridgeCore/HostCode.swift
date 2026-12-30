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
        case offer, seen, new, moreNew, others, someoneElse
    }

    public let branch: String
    public let seen: HostTree
    public let new: [String]
    public let moreNew: Int
    public let others: Int
    public let someoneElse: Bool

    public init(branch: String, seen: HostTree, new: [String] = [], moreNew: Int = 0, others: Int = 0, someoneElse: Bool = false) {
        self.branch = branch
        self.seen = seen
        self.new = new
        self.moreNew = moreNew
        self.others = others
        self.someoneElse = someoneElse
    }

    public init(from decoder: any Decoder) throws {
        let read = try decoder.container(keyedBy: CodingKeys.self)
        branch = try read.decode(Offer.self, forKey: .offer).branch
        seen = try read.decode(HostTree.self, forKey: .seen)
        new = try read.decode([String].self, forKey: .new)
        moreNew = try read.decode(Int.self, forKey: .moreNew)
        others = try read.decode(Int.self, forKey: .others)
        someoneElse = try read.decode(Bool.self, forKey: .someoneElse)
    }
}

public struct HostClaudeChange: Sendable, Equatable, Decodable {
    public struct Side: Sendable, Equatable, Decodable {
        public let text: String
        public let isCut: Bool

        public init(text: String, isCut: Bool = false) {
            self.text = text
            self.isCut = isCut
        }
    }

    public let path: String
    public let was: Side?
    public let now: Side?

    public init(path: String, was: Side?, now: Side?) {
        self.path = path
        self.was = was
        self.now = now
    }
}
