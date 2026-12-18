import Foundation

public enum OwnerAnswer: Sendable, Equatable {
    case approved
    case cancelled
    case failed
    case unavailable
}

public protocol OwnerCheck: Sendable {
    func confirm(reason: String) async -> OwnerAnswer
}

public struct BringConsent: Sendable, Equatable {
    public let agents: [PonteAgent]

    public init(agents: [PonteAgent]) {
        self.agents = agents
    }

    public var reason: String {
        "trazer \(agents.count) \(agents.count == 1 ? "agente" : "agentes") do Windows pro Mac"
    }

    public var title: String { "Confirme com o Touch ID" }

    public var lead: String {
        agents.count == 1 ? "Vem 1 agente do Windows:" : "Vêm \(agents.count) agentes do Windows:"
    }

    public var footnote: String { "Uma confirmação vale pra todos. Se cancelar, ninguém sai do Windows." }

    public static func notice(_ answer: OwnerAnswer) -> String? {
        switch answer {
        case .approved: nil
        case .cancelled: "Cancelado. Ninguém saiu do Windows."
        case .failed: "O Touch ID não confirmou. Ninguém saiu do Windows."
        case .unavailable: "Este Mac não tem como confirmar quem está aqui (nem Touch ID, nem senha). Ninguém saiu do Windows."
        }
    }

    public func gate(_ check: some OwnerCheck) async -> String? {
        guard !agents.isEmpty else { return Self.notice(.cancelled) }
        return Self.notice(await check.confirm(reason: reason))
    }
}
