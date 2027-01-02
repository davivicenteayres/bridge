import Foundation

public enum AgentRole: String, Sendable, Codable, CaseIterable {
    case lead
    case builder
    case reviewer
    case bugHunter = "bug-hunter"
    case explorer
    case releaser

    public var presetName: String {
        switch self {
        case .lead: "Lead"
        case .builder: "Builder"
        case .reviewer: "Reviewer"
        case .bugHunter: "Bug hunter"
        case .explorer: "Explorer"
        case .releaser: "Releaser"
        }
    }

    public init?(word: String) {
        let w = word.lowercased()
        if w == "lead" { self = .lead; return }
        if w.count > 1, let role = Self.persona(w) { self = role; return }
        let digits = w.reversed().prefix { $0.isASCII && $0.isNumber }.count
        guard digits > 0, digits < w.count, let number = Int(w.suffix(digits)), (1...20).contains(number),
            let role = Self.persona(String(w.dropLast(digits)))
        else { return nil }
        self = role
    }

    public init?(name: String) {
        let words = name.split(omittingEmptySubsequences: false) { "-_ ".contains($0) }.map(String.init)
        guard let last = words.last else { return nil }
        let isNumber = words.count > 1 && last.allSatisfy { $0.isASCII && $0.isNumber }
        let word = isNumber ? words[words.count - 2] + last : last
        guard let role = AgentRole(word: name) ?? AgentRole(word: word) else { return nil }
        self = role
    }

    public static func of(args: String, tab: String?) -> AgentRole? {
        var skip = false
        for word in args.split(whereSeparator: \.isWhitespace) {
            if skip { skip = false; continue }
            let bare = word.drop { $0 == "-" }.lowercased()
            if ["n", "name", "nome"].contains(bare) { skip = true; continue }
            if let role = AgentRole(word: String(bare)) { return role }
        }
        return tab.flatMap { AgentRole(name: $0) }
    }

    private static func persona(_ word: String) -> AgentRole? {
        switch word {
        case "builder", "construtor", "b": .builder
        case "reviewer", "revisor", "revs", "rev", "reavy", "r": .reviewer
        case "bug", "buggy", "bughunter", "bug-hunter", "bug_hunter", "hunter", "h": .bugHunter
        case "explorer", "explorador", "exp", "e": .explorer
        case "releaser", "rel", "rele", "release", "lançador", "lancador": .releaser
        default: nil
        }
    }
}

extension Agent {
    public var role: AgentRole? { AgentRole.of(args: args, tab: sessionName) }

    public var needsPerson: Bool { shown == .needsYou }

    public var isResting: Bool {
        switch shown {
        case .ready, .leftWaiting, .asleep, .stopped, .failed: true
        case .working, .waiting, .needsYou, .unknown, nil: false
        }
    }

    public var name: String {
        if let tab = sessionName, !tab.isEmpty { return tab }
        return args.split(whereSeparator: \.isWhitespace).first.map(String.init) ?? Words.OpeningRefused.nameless
    }
}
