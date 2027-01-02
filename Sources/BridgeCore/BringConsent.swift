import Foundation

public enum OwnerAnswer: Sendable, Equatable {
    case approved
    case cancelled
    case failed
    case unavailable
}

public protocol OwnerCheck: Sendable {
    var canAsk: Bool { get }
    func confirm(reason: String) async -> OwnerAnswer
}

extension OwnerCheck {
    public var canAsk: Bool { true }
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
        Words.Bringing.reason(count: agents.count) + (trustsFolder ? Words.Bringing.andTrust : "")
    }

    public var title: String { Words.Bringing.confirm }

    public var lead: String {
        Words.Bringing.lead(count: agents.count)
    }

    public var footnote: String { Words.Bringing.footnote }

    public static var trustLine: String { Words.Bringing.trust }
    public static var notTrusted: String { Words.Bringing.notTrusted }
    public static var folderChanged: String { Words.Bringing.folderChanged }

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
        case .cancelled: Words.Bringing.canceled
        case .failed: Words.Bringing.notConfirmed
        case .unavailable: Words.Bringing.noLock
        }
    }

    public func gate(_ check: some OwnerCheck) async -> String? {
        guard !agents.isEmpty else { return Self.notice(.cancelled) }
        return Self.notice(await check.confirm(reason: reason))
    }
}
