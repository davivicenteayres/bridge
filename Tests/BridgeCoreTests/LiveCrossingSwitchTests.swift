import Foundation
import Testing
@testable import BridgeCore

@Suite struct LiveCrossingSwitchTests {
    private func fresh() -> UserDefaults {
        let name = "kiwibridge-tests-\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: name)!
        defaults.removePersistentDomain(forName: name)
        return defaults
    }

    @Test func offUntilThePersonTurnsItOn() {
        let defaults = fresh()
        #expect(!LiveCrossingSwitch.isOn(in: defaults))
        #expect(LiveCrossingSwitch.refusal(demo: false, in: defaults) == "a travessia ainda não foi testada com o Windows de verdade")
    }

    @Test func turnedOnItAllowsAndTurnedOffItRefusesAgain() {
        let defaults = fresh()
        LiveCrossingSwitch.set(true, in: defaults)
        #expect(LiveCrossingSwitch.isOn(in: defaults))
        #expect(LiveCrossingSwitch.refusal(demo: false, in: defaults) == nil)
        LiveCrossingSwitch.set(false, in: defaults)
        #expect(LiveCrossingSwitch.refusal(demo: false, in: defaults) == LiveCrossingSwitch.offReason)
    }

    @Test func theDemoIsAlwaysAllowed() {
        let defaults = fresh()
        #expect(LiveCrossingSwitch.refusal(demo: true, in: defaults) == nil)
    }

    @Test func aStrangeValueIsOff() {
        let defaults = fresh()
        defaults.set("talvez", forKey: LiveCrossingSwitch.key)
        #expect(!LiveCrossingSwitch.isOn(in: defaults))
    }
}
