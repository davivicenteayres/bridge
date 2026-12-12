import Foundation

/// The Ponte's safety switch (T1037, #1125): moving agents between the two computers stays off until
/// it has been tried with the real Windows. The person turns it on in Ajustes → "Ponte ao vivo (em
/// teste)". Off, "Trazer pra cá" and "Mandar pro Windows" are disabled and say why; freeing the
/// Windows and "Desligar tudo" don't depend on it. The demo never touches a computer, so it is
/// always allowed there.
public enum LiveCrossingSwitch {
    /// Where the choice is kept, in the app's defaults. Absent means off.
    public static let key = "ponteAoVivo"

    /// What the screen says while it is off, completing "Desligado: …".
    public static let offReason = "a travessia ainda não foi testada com o Windows de verdade"

    public static func isOn(in defaults: UserDefaults = .standard) -> Bool {
        defaults.bool(forKey: key)
    }

    public static func set(_ on: Bool, in defaults: UserDefaults = .standard) {
        defaults.set(on, forKey: key)
    }

    /// Why agents can't move now, or nil when they can.
    public static func refusal(demo: Bool, in defaults: UserDefaults = .standard) -> String? {
        demo || isOn(in: defaults) ? nil : offReason
    }
}
