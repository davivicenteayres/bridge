import Foundation

public enum BridgeVersion {
    public static var ours: String { Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "dev" }

    private static let first = Date(timeIntervalSince1970: 1_767_225_600)

    public static func line(_ version: String) -> String {
        guard let parts = version.wholeMatch(of: /0\.([0-9]{1,5})\.([0-9]{1,4})/), let day = Double(parts.1), let minute = Int(parts.2), minute < 1440
        else { return Words.SettingsPage.version(version: version) }
        var words = Date.FormatStyle(date: .long, time: .omitted, locale: Language.now.locale)
        words.timeZone = .gmt
        return Words.SettingsPage.versionOf(day: first.addingTimeInterval(day * 86_400).formatted(words), version: version)
    }
}
