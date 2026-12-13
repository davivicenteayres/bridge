import Foundation

/// What an agent is there to do. It decides the preset it was born from and the character it wears
/// (the same roles as the Channels personalities).
public enum AgentRole: String, Sendable, Codable, CaseIterable {
    case lead
    case builder
    case reviewer
    case bugHunter = "bug-hunter"
    case explorer
    case releaser

    /// The preset's name, as the screens show it.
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

    /// One word typed after `ccd`, or a Rex tab name: `builder`, `rev`, `b1`, `exp3`, `lead`.
    /// The same rules as `ccd` in `~/.zshrc`: single letters only count with a number (`b1`, never `b`),
    /// numbers go from 1 to 20, and the lead takes no number.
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

    /// The role of an agent started with `ccd ARGS` in a tab called `tab`. The words win over the tab,
    /// since `-n NAME` renames the tab without changing the role.
    public static func of(args: String, tab: String?) -> AgentRole? {
        var skip = false
        for word in args.split(whereSeparator: \.isWhitespace) {
            if skip { skip = false; continue }
            let bare = word.drop { $0 == "-" }.lowercased()
            if ["n", "name", "nome"].contains(bare) { skip = true; continue }
            if let role = AgentRole(word: String(bare)) { return role }
        }
        return tab.flatMap { AgentRole(word: $0) }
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
    /// The role it was started with, when the words after `ccd` or the Rex tab say so.
    public var role: AgentRole? { AgentRole.of(args: args, tab: rexWindow) }

    /// What to call it on screen: the Rex tab (`b1`), else the first word after `ccd`.
    public var name: String {
        if let tab = rexWindow, !tab.isEmpty { return tab }
        return args.split(whereSeparator: \.isWhitespace).first.map(String.init) ?? "agente"
    }
}
