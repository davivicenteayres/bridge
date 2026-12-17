import Darwin
import Foundation

public enum ExitSignals {
    public static let watched: [Int32] = [SIGTERM, SIGINT, SIGHUP]

    public static func watch(_ numbers: [Int32] = watched, marker: AppRunMarker = AppRunMarker()) -> [any DispatchSourceSignal] {
        numbers.map { number in
            signal(number, SIG_IGN)
            let source = DispatchSource.makeSignalSource(signal: number, queue: .global())
            source.setEventHandler { caught(number, marker: marker) }
            source.resume()
            return source
        }
    }

    public static func name(_ number: Int32) -> String {
        switch number {
        case SIGTERM: "SIGTERM"
        case SIGINT: "SIGINT"
        case SIGHUP: "SIGHUP"
        default: "sinal \(number)"
        }
    }

    static func caught(_ number: Int32, marker: AppRunMarker) {
        let name = name(number)
        BridgeLog.write(.error, .app, "a Bridge recebeu \(name) e fecha agora")
        marker.closing("sinal \(name), vindo de fora (um kill, por exemplo)")
        signal(number, SIG_DFL)
        raise(number)
    }
}
