import BridgeCore
import Foundation

enum Format {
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
        case ..<60: return Words.Times.justNow
        case ..<3600: return "\(s / 60) min"
        case ..<86400:
            let m = s % 3600 / 60
            return m == 0 ? "\(s / 3600) h" : "\(s / 3600) h \(m) min"
        default: return "\(s / 86400) d \(s % 86400 / 3600) h"
        }
    }

    static func ago(_ date: Date, now: Date = Date()) -> String {
        let s = Int(now.timeIntervalSince(date))
        return s < 5 ? Words.Times.justNow : Words.Times.ago(time: s < 60 ? "\(s) s" : running(s))
    }

    static func day(_ date: Date, now: Date = Date()) -> String {
        let cal = Calendar.current
        let time = Language.clock(date, cal)
        if cal.isDate(date, inSameDayAs: now) { return Words.Times.today(time: time) }
        if let y = cal.date(byAdding: .day, value: -1, to: now), cal.isDate(date, inSameDayAs: y) { return Words.Times.yesterday(time: time) }
        return date.formatted(.dateTime.weekday(.abbreviated).day().month(.abbreviated).locale(locale)) + " \(time)"
    }

    static func span(_ from: Date, _ to: Date) -> String {
        let seconds = Int(to.timeIntervalSince(from))
        return seconds < 60 ? Words.Times.underMinute : running(seconds)
    }

    static func duration(_ seconds: Double) -> String {
        let s = max(0, Int(seconds.rounded()))
        switch s {
        case ..<60: return "\(s) s"
        case ..<3600: return s % 60 == 0 ? "\(s / 60) min" : "\(s / 60) min \(s % 60) s"
        default: return "\(s / 3600) h \(s % 3600 / 60) min"
        }
    }

    static func plural(_ n: Int, _ one: String, _ many: String) -> String { "\(n) \(n == 1 ? one : many)" }

    static func tokens(_ n: Int) -> String { n == 1_000_000 ? Words.PresetBits.million : Words.PresetBits.thousands(tokens: "\(n / 1000)") }

    static func homeRelative(_ path: String) -> String {
        let home = FileManager.default.homeDirectoryForCurrentUser.path
        return path == home || path.hasPrefix(home + "/") ? "~" + path.dropFirst(home.count) : path
    }
}
