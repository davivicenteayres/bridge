import Foundation
import Synchronization

public enum Language: String, Sendable, Codable, CaseIterable {
    case pt, en

    public static let system = "system"

    public static func speaks(saved: String?, hadBridge: Bool, preferred: [String]) -> Language {
        if let saved, let chosen = Language(rawValue: saved) { return chosen }
        if hadBridge, saved != system { return .pt }
        return preferred.lazy.compactMap { tag in
            tag.lowercased().split(whereSeparator: { $0 == "-" || $0 == "_" }).first.flatMap { Language(rawValue: String($0)) }
        }.first ?? .en
    }

    private static let spoken = Mutex(Language.pt)
    @TaskLocal private static var asked: Language?

    public static var now: Language { asked ?? spoken.withLock { $0 } }

    public static var home: Language { spoken.withLock { $0 } }

    public static func speak(_ language: Language) { spoken.withLock { $0 = language } }

    public static func answering<Answer>(
        in language: Language, isolation: isolated (any Actor)? = #isolation, _ answer: () async throws -> Answer
    ) async rethrows -> Answer {
        try await $asked.withValue(language, operation: answer, isolation: isolation)
    }

    public static func saying<Said>(in language: Language, _ say: () throws -> Said) rethrows -> Said {
        try $asked.withValue(language, operation: say)
    }

    public var locale: Locale { Locale(identifier: self == .pt ? "pt_BR" : "en_US") }

    public static func clock(_ at: Date, _ calendar: Calendar = .current) -> String {
        at.formatted(
            .verbatim(
                "\(hour: .twoDigits(clock: .twentyFourHour, hourCycle: .zeroBased)):\(minute: .twoDigits)", locale: now.locale,
                timeZone: calendar.timeZone, calendar: calendar))
    }

    public static func day(_ at: Date, _ calendar: Calendar = .current) -> String {
        at.formatted(Date.FormatStyle(locale: now.locale, calendar: calendar, timeZone: calendar.timeZone).day().month(.wide))
    }
}

public struct Said: Sendable, Equatable, Decodable {
    public let pt: String
    public let en: String

    public var now: String { Language.now == .pt ? pt : en }
    var isWhole: Bool { !pt.isEmpty && !en.isEmpty }

    func filled(_ words: [String: String]) -> String {
        var (out, rest) = ("", Substring(now))
        while let open = rest.firstIndex(of: "{"), let close = rest[open...].firstIndex(of: "}") {
            out += rest[..<open] + (words[String(rest[rest.index(after: open)..<close])] ?? "")
            rest = rest[rest.index(after: close)...]
        }
        return out + rest
    }
}

public struct SaidCount: Sendable, Equatable, Decodable {
    public let one: Said
    public let other: Said

    var isWhole: Bool { one.isWhole && other.isWhole }

    func filled(_ count: UInt64) -> String { (count == 1 ? one : other).filled(["count": String(count)]) }
}
