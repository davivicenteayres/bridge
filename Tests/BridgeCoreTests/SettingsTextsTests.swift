import Testing
@testable import BridgeCore

@Suite struct SettingsTextsTests {
    @Test func noTextTalksAboutTheOldWinCommand() {
        for text in SettingsTexts.all {
            #expect(text.firstMatch(of: /\bwin\b/) == nil, "\(text)")
            #expect(!text.contains("função"), "\(text)")
            #expect(!text.localizedCaseInsensitiveContains("plano b"), "\(text)")
        }
    }

    @Test func everyTextIsShort() {
        for text in SettingsTexts.all {
            #expect(text.count <= 140, "\(text.count): \(text)")
        }
    }

    @Test func theMachineIsNeverCalledPC() {
        for text in SettingsTexts.all {
            #expect(text.firstMatch(of: /\bPC\b/) == nil, "\(text)")
        }
    }

    @Test func theLongExplanationStaysInTheFirstQuestion() {
        #expect(AutoAccept.explanation.count == 4)
        #expect(SettingsTexts.sessions.count < AutoAccept.explanation.joined().count / 3)
    }
}
