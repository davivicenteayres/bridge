import BridgeCore
import Foundation

enum Format {
    static let clock = Locale(identifier: "pt_BR")
    static var locale: Locale { Language.now.locale }

    static func gb(_ bytes: UInt64) -> String {
        let value = Double(bytes) / 1_073_741_824
        return value.formatted(.number.precision(.fractionLength(1)).locale(locale)) + " GB"
    }

    static func gbWhole(_ bytes: UInt64) -> String {
        let value = Double(bytes) / 1_073_741_824
        return value.formatted(.number.precision(.fractionLength(0)).locale(locale)) + " GB"
    }

    static func running(_ seconds: Int?) -> String {
        guard let s = seconds else { return "–" }
        switch s {
        case ..<60: return Words.Times.now
        case ..<3600: return "\(s / 60) min"
        case ..<86400:
            let m = s % 3600 / 60
            return m == 0 ? "\(s / 3600) h" : "\(s / 3600) h \(m) min"
        default: return "\(s / 86400) d \(s % 86400 / 3600) h"
        }
    }

    static func ago(_ date: Date, now: Date = Date()) -> String {
        let s = Int(now.timeIntervalSince(date))
        return s < 5 ? Words.Times.now : Words.Times.ago(time: s < 60 ? "\(s) s" : running(s))
    }

    static func day(_ date: Date, now: Date = Date()) -> String {
        let cal = Calendar.current
        let time = date.formatted(.dateTime.hour(.twoDigits(amPM: .omitted)).minute(.twoDigits).locale(clock))
        if cal.isDate(date, inSameDayAs: now) { return Words.Times.today(time: time) }
        if let y = cal.date(byAdding: .day, value: -1, to: now), cal.isDate(date, inSameDayAs: y) { return Words.Times.yesterday(time: time) }
        return date.formatted(.dateTime.weekday(.abbreviated).day().month(.abbreviated).locale(locale)) + " \(time)"
    }

    static func span(_ from: Date, _ to: Date) -> String { running(Int(to.timeIntervalSince(from))) }

    static func duration(_ seconds: Double) -> String {
        let s = max(0, Int(seconds.rounded()))
        switch s {
        case ..<60: return "\(s) s"
        case ..<3600: return s % 60 == 0 ? "\(s / 60) min" : "\(s / 60) min \(s % 60) s"
        default: return "\(s / 3600) h \(s % 3600 / 60) min"
        }
    }

    static func plural(_ n: Int, _ one: String, _ many: String) -> String { "\(n) \(n == 1 ? one : many)" }

    static func tokens(_ n: Int) -> String { n >= 1_000_000 && n % 1_000_000 == 0 ? Format.plural(n / 1_000_000, "milhão", "milhões") : "\(n / 1000) mil" }

    static func homeRelative(_ path: String) -> String {
        let home = FileManager.default.homeDirectoryForCurrentUser.path
        return path == home || path.hasPrefix(home + "/") ? "~" + path.dropFirst(home.count) : path
    }
}
