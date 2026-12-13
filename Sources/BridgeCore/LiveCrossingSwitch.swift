import Foundation

public enum LiveCrossingSwitch {
    public static let key = "ponteAoVivo"

    public static let offReason = "a travessia ainda não foi testada com o Windows de verdade"

    public static func isOn(in defaults: UserDefaults = .standard) -> Bool {
        defaults.bool(forKey: key)
    }

    public static func set(_ on: Bool, in defaults: UserDefaults = .standard) {
        defaults.set(on, forKey: key)
    }

    public static func refusal(demo: Bool, in defaults: UserDefaults = .standard) -> String? {
        demo || isOn(in: defaults) ? nil : offReason
    }
}
