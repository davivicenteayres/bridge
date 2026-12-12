import Foundation
import Testing
@testable import BridgeCore

@Suite struct LiveCrossingSwitchTests {
    /// A fresh set of defaults, as on a Mac where the app never ran.
    private func fresh() -> UserDefaults {
        let name = "kiwibridge-tests-\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: name)!
        defaults.removePersistentDomain(forName: name)
        return defaults
    }

    /// The app the owner uses must not move agents until the crossing was tried for real.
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

    /// The demo touches no computer, so the switch doesn't apply to it.
    @Test func theDemoIsAlwaysAllowed() {
        let defaults = fresh()
        #expect(LiveCrossingSwitch.refusal(demo: true, in: defaults) == nil)
    }

    /// Anything that isn't a plain "on" reads as off.
    @Test func aStrangeValueIsOff() {
        let defaults = fresh()
        defaults.set("talvez", forKey: LiveCrossingSwitch.key)
        #expect(!LiveCrossingSwitch.isOn(in: defaults))
    }
}
