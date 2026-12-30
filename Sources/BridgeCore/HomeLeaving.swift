import Foundation

public struct HomeLeaving: Sendable {
    public enum By: Sendable { case us, them }

    public let road: HomeRoad
    let keys: EloKeyStore

    public init(road: HomeRoad, keys: EloKeyStore) {
        self.road = road
        self.keys = keys
    }

    @discardableResult
    public func ends(_ gone: HostMachine, home: HostMachine?, name: String?, by: By) throws -> Bool {
        let kept = road.kept
        let isKept = kept?.machine == gone.text
        guard gone == home || isKept else { return false }
        if road.isOpen {
            guard !isKept else { return false }
            try road.close(gone, name: name, tells: by == .them)
        }
        if by == .us { for key in keys.load() { try keys.remove(named: key.name) } }
        return true
    }

    public func joined(_ machine: HostMachine) throws {
        guard road.isOpen, road.kept?.machine == machine.text else { return }
        try FileManager.default.removeItem(at: road.url)
    }
}

public struct HomeFarewell: Equatable, Sendable {
    public struct Facts: Sendable {
        public var isBusy = false
        public var isFreed = false
        public var answers = false
        public var hasBuilds = false
        public var stuck: [String] = []

        public init(isBusy: Bool = false, isFreed: Bool = false, answers: Bool = false, hasBuilds: Bool = false, stuck: [String] = []) {
            (self.isBusy, self.isFreed, self.answers, self.hasBuilds, self.stuck) = (isBusy, isFreed, answers, hasBuilds, stuck)
        }
    }

    public var first: String?
    public let lines: [String]
    public var details: [String] = []
    public let waits: String?
    public let offersWake: Bool

    static let maybe = "Se este é o Windows de casa, este Mac ainda consegue abrir e parar agentes nele pela rede de casa."

    public static let nothing = HomeFarewell(lines: [], waits: nil, offersWake: false)

    public static func maybe(_ hasHome: Bool) -> HomeFarewell { hasHome ? HomeFarewell(lines: [maybe], waits: nil, offersWake: false) : nothing }

    public static func home(_ facts: Facts) -> HomeFarewell {
        var lines: [String] = []
        if facts.hasBuilds { lines.append("Os builds pedidos por agentes do Windows deixam de funcionar.") }
        if facts.isFreed { lines.append("Os agentes do Windows estão estacionados. Religue-os antes, ou no próprio Windows.") }
        let names = facts.stuck.map { "“\(HostShown.clean($0))”" }.joined(separator: ", ")
        if !names.isEmpty, !facts.answers {
            lines.append("Não se sabe em que computador ficou: \(names). O que estava guardado aqui continua guardado.")
        }
        let waits: String? =
            facts.isBusy
            ? "Espere acabar o que está em andamento com o Windows."
            : !names.isEmpty && facts.answers
                ? "Acabe primeiro a mudança de \(names), na aba Ponte: sem a rede de casa, a Bridge não a consegue desfazer." : nil
        return HomeFarewell(
            first: "A Bridge deixa também de usar a rede de casa com ele: não vai mais trazer, mandar nem liberar o Windows por aqui.",
            lines: lines,
            details: [
                "Se você cadastrou o Windows Hello deste Windows, este Mac deixa de o aceitar.",
                "O acesso por ssh que você configurou continua no Windows. A Bridge não o apaga.",
            ],
            waits: waits, offersWake: facts.isFreed && facts.answers && !facts.isBusy)
    }
}

public enum HomeClosed {
    public static let title = "A Bridge não usa a rede de casa"
    public static let line = "Os agentes do Windows ficam como estão, no próprio Windows."
    public static let reason = "voltar a usar a rede de casa com o Windows"
    public static let notConfirmed = "Não foi confirmado. A Bridge continua sem usar a rede de casa."
    public static let notKept = "Não consegui gravar isso. Tente de novo."
    public static let notClosed = "Não consegui gravar que a Bridge deixa de usar a rede de casa: ela ainda a usa. Reabra a Bridge para tentar de novo."

    public static func told(_ kept: HomeRoad.Kept?) -> String? {
        guard let kept, kept.isClosed, kept.tells else { return nil }
        let who = kept.name.map { "“\(HostShown.clean($0))”" } ?? "O Windows"
        return "\(who) esqueceu este Mac. A Bridge deixou de usar a rede de casa com ele."
    }

    public static func button(isJoined: Bool) -> String { isJoined ? "Usar também a rede de casa" : "Voltar a usar" }
}
