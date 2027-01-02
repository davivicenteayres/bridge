import Foundation

public enum ThemeMode: String, CaseIterable, Sendable {
    case system
    case dark
    case light
}

public struct ThemeChoice: Equatable, Sendable {
    public static let modeKey = "theme.mode"
    public static let darkKey = "theme.dark"
    public static let lightKey = "theme.light"
    public static let demoFlag = "--demo-color-theme"

    public var mode: ThemeMode
    public var dark: String
    public var light: String

    public init(mode: ThemeMode = .system, dark: String = ThemeBook.bridgeID, light: String = ThemeBook.bridgeID) {
        self.mode = mode
        self.dark = Self.id(dark)
        self.light = Self.id(light)
    }

    public init(mode: String?, dark: String?, light: String?) {
        self.init(
            mode: mode.flatMap(ThemeMode.init(rawValue:)) ?? .system,
            dark: dark ?? ThemeBook.bridgeID,
            light: light ?? ThemeBook.bridgeID)
    }

    public static func offered(in book: ThemeBook, side: ThemeSide) -> [ColorTheme] {
        book.themes.filter { $0.appearance == side }
    }

    public func save(_ defaults: UserDefaults = .standard) {
        defaults.set(mode.rawValue, forKey: Self.modeKey)
        defaults.set(dark, forKey: Self.darkKey)
        defaults.set(light, forKey: Self.lightKey)
    }

    public static func read(_ defaults: UserDefaults = .standard) -> ThemeChoice {
        ThemeChoice(
            mode: defaults.string(forKey: modeKey), dark: defaults.string(forKey: darkKey), light: defaults.string(forKey: lightKey))
    }

    public static func demo(_ arguments: [String]) -> ThemeChoice {
        guard let flag = arguments.lastIndex(of: demoFlag), arguments.indices.contains(flag + 1) else { return ThemeChoice() }
        let id = arguments[flag + 1]
        return ThemeChoice(dark: id, light: id)
    }

    static func id(_ raw: String) -> String {
        ThemeBook.isThemeID(raw) ? raw : ThemeBook.bridgeID
    }

    public func side(system: ThemeSide) -> ThemeSide {
        switch mode {
        case .system: system
        case .dark: .dark
        case .light: .light
        }
    }

    public func theme(in book: ThemeBook, side: ThemeSide) -> ColorTheme? {
        guard let theme = book.theme(side == .dark ? dark : light), theme.appearance == side else { return nil }
        return theme
    }
}

public struct ThemeRGBA: Equatable, Sendable {
    public let red: Double
    public let green: Double
    public let blue: Double
    public let alpha: Double

    public init(red: Double, green: Double, blue: Double, alpha: Double = 1) {
        self.red = red
        self.green = green
        self.blue = blue
        self.alpha = alpha
    }

    public init?(_ text: String) {
        if ThemeBook.isHex(text) {
            guard let value = Int(text.dropFirst(), radix: 16) else { return nil }
            self.init(
                red: Double((value >> 16) & 0xFF) / 255, green: Double((value >> 8) & 0xFF) / 255, blue: Double(value & 0xFF) / 255)
            return
        }
        guard ThemeBook.isColor(text) else { return nil }
        let halves = text.dropFirst(4).dropLast().components(separatedBy: " / ")
        let channels = halves[0].split(separator: " ").compactMap { Double($0) }
        guard channels.count == 3, let alpha = Double(halves[1]) else { return nil }
        self.init(red: channels[0] / 255, green: channels[1] / 255, blue: channels[2] / 255, alpha: alpha)
    }
}

public struct ThemeTones: Equatable, Sendable {
    public let side: ThemeSide
    public let bg: ThemeRGBA
    public let card: ThemeRGBA
    public let ink: ThemeRGBA
    public let ink2: ThemeRGBA
    public let ink3: ThemeRGBA
    public let line: ThemeRGBA
    public let accent: ThemeRGBA
    public let onAccent: ThemeRGBA
    public let live: ThemeRGBA
    public let decide: ThemeRGBA
    public let alert: ThemeRGBA
    public let onLive: ThemeRGBA
    public let onAlert: ThemeRGBA
    public let liveText: ThemeRGBA
    public let decideText: ThemeRGBA
    public let alertText: ThemeRGBA
    public let backdrop: [ThemeRGBA]
    public let glow: ThemeRGBA

    public init?(_ theme: ColorTheme) {
        func color(_ token: String) -> ThemeRGBA? { theme.colors[token].flatMap(ThemeRGBA.init) }
        func derived(_ key: String) -> ThemeRGBA? { theme.derived[key].flatMap(ThemeRGBA.init) }
        guard let bg = color("bg"), let card = color("bg-2"), let ink = color("ink"), let ink2 = color("ink-2"),
            let ink3 = color("ink-3"), let line = color("line"), let accent = color("accent"), let live = color("live"),
            let decide = color("decide"), let alert = color("alert"), let onAccent = derived("on-accent"),
            let onLive = derived("on-live"), let onAlert = derived("on-alert"),
            let liveText = derived("live-text"), let decideText = derived("decide-text"), let alertText = derived("alert-text"),
            let blue = color("c-blue"), let violet = color("c-violet"), let pink = color("c-pink"), let green = color("c-green")
        else { return nil }
        side = theme.appearance
        self.bg = bg
        self.card = card
        self.ink = ink
        self.ink2 = ink2
        self.ink3 = ink3
        self.line = line
        self.accent = accent
        self.onAccent = onAccent
        self.live = live
        self.decide = decide
        self.alert = alert
        self.onLive = onLive
        self.onAlert = onAlert
        self.liveText = liveText
        self.decideText = decideText
        self.alertText = alertText
        backdrop = [blue, violet, pink]
        glow = green
    }
}
