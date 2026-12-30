import Foundation

public struct HostBox: Sendable, Equatable {
    public enum Shows: Sendable, Equatable {
        case request
        case pass(HostAllows)
    }

    public let errand: UInt64
    public let request: HostRequest
    public let shows: Shows
    let bridge: BridgeName
    let text: String
}

public struct HostGuard: Sendable {
    public enum Verdict: Sendable, Equatable {
        case sign(String)
        case ask(HostBox)
        case refuse
    }

    private struct Kept {
        let request: HostRequest
        var confirmed: HostOrder?
        var hasAskedForPass = false
        var isSigned = false
    }

    private var kept: [UInt64: Kept] = [:]

    public init() {}

    @discardableResult
    public mutating func keep(_ request: HostRequest, as errand: UInt64) -> Bool {
        guard kept[errand] == nil else { return false }
        kept[errand] = Kept(request: request)
        return true
    }

    public mutating func drop(_ errand: UInt64) {
        kept[errand] = nil
    }

    public func isKept(_ errand: UInt64) -> Bool {
        kept[errand] != nil
    }

    public mutating func judge(signing order: HostOrder, for errand: UInt64?) -> Verdict {
        switch order.action {
        case .see, .agents, .follow: return .sign(order.orderText)
        case .stop, .open, .message, .move: break
        }
        guard let errand, let known = kept[errand], !known.isSigned, known.request.isAsked(by: order) else { return .refuse }
        if let confirmed = known.confirmed, confirmed != order { return .refuse }
        kept[errand]?.isSigned = true
        return .sign(order.orderText)
    }

    public mutating func judge(confirming what: HostToConfirm, with bridge: BridgeName, for errand: UInt64?) -> Verdict {
        guard let errand, let known = kept[errand], !known.isSigned else { return .refuse }
        switch what {
        case .order(let order):
            guard known.confirmed == nil, order.action.isConfirmedEachTime, known.request.isAsked(by: order) else { return .refuse }
            kept[errand]?.confirmed = order
            return .ask(HostBox(errand: errand, request: known.request, shows: .request, bridge: bridge, text: what.text))
        case .pass(let pass):
            guard !known.hasAskedForPass, known.confirmed == nil, pass.to == known.request.machine else { return .refuse }
            kept[errand]?.hasAskedForPass = true
            return .ask(HostBox(errand: errand, request: known.request, shows: .pass(pass.allows), bridge: bridge, text: what.text))
        }
    }
}

extension HostAction {
    fileprivate var isConfirmedEachTime: Bool {
        switch self {
        case .open, .message, .move: true
        case .see, .agents, .stop, .follow: false
        }
    }
}
