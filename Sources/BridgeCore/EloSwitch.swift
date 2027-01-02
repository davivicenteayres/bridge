import Foundation

public enum EloSwitch {
    public static let key = "eloComWindows"

    public static func isOn(in defaults: UserDefaults = .standard) -> Bool {
        defaults.bool(forKey: key)
    }

    public static func says(_ state: EloLink.State) -> String {
        switch state {
        case .off: Words.LinkState.off
        case .connecting: Words.LinkState.connecting
        case .waitingForWindows: Words.LinkState.waiting
        case .linked(let version): Words.LinkState.linked(version: version)
        case .retrying(let wait): Words.LinkState.retrying(seconds: "\(Int(wait.seconds.rounded()))")
        }
    }
}
