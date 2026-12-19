import Foundation
import Testing

@testable import BridgeCore

@Suite struct ThemesTests {
    static let file = URL(filePath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        .appending(path: "Resources/\(ThemeBook.fileName).json")

    static let bundledIDs = [
        "channels-oled", "channels-dark", "channels-light", "abyssal-trench", "alpine-milk", "basalt-shore", "buttercream-diner",
        "cathode-amber", "charcoal-atelier", "cinder-peak", "coastal-linen", "cobalt-foundry", "ember-hollow", "glacier-mint",
        "heliotrope-haze", "ink-meridian", "ivory-gallery", "juniper-smoke", "lavender-postcard", "merino-dark", "merino-light",
        "midnight-tundra", "misty-forest", "moss-cathedral", "neon-arcade", "newsprint-fog", "nocturne-rose", "orchard-breeze",
        "oxblood-library", "peach-veranda", "petrol-lagoon", "phosphor-archive", "polar-aurora", "porcelain-morning",
        "roasted-umber", "saffron-nightfall", "silver-point-dark", "silver-point-light", "sonoran-dusk", "static-noir",
        "sunlit-parchment", "terracotta-noon", "velvet-dusk", "whitby-bay",
    ]

    let book = ThemeBook.load(Self.file)

    struct RawTheme: Codable {
        var id: String
        var name: String
        var appearance: String
        var colors: [String: String]
        var derived: [String: String]
    }

    struct RawBook: Codable {
        var tokens: [String]
        var themes: [RawTheme]
    }

    func edited(_ change: (inout RawBook) -> Void) throws -> Data {
        var raw = try JSONDecoder().decode(RawBook.self, from: Data(contentsOf: Self.file))
        raw.themes = Array(raw.themes.prefix(1))
        change(&raw)
        return try JSONEncoder().encode(raw)
    }

    @Test func theSwiftReadsTheSameThemesAsTheTauri() {
        #expect(book.tokens.count == 33)
        #expect(book.ids == Self.bundledIDs)
        #expect(book.left.isEmpty)
    }

    @Test func aThemeCarriesItsSideAndWhatFollowsFromItsColors() {
        let light = book.theme("channels-light")
        #expect(light?.name == "Channels Light")
        #expect(light?.appearance == .light)
        #expect(light?.onAccent == "#ffffff")
        #expect(light?.pillText(.live) == "#1f9352")
        #expect(light?.pillText(.decide) == "#a35a00")
        let dark = book.theme("channels-dark")
        #expect(dark?.appearance == .dark)
        #expect(dark?.onAccent == "#000000")
        #expect(dark?.pillText(.alert) == "#ff6259")
    }

    @Test func onlyAPlainKnownIDNamesATheme() {
        #expect(book.theme(ThemeBook.bridgeID) == nil)
        #expect(book.theme(nil) == nil)
        #expect(book.theme("gone-theme") == nil)
        #expect(book.theme("Channels-Dark") == nil)
        #expect(book.theme("../channels-dark") == nil)
        #expect(ThemeBook.isThemeID(String(repeating: "a", count: ThemeBook.idMax)))
        #expect(!ThemeBook.isThemeID(String(repeating: "a", count: ThemeBook.idMax + 1)))
        #expect(!ThemeBook.isThemeID(""))
        #expect(!ThemeBook.isThemeID("tema-é"))
        #expect(!ThemeBook.isThemeID("dark;color:red"))
    }

    @Test func aColorIsSixHexDigitsOrRgbWithAnAlpha() {
        for good in ["#18181b", "rgb(255 255 255 / 0.06)", "rgb(0 0 0 / 1)", "rgb(0 0 0 / .5)"] {
            #expect(ThemeBook.isColor(good), "\(good)")
        }
        for bad in [
            "#18181B", "#18181", "rgb(256 0 0 / 0.1)", "rgb(0 0 / 0.1)", "rgb(0 0 0 / 0.12345)", "rgb(0 0 0 / 2)", "red",
            "#000000;background:url(x)", "rgb(0 0 0 / 0.1)}", "rgb(0  0 0 / 0.1)", "rgb(٣ 0 0 / 0.1)",
        ] {
            #expect(!ThemeBook.isColor(bad), "\(bad)")
        }
    }

    @Test func aFileOutOfShapeReadsAsNothingWithTheReason() throws {
        let cases: [(Data, String)] = [
            (try edited { $0.themes[0].id = ThemeBook.bridgeID }, "id fora da forma"),
            (try edited { $0.themes[0].id = "Dark" }, "id fora da forma"),
            (try edited { $0.themes[0].name = " " }, "sem nome"),
            (try edited { $0.themes[0].colors["bg"] = nil }, "não são os tokens"),
            (try edited { $0.themes[0].colors["line"] = "red" }, "line não é uma cor"),
            (try edited { $0.themes[0].colors["ink"] = "rgb(0 0 0 / 1)" }, "ink tem de ser #rrggbb"),
            (try edited { $0.themes[0].derived["on-accent"] = nil }, "quatro cores"),
            (try edited { $0.themes[0].derived["live-text"] = "#FFF" }, "derived não é"),
            (try edited { $0.themes += $0.themes }, "se repete"),
            (try edited { $0.tokens = ["bg"] }, "falta o token"),
            (try edited { $0.tokens.append("x;y") }, "sai da forma"),
        ]
        for (data, reason) in cases {
            let decoded = try JSONDecoder().decode(ThemeBook.self, from: data)
            #expect(decoded.problem?.contains(reason) == true, "\(reason): \(decoded.problem ?? "nil")")
            #expect(ThemeBook.read(data) == nil)
        }
        #expect(ThemeBook.read(try edited { _ in }) != nil)
        #expect(ThemeBook.read(Data("{".utf8)) == nil)
        #expect(ThemeBook.load(nil) == ThemeBook())
    }
}
