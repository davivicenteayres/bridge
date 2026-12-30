import Foundation

public struct HomeLeaving: Sendable {
    public let road: HomeRoad
    let keys: EloKeyStore

    public init(road: HomeRoad, keys: EloKeyStore) {
        self.road = road
        self.keys = keys
    }

    public var dropsTheKeys: Bool { road.kept.map { $0.isClosed && $0.by == .us } ?? false }

    public func ends(_ gone: HostMachine, home: HostMachine?, name: String?, by: HomeRoad.By, waits: Bool = false) throws {
        try road.ends(gone, home: home, name: name, by: by, waits: waits)
        try dropKeys()
    }

    public func finish() throws {
        try road.finish()
        try dropKeys()
    }

    public func reopen() throws {
        try dropKeys()
        try road.reopen()
    }

    private func dropKeys() throws {
        guard dropsTheKeys else { return }
        for key in keys.load() { try keys.remove(named: key.name) }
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
    public static let notReopened = "Não consegui voltar a usar a rede de casa. Tente de novo."
    public static let notClosed = "Não consegui gravar que a Bridge deixa de usar a rede de casa: ela ainda a usa. Reabra a Bridge para tentar de novo."
    public static let keyLeft =
        "A Bridge já não usa a rede de casa, mas não consegui tirar a chave do Windows Hello deste Mac. Ela sai antes de você voltar a usar."

    public static func told(_ kept: HomeRoad.Kept?) -> String? {
        guard let kept, kept.isWaiting || kept.isClosed && kept.tells else { return nil }
        let who = kept.name.map { "“\(HostShown.clean($0))”" } ?? "O Windows"
        let stops =
            kept.isWaiting
            ? "A Bridge deixa de usar a rede de casa com ele assim que acabar o que está em andamento." : "A Bridge deixou de usar a rede de casa com ele."
        return switch kept.by {
        case .us: stops
        case .them: "\(who) esqueceu este Mac. \(stops)"
        case .elsewhere: "\(who) foi esquecido em outro computador seu. \(stops)"
        }
    }

    public static func button(isJoined: Bool) -> String { isJoined ? "Usar também a rede de casa" : "Voltar a usar" }
}

public enum HomeClosing: Equatable, Sendable {
    public enum Wait: Equatable, Sendable { case recovery, work, stuckBeingLeft, stuckNotRead, stuck }

    case closes
    case waits(Wait)

    public struct Facts: Sendable {
        public var by: HomeRoad.By
        public var hasRecovered: Bool
        public var busy: MacBusy
        public var isLeavingStuck: Bool
        public var stuck: Int?

        public init(by: HomeRoad.By, hasRecovered: Bool, busy: MacBusy, isLeavingStuck: Bool, stuck: Int?) {
            (self.by, self.hasRecovered, self.busy, self.isLeavingStuck, self.stuck) = (by, hasRecovered, busy, isLeavingStuck, stuck)
        }
    }

    public static func decide(_ facts: Facts) -> HomeClosing {
        if !facts.hasRecovered { return .waits(.recovery) }
        if !facts.busy.canStartElo { return .waits(.work) }
        if facts.isLeavingStuck { return .waits(.stuckBeingLeft) }
        if facts.by == .us { return .closes }
        guard let stuck = facts.stuck else { return .waits(.stuckNotRead) }
        return stuck == 0 ? .closes : .waits(.stuck)
    }
}
