public enum DemoTheme: String, Sendable, Equatable, CaseIterable {
    case light, dark

    public var flag: String { "--demo-\(rawValue)" }

    public static func from(_ arguments: [String], demo: Bool) -> DemoTheme? {
        guard demo else { return nil }
        return allCases.last { arguments.contains($0.flag) }
    }
}
