import Foundation

public enum EloSwitch {
    public static let key = "eloComWindows"

    public static func isOn(in defaults: UserDefaults = .standard) -> Bool {
        defaults.bool(forKey: key)
    }

    public static func says(_ state: EloLink.State) -> String {
        switch state {
        case .off: "Desligado: o Mac não abre a conexão."
        case .connecting: "Abrindo a conexão com o Windows…"
        case .waitingForWindows: "Conectado ao Windows. Esperando a Bridge de lá abrir."
        case .linked(let version): "Ligado à Bridge do Windows (\(version))."
        case .retrying(let wait): "O Windows não respondeu. Tento de novo em \(Int(wait.seconds.rounded())) s."
        }
    }
}
