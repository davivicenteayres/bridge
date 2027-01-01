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
    public let trustsFolder: Bool
    public let sharing: [String]

    public init(agents: [PonteAgent], trustsFolder: Bool = false, sharing: [String] = []) {
        self.agents = agents
        self.sharing = sharing
        self.trustsFolder = trustsFolder
    }

    public var reason: String {
        "trazer \(agents.count) \(agents.count == 1 ? "agente" : "agentes") do Windows pro Mac\(trustsFolder ? " e confiar na pasta padrão do Mac" : "")"
    }

    public var title: String { "Confirme com o Touch ID" }

    public var lead: String {
        agents.count == 1 ? "Vem 1 agente do Windows:" : "Vêm \(agents.count) agentes do Windows:"
    }

    public var footnote: String { "Uma confirmação vale pra todos. Se cancelar, ninguém sai do Windows." }

    public static let trustLine = "Você também aprova: confiar na pasta padrão do Mac, daqui em diante."
    public static let notTrusted = "O Claude não aceitou confiar na pasta padrão do Mac, pra onde ele iria."
    public static let folderChanged = "A pasta dele no Mac mudou depois que você aprovou. Tente de novo."

    public static func asking(_ agents: [PonteAgent], sharing: [String] = [], trustable: () -> Bool) -> BringConsent {
        BringConsent(agents: agents, trustsFolder: agents.contains(where: \.filesStay) && trustable(), sharing: sharing)
    }

    public func refusal(of agent: PonteAgent, trusted: Bool) -> String? {
        trustsFolder && agent.filesStay && !trusted ? Self.notTrusted : nil
    }

    public static func changed(approved: CrossingAgent?, now: CrossingAgent) -> String? {
        guard let approved, approved.filesStay == now.filesStay, approved.macFolder == now.macFolder else { return folderChanged }
        return nil
    }

    public var warnings: [String] {
        sharing
            + [CrossingPlan.filesLine(agents.filter(\.filesStay).map(\.name), on: "Windows", comes: true), trustsFolder ? Self.trustLine : nil]
            .compactMap { $0 }
    }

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
