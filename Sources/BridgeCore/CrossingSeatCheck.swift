import Foundation

extension NativeCrossingOps {
    static func joinedLate(_ handle: String, on device: SessionDevice) -> String {
        switch device {
        case .windows: "O \(handle) acabou de entrar num canal do Channels. Espere a tela atualizar e tente de novo."
        case .mac:
            "O \(handle) entrou num canal do Channels depois que veio pra cá, e a Bridge não sabe levar esse lugar pro Windows. Tire ele do canal antes de mandar."
        }
    }

    static func lostKiwi(on device: SessionDevice) -> String {
        "Não achei o kiwi do \(device.label), mas esse computador já usou o Channels. Se ele está sendo atualizado, espere um pouco e tente de novo."
    }

    static func unreadSeats(on device: SessionDevice, _ why: String) -> String {
        "Não consegui ler os assentos do \(device.label) (\(why)), então não sei se esse agente está num canal. Tente de novo daqui a pouco."
    }

    public func seatProblem(_ a: CrossingAgent, on device: SessionDevice) async -> String? {
        let r =
            device == .windows
            ? await windows.kiwi(ChannelSeats.arguments, in: nil, token: nil) : await macSide.local(macSide.mac.kiwi, ChannelSeats.arguments)
        if let listed = ChannelSeats.parse(r) {
            let mine = listed.seats.contains { $0.session == a.sessionID || (device == .windows && $0.running && $0.pid == a.pid) }
            return mine ? Self.joinedLate(a.handle, on: device) : nil
        }
        let missing = device == .windows ? r.exitCode == WindowsCommands.programMissing : !FileManager.default.fileExists(atPath: macSide.mac.kiwi)
        guard missing else { return Self.unreadSeats(on: device, r.succeeded ? "formato que não conheço" : MacCrossingSide.why(r)) }
        switch device == .windows ? await windows.usedKiwi() : FileManager.default.fileExists(atPath: macSide.onMac(".kiwi/identities")) {
        case false?: return nil
        case true?: return Self.lostKiwi(on: device)
        case nil: return Self.unreadSeats(on: device, "o Windows não respondeu")
        }
    }
}
