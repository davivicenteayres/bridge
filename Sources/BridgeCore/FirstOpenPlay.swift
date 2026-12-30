import Foundation

public struct FirstOpenAsked: Equatable, Sendable {
    public enum Part: String, Sendable { case login, film }

    public var part: Part
    public var at: Double?

    public init(part: Part, at: Double? = nil) {
        self.part = part
        self.at = at
    }

    public static func from(_ arguments: [String], demo: Bool) -> FirstOpenAsked? {
        func word(_ flag: String) -> String? {
            guard let i = arguments.firstIndex(of: flag), i + 1 < arguments.count else { return nil }
            return arguments[i + 1]
        }
        guard demo, let part = word("--demo-first-open").flatMap(Part.init(rawValue:)) else { return nil }
        let at = word("--demo-first-open-at").flatMap(Double.init).flatMap { (0...600).contains($0) ? $0 : nil }
        return FirstOpenAsked(part: part, at: at)
    }
}

public struct FirstOpenClock: Equatable, Sendable {
    public private(set) var elapsed = 0.0
    private var last: Date?

    public init() {}

    public mutating func tick(_ now: Date) {
        if let last { elapsed += max(0, now.timeIntervalSince(last)) }
        last = now
    }

    public mutating func pause() {
        last = nil
    }
}
