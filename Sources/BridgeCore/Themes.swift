import Foundation

public enum ThemeSide: String, Decodable, Sendable {
    case dark
    case light
}

public struct ColorTheme: Decodable, Equatable, Sendable {
    public let id: String
    public let name: String
    public let appearance: ThemeSide
    public let colors: [String: String]
    public let derived: [String: String]

    public var onAccent: String? { derived["on-accent"] }

    public func pillText(_ state: ThemeState) -> String? { derived["\(state.rawValue)-text"] }
}

public enum ThemeState: String, CaseIterable, Sendable {
    case live
    case decide
    case alert
}

public struct ThemeBook: Decodable, Equatable, Sendable {
    public struct LeftOut: Decodable, Equatable, Sendable {
        public let id: String
        public let name: String
        public let why: String
    }

    public let tokens: [String]
    public let themes: [ColorTheme]
    public let left: [LeftOut]

    public static let fileName = "themes"
    public static let bridgeID = "bridge"
    public static let idMax = 64
    static let measured = ["bg", "bg-2", "ink", "ink-2", "ink-3", "accent", "live", "decide", "alert"]
    static let derivedKeys: Set<String> = ["on-accent", "on-live", "on-alert", "live-text", "decide-text", "alert-text"]

    public init(tokens: [String] = [], themes: [ColorTheme] = [], left: [LeftOut] = []) {
        self.tokens = tokens
        self.themes = themes
        self.left = left
    }

    enum CodingKeys: String, CodingKey {
        case tokens, themes, left
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        tokens = try container.decode([String].self, forKey: .tokens)
        themes = try container.decode([ColorTheme].self, forKey: .themes)
        left = try container.decodeIfPresent([LeftOut].self, forKey: .left) ?? []
    }

    public static func load(_ url: URL?) -> ThemeBook {
        guard let url, let data = try? Data(contentsOf: url) else { return ThemeBook() }
        return read(data) ?? ThemeBook()
    }

    public static func read(_ data: Data) -> ThemeBook? {
        guard let book = try? JSONDecoder().decode(ThemeBook.self, from: data), book.problem == nil else { return nil }
        return book
    }

    public var ids: [String] { themes.map(\.id) }

    public func theme(_ id: String?) -> ColorTheme? {
        guard let id, Self.isThemeID(id) else { return nil }
        return themes.first { $0.id == id }
    }

    static func isTokenName(_ token: String) -> Bool {
        !token.isEmpty && token.utf8.count <= 32
            && token.utf8.allSatisfy { (0x61...0x7A).contains($0) || (0x30...0x39).contains($0) || $0 == 0x2D }
    }

    public static func isThemeID(_ id: String) -> Bool {
        !id.isEmpty && id.utf8.count <= idMax
            && id.utf8.allSatisfy { (0x61...0x7A).contains($0) || (0x30...0x39).contains($0) || $0 == 0x2D }
    }

    static func isHex(_ color: String) -> Bool {
        let bytes = Array(color.utf8)
        return bytes.count == 7 && bytes[0] == 0x23
            && bytes.dropFirst().allSatisfy { (0x30...0x39).contains($0) || (0x61...0x66).contains($0) }
    }

    public static func isColor(_ color: String) -> Bool {
        if isHex(color) { return true }
        guard color.hasPrefix("rgb("), color.hasSuffix(")") else { return false }
        let inside = color.dropFirst(4).dropLast()
        let halves = inside.components(separatedBy: " / ")
        guard halves.count == 2 else { return false }
        let channels = halves[0].split(separator: " ", omittingEmptySubsequences: false)
        let byteOK =
            channels.count == 3
            && channels.allSatisfy { part in
                (1...3).contains(part.count) && part.allSatisfy(\.isASCII) && part.allSatisfy(\.isNumber) && (Int(part) ?? 256) <= 255
            }
        return byteOK && isAlpha(halves[1])
    }

    static func isAlpha(_ part: String) -> Bool {
        if part == "0" || part == "1" { return true }
        let digits = part.hasPrefix("0.") ? part.dropFirst(2) : part.hasPrefix(".") ? part.dropFirst(1) : nil
        guard let digits else { return false }
        return (1...4).contains(digits.count) && digits.allSatisfy { $0.isASCII && $0.isNumber }
    }

    var problem: String? {
        let tokenSet = Set(tokens)
        if tokenSet.count != tokens.count { return "um token se repete" }
        if let token = tokens.first(where: { !Self.isTokenName($0) }) { return "o token \(token) sai da forma" }
        if let missing = Self.measured.first(where: { !tokenSet.contains($0) }) { return "falta o token \(missing)" }
        var seen = Set<String>()
        for theme in themes {
            if let why = Self.problem(of: theme, tokens: tokenSet) { return "tema \(theme.id): \(why)" }
            if !seen.insert(theme.id).inserted { return "o tema \(theme.id) se repete" }
        }
        return nil
    }

    static func problem(of theme: ColorTheme, tokens: Set<String>) -> String? {
        if !isThemeID(theme.id) || theme.id == bridgeID { return "id fora da forma" }
        if theme.name.trimmingCharacters(in: .whitespaces).isEmpty { return "sem nome" }
        if Set(theme.colors.keys) != tokens { return "as cores não são os tokens do arquivo" }
        if let token = theme.colors.keys.sorted().first(where: { !isColor(theme.colors[$0] ?? "") }) { return "\(token) não é uma cor" }
        if let token = measured.first(where: { !isHex(theme.colors[$0] ?? "") }) { return "\(token) tem de ser #rrggbb" }
        if Set(theme.derived.keys) != derivedKeys { return "o derived não tem as seis cores" }
        if theme.derived.values.contains(where: { !isHex($0) }) { return "uma cor do derived não é #rrggbb" }
        return nil
    }
}
