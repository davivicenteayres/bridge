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

    var isGoing: Bool { model.login != nil && failure == nil }

    var says: String? { model.login.map { EnterView.says($0).joined(separator: " ") } ?? model.closedLine }

    var acts: [Act] {
        if isGoing { return [.giveUp] }
        guard let failure else { return [] }
        return (failure.why == .said(.inAnotherAccount) ? [.change] : []) + (failure.mayNeedTheLog ? [.openLog] : [])
            + (failure.mayEnterLater ? [.later] : [])
    }

    func run(_ act: Act) {
        switch act {
        case .giveUp: model.giveUpLogin()
        case .change: onProfile()
        case .openLog: onOpenLog()
        case .later: onLater()
        }
    }

    static let owed = "firstFilmOwed"

    static func isWanted(isDemo: Bool, hasAnswered: Bool, isIntroduced: Bool, isOwed: Bool, isIn: Bool) -> Bool {
        !isDemo && (isOwed ? isIn : !hasAnswered && !isIntroduced)
    }
}
