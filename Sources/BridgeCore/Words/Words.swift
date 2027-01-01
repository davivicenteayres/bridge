public enum Words {
    public static func list(_ names: [String]) -> String {
        guard let last = names.last, names.count > 1 else { return names.first ?? "" }
        return Lists.and(head: names.dropLast().joined(separator: ", "), last: last)
    }

    static func subject(_ names: [String]) -> String {
        list(names.enumerated().map { $0.offset == 0 ? Lists.theFirst(name: $0.element) : Lists.the(name: $0.element) })
    }

    static func owners(_ names: [String]) -> String { list(names.map { Lists.ofThe(name: $0) }) }

    public static func place(_ computer: String) -> String { computer == "Mac" ? Places.mac : computer }
}
