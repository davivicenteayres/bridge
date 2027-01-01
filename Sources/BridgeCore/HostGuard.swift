import Foundation

public struct HostBox: Sendable, Equatable {
    public enum Shows: Sendable, Equatable {
        case request
        case pass(HostAllows)
        case leaves(HostMachine)
    }

    public let errand: UInt64
    public let request: HostRequest
    public let shows: Shows
    let bridge: BridgeName
    let text: String
    var typed: String?
}

public struct HostGuard: Sendable {
    public enum Verdict: Sendable, Equatable {
        case sign(String)
        case ask(HostBox)
        case refuse
    }

    private struct Join {
        let bridge: BridgeName
        let confirms: Data
        var hasOpenedBox = false
        var isAccepted = false
    }

    private struct Kept {
        let request: HostRequest
        var confirmed: HostOrder?
        var hasAskedForPass = false
        var isSigned = false
        var stands: [HostStandOrder] = []
        var stoodWith: [BridgeName] = []
        var typed: String?
        var join: Join?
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

    mutating func types(_ number: String, for errand: UInt64) -> Bool {
        guard let known = kept[errand], known.request == .join, known.join != nil, known.typed == nil else { return false }
        kept[errand]?.typed = number
        return true
    }

    func mayMakeKey(for errand: UInt64?) -> Bool {
        guard let errand, let known = kept[errand] else { return false }
        return known.request == .join && known.join == nil
    }

    mutating func made(_ confirms: Data, of bridge: BridgeName, for errand: UInt64?) {
        guard let errand, mayMakeKey(for: errand) else { return }
        kept[errand]?.join = Join(bridge: bridge, confirms: confirms)
    }

    mutating func judge(accepting joining: HostJoining, with bridge: BridgeName, orders: Data, for errand: UInt64?) -> Verdict {
        guard let errand, let known = kept[errand], let typed = known.typed, let join = known.join, join.bridge == bridge, !join.hasOpenedBox,
            joining.isOurs(orders: orders, confirms: join.confirms)
        else { return .refuse }
        kept[errand]?.join?.hasOpenedBox = true
        return .ask(HostBox(errand: errand, request: known.request, shows: .request, bridge: bridge, text: joining.text, typed: typed))
    }

    mutating func judge(vouching joining: HostJoining, by machine: HostMachine, with bridge: BridgeName, for errand: UInt64?) -> Verdict {
        guard let errand, let known = kept[errand], !known.isSigned, case .vouch(_, let typed?) = known.request,
            joining.isAskedOf(machine), joining.numberThere == typed
        else { return .refuse }
        kept[errand]?.isSigned = true
        return .ask(HostBox(errand: errand, request: known.request, shows: .request, bridge: bridge, text: joining.vouchText(by: machine), typed: typed))
    }

    mutating func accepted(_ errand: UInt64) {
        kept[errand]?.join?.isAccepted = true
    }

    func mayKeepKey(of bridge: BridgeName, for errand: UInt64?) -> Bool {
        guard let errand, let join = kept[errand]?.join else { return false }
        return join.isAccepted && join.bridge == bridge
    }

    public mutating func judge(signing order: HostOrder, for errand: UInt64?) -> Verdict {
        switch order.action {
        case .see, .agents, .follow: return .sign(order.orderText)
        case .code:
            guard let errand, let known = kept[errand], known.request.looksAtCode(by: order) else { return .refuse }
            return .sign(order.orderText)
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
            guard !known.hasAskedForPass, known.confirmed == nil, pass.to == known.request.ordered else { return .refuse }
            kept[errand]?.hasAskedForPass = true
            return .ask(HostBox(errand: errand, request: known.request, shows: .pass(pass.allows), bridge: bridge, text: what.text))
        case .forget(let standing):
            guard known.request == .forget(standing.gone), Set([standing.at, standing.by, standing.gone]).count == 3, !known.stoodWith.contains(bridge),
                known.stands.allSatisfy({ $0.at != standing.at && $0.by == standing.by })
            else { return .refuse }
            kept[errand]?.stands.append(standing)
            kept[errand]?.stoodWith.append(bridge)
            return .ask(HostBox(errand: errand, request: known.request, shows: .leaves(standing.at), bridge: bridge, text: what.text))
        }
    }
}

extension HostAction {
    fileprivate var isConfirmedEachTime: Bool {
        switch self {
        case .open, .message, .move: true
        case .see, .agents, .stop, .follow, .code: false
        }
    }
}
