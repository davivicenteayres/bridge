import BridgeCore

@MainActor
struct FirstAccount {
    enum Act {
        case giveUp, change, openLog, later

        var label: String {
            switch self {
            case .giveUp: Words.Buttons.cancel
            case .change: Words.ProfilePage.change
            case .openLog: Words.ProfilePage.openLog
            case .later: Words.FirstPage.later
            }
        }
    }

    let model: AccountModel
    let onProfile: () -> Void
    var onLater: () -> Void = {}
    var onOpenLog: () -> Void = { LogFile().show() }

    var hasEntered: Bool { model.isIn == true }

    private var failure: LoginFailure? {
        if case .failed(_, let failure) = model.login { failure } else { nil }
    }

    private var isSilent: Bool { if case .asking = model.login { model.isLoginSilent } else { false } }

    var isGoing: Bool { model.login != nil && failure == nil }

    var says: String? { isSilent ? Words.FirstPage.stillTrying : model.login.map { EnterView.says($0).joined(separator: " ") } ?? model.closedLine }

    var acts: [Act] {
        if isSilent { return [.giveUp, .later] }
        if isGoing { return [.giveUp] }
        guard let failure else { return model.hasGivenUpLogin && !hasEntered ? [.later] : [] }
        return (failure.why == .said(.inAnotherAccount) ? [.change] : []) + (failure.mayNeedTheLog ? [.openLog] : [])
            + (failure.mayEnterLater ? [.later] : [])
    }

    func run(_ act: Act) {
        switch act {
        case .giveUp: model.giveUpLogin()
        case .change: onProfile()
        case .openLog: onOpenLog()
        case .later:
            if isGoing { model.giveUpLogin() }
            onLater()
        }
    }

    static let owed = "firstFilmOwed"

    static func isWanted(isDemo: Bool, hasAnswered: Bool, isIntroduced: Bool, isOwed: Bool, isIn: Bool) -> Bool {
        !isDemo && (isOwed ? isIn : !hasAnswered && !isIntroduced)
    }
}
