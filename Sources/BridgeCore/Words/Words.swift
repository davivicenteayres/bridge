public enum Words {
    public static func list(_ names: [String]) -> String {
        guard let last = names.last, names.count > 1 else { return names.first ?? "" }
        return Lists.and(head: names.dropLast().joined(separator: ", "), last: last)
    }

    public static func strong(_ said: String) -> String { "\u{E000}\(said)\u{E001}" }

    public static func parts(_ said: String) -> [(text: String, isStrong: Bool)] {
        said.split(separator: "\u{E000}", omittingEmptySubsequences: false).enumerated().flatMap { at, piece -> [(text: String, isStrong: Bool)] in
            guard at > 0, let end = piece.firstIndex(of: "\u{E001}") else { return [(String(piece), false)] }
            return [(String(piece[..<end]), true), (String(piece[piece.index(after: end)...]), false)]
        }
    }

    static func either(_ names: [String]) -> String {
        guard let last = names.last, names.count > 1 else { return names.first ?? "" }
        return Lists.or(head: names.dropLast().joined(separator: ", "), last: last)
    }

    static func subject(_ names: [String]) -> String {
        list(names.enumerated().map { $0.offset == 0 ? Lists.theFirst(name: $0.element) : Lists.the(name: $0.element) })
    }

    static func owners(_ names: [String]) -> String { list(names.map { Lists.ofThe(name: $0) }) }

    public static func place(_ computer: String) -> String { computer == "Mac" ? Places.mac : computer }
}
