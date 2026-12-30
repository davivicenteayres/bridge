import BridgeCore

@MainActor
struct FirstAccount {
    enum Act: String {
        case giveUp = "Cancelar"
        case change = "Trocar de conta…"
        case openLog = "Abrir o log"
    }

    let model: AccountModel
    let onProfile: () -> Void
    var onOpenLog: () -> Void = { LogFile().show() }

    var hasEntered: Bool { model.isIn == true }

    private var failure: LoginFailure? {
        if case .failed(_, let failure) = model.login { failure } else { nil }
    }

    var isGoing: Bool { model.login != nil && failure == nil }

    var says: String? { model.login.map { EnterView.says($0).joined(separator: " ") } }

    var acts: [Act] {
        if isGoing { return [.giveUp] }
        guard let failure else { return [] }
        return (failure.why == .said(.inAnotherAccount) ? [.change] : []) + (failure.mayNeedTheLog ? [.openLog] : [])
    }

    func run(_ act: Act) {
        switch act {
        case .giveUp: model.giveUpLogin()
        case .change: onProfile()
        case .openLog: onOpenLog()
        }
    }

    static func isWanted(isDemo: Bool, hasAnswered: Bool, isIntroduced: Bool) -> Bool { !isDemo && !hasAnswered && !isIntroduced }
}
