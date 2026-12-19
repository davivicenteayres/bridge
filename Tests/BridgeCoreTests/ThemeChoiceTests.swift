import Foundation
import Testing

@testable import BridgeCore

@Suite struct ThemeChoiceTests {
    let book = ThemeBook.load(ThemesTests.file)

    func defaults(_ values: [String: String]) -> UserDefaults {
        let name = "ThemeChoiceTests-\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: name) ?? .standard
        defaults.removePersistentDomain(forName: name)
        for (key, value) in values { defaults.set(value, forKey: key) }
        return defaults
    }

    @Test func nothingChosenIsTheBridgeLookOnBothSides() {
        let choice = ThemeChoice.read(defaults([:]))
        #expect(choice == ThemeChoice(mode: .system, dark: "bridge", light: "bridge"))
        #expect(choice.theme(in: book, side: .dark) == nil)
        #expect(choice.theme(in: book, side: .light) == nil)
    }

    @Test func eachSideKeepsItsOwnTheme() {
        let choice = ThemeChoice.read(
            defaults([ThemeChoice.darkKey: "channels-dark", ThemeChoice.lightKey: "channels-light", ThemeChoice.modeKey: "system"]))
        #expect(choice.theme(in: book, side: .dark)?.id == "channels-dark")
        #expect(choice.theme(in: book, side: .light)?.id == "channels-light")
    }

    @Test func anIDOutOfShapeOrUnknownFallsBackToTheBridgeWithoutAnError() {
        let choice = ThemeChoice.read(
            defaults([ThemeChoice.darkKey: "../channels-dark", ThemeChoice.lightKey: "no-such-theme", ThemeChoice.modeKey: "sepia"]))
        #expect(choice.dark == "bridge")
        #expect(choice.mode == .system)
        #expect(choice.theme(in: book, side: .dark) == nil)
        #expect(choice.theme(in: book, side: .light) == nil)
    }

    @Test func aThemeFromTheOtherSideIsNotUsed() {
        let choice = ThemeChoice(dark: "channels-light", light: "channels-dark")
        #expect(choice.theme(in: book, side: .dark) == nil)
        #expect(choice.theme(in: book, side: .light) == nil)
    }

    @Test func theModeDecidesTheSideAndSystemFollowsTheMac() {
        #expect(ThemeChoice(mode: .system).side(system: .light) == .light)
        #expect(ThemeChoice(mode: .system).side(system: .dark) == .dark)
        #expect(ThemeChoice(mode: .dark).side(system: .light) == .dark)
        #expect(ThemeChoice(mode: .light).side(system: .dark) == .light)
    }

    @Test func theDemoTakesTheThemeFromItsFlagAndNothingElse() {
        #expect(ThemeChoice.demo(["--demo", ThemeChoice.demoFlag, "channels-dark"]) == ThemeChoice(dark: "channels-dark", light: "channels-dark"))
        #expect(ThemeChoice.demo(["--demo", ThemeChoice.demoFlag]) == ThemeChoice())
        #expect(ThemeChoice.demo(["--demo"]) == ThemeChoice())
        #expect(ThemeChoice.demo(["--demo", ThemeChoice.demoFlag, "x/../y"]) == ThemeChoice())
    }

    @Test func eachSideOffersEveryThemeInTheFileOnItsSideAllOnceLikeWindows() {
        let dark = ThemeChoice.offered(in: book, side: .dark)
        let light = ThemeChoice.offered(in: book, side: .light)
        #expect(book.themes.count == 44)
        #expect(dark.allSatisfy { $0.appearance == .dark })
        #expect(light.allSatisfy { $0.appearance == .light })
        #expect((dark + light).map(\.id).sorted() == book.ids.sorted())
        #expect(dark.map(\.id) == book.themes.filter { $0.appearance == .dark }.map(\.id))
    }

    @Test func aSavedChoiceReadsBackTheSame() {
        let store = defaults([:])
        let choice = ThemeChoice(mode: .dark, dark: "nocturne-rose", light: "sunlit-parchment")
        choice.save(store)
        #expect(ThemeChoice.read(store) == choice)
    }

    @Test func aColorReadsAsChannelsFromZeroToOne() {
        #expect(ThemeRGBA("#ff8000") == ThemeRGBA(red: 1, green: 128.0 / 255, blue: 0))
        #expect(ThemeRGBA("rgb(255 255 255 / 0.08)") == ThemeRGBA(red: 1, green: 1, blue: 1, alpha: 0.08))
        #expect(ThemeRGBA("rgb(0 0 0 / 1)") == ThemeRGBA(red: 0, green: 0, blue: 0, alpha: 1))
        #expect(ThemeRGBA("#FF8000") == nil)
        #expect(ThemeRGBA("red") == nil)
        #expect(ThemeRGBA("rgb(256 0 0 / 1)") == nil)
    }

    @Test func everyBundledThemeHasAllTheTonesTheMacPaints() {
        #expect(!book.themes.isEmpty)
        for theme in book.themes {
            let tones = ThemeTones(theme)
            #expect(tones != nil, "o tema \(theme.id) não dá todas as cores que o Mac pinta")
            #expect(tones?.side == theme.appearance)
        }
    }

    @Test func theTextOnTheAccentAndOnThePillsComesFromTheFile() throws {
        let dark = try #require(book.theme("channels-dark").flatMap(ThemeTones.init))
        let light = try #require(book.theme("channels-light").flatMap(ThemeTones.init))
        #expect(dark.onAccent == ThemeRGBA(red: 0, green: 0, blue: 0))
        #expect(light.onAccent == ThemeRGBA(red: 1, green: 1, blue: 1))
        #expect(dark.liveText == ThemeRGBA("#32d074"))
        #expect(light.liveText != light.live)
    }
}
