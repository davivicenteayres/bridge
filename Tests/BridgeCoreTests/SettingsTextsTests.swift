import Testing
@testable import BridgeCore

@Suite struct SettingsTextsTests {
    private static let all = [
        Words.SettingsPage.subtitle,
        Words.SettingsPage.acceptSays,
        Words.SettingsPage.liveSays,
        Words.SettingsPage.liveDemo,
        Words.SettingsPage.leavesOthers,
        Words.SettingsFolders.stayHereSays,
        Words.SettingsFolders.stayHereNone,
        Words.SettingsFolders.standardMac,
        Words.SettingsFolders.trust,
        Words.SettingsFolders.asksLater,
        Words.SettingsFolders.projectsMac,
        Words.SettingsFolders.noProjectsMac,
        Words.SettingsPage.connectionSays,
        Words.SettingsMac.linkSays,
        Words.SettingsMac.noKeys,
        Words.SettingsMac.pairTitle,
        Words.SettingsMac.pairSays,
        Words.SettingsMac.pairCheck,
        Words.SettingsMac.pairClash,
        Words.SettingsPage.terminalSays,
        Words.SettingsPage.logSays,
    ]

    @Test func noTextTalksAboutTheOldWinCommand() {
        for text in Self.all {
            #expect(text.firstMatch(of: /\bwin\b/) == nil, "\(text)")
            #expect(!text.contains("função"), "\(text)")
            #expect(!text.localizedCaseInsensitiveContains("plano b"), "\(text)")
        }
    }

    @Test func everyTextIsShort() {
        for text in Self.all {
            #expect(text.count <= 140, "\(text.count): \(text)")
        }
    }

    @Test func theMachineIsNeverCalledPC() {
        for text in Self.all {
            #expect(text.firstMatch(of: /\bPC\b/) == nil, "\(text)")
        }
    }

    @Test func theLongExplanationStaysInTheFirstQuestion() {
        #expect(AutoAccept.explanation.count == 4)
        #expect(Words.SettingsPage.acceptSays.count < AutoAccept.explanation.joined().count / 3)
    }
}
