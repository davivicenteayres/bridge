import Foundation

public struct FirstOpenBook: Decodable, Equatable, Sendable {
    public struct Entry: Decodable, Equatable, Sendable {
        public let dark: String
        public let light: String
        public let theme: String?
    }

    public static let fileName = "first-open"

    public let colors: [String: Entry]

    public init(colors: [String: Entry] = [:]) {
        self.colors = colors
    }

    public static func load(_ url: URL?) -> FirstOpenBook {
        guard let url, let data = try? Data(contentsOf: url) else { return FirstOpenBook() }
        return (try? JSONDecoder().decode(FirstOpenBook.self, from: data)) ?? FirstOpenBook()
    }

    public func color(_ tint: FirstOpen.Tint, side: ThemeSide, theme: ColorTheme? = nil) -> ThemeRGBA? {
        guard let entry = colors[tint.rawValue] else { return nil }
        let themed = entry.theme.flatMap { theme?.colors[$0] }
        return ThemeRGBA(themed ?? (side == .dark ? entry.dark : entry.light))
    }
}
