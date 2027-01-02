import BridgeCore
import Foundation
import Observation

@MainActor @Observable final class AccountModel {
    enum Login: Equatable {
        case asking(HostProvider)
        case browser(HostProvider)
        case failed(HostProvider, LoginFailure)
    }

    enum Problem: Equatable {
        case refused(HostAccountWhy)
        case noAccountPhoto
        case notPresent
        case unsure

        var line: String {
            switch self {
            case .refused(let why): AccountProfile.refusal(why)
            case .noAccountPhoto: AccountProfile.noAccountPhoto
            case .notPresent: Words.ProfileAsks.notPresent
            case .unsure: AccountProfile.unsure
            }
        }
    }

    enum Silent: CaseIterable {
        case server, here

        var line: String {
            switch self {
            case .server: Words.ProfilePage.noServer
            case .here: Words.ProfilePage.notOpened
            }
        }
    }

    private(set) var isIn: Bool?
    private(set) var account: HostAccount?
    private(set) var silent: Silent?
    private(set) var owner = AccountOwner.nobody
    private(set) var login: Login?
    private(set) var hasGivenUpLogin = false
    private(set) var isLoginSilent = false
    @ObservationIgnored private var loginWait: Task<Void, Never>?
    @ObservationIgnored private let patience: Duration
    private(set) var logins: [HostProvider]?
    private(set) var joining: Joining?
    private(set) var doing: HostRequest?
    private(set) var isInBrowser = false
    private(set) var isConfirming = false
    private(set) var hasRemoved = false
    private(set) var problem: Problem?
    private(set) var forgotten: [HostForgotten] = []
    private(set) var toldNames: [UInt64: String] = [:]
    private(set) var forgotYou: [HostForgotYou] = []
    var whoForgotYou: HostForgotYou? { forgotYou.first(where: \.controls) ?? forgotYou.first }
    private var gone: [HostGone] = []
    private(set) var standing = HostStanding.fine
    private(set) var vouching: Vouching?
    private(set) var here: HostMachine?
    @ObservationIgnored var tellsHere: (HostMachine?) -> Void = { _ in }
    @ObservationIgnored var tellsGone: (HostMachine, String?, HomeRoad.By) -> Void = { _, _, _ in }
    @ObservationIgnored var tellsWaiting: (UInt64?) -> Void = { _ in }
    @ObservationIgnored var tellsJoined: ([HostMachine]) -> Void = { _ in }
    private(set) var names: [HostMachine: String] = [:]
    private(set) var since: [HostMachine: UInt64] = [:]
    private(set) var justForgot: HostMachine?
    private(set) var notForgotten: String?
    private(set) var hasFailedToName = false
    private(set) var hasLeftOld: Bool?

    private let desk: any HostDesk
    private var told = AccountOwner.nobody
    private let now: () -> Date
    private var going: [UInt64: HostRequest] = [:]
    private var starting: [HostRequest] = []
    private var failures = 0
    private var asked: [Vouching.Asked] = []
    private var replied: Set<UInt64> = []
    private var typing: UInt64?
    @ObservationIgnored var asksLogins: () -> AsyncStream<[HostProvider]> = { AsyncStream { $0.finish() } }
    @ObservationIgnored var openPage: (URL) -> Bool = { _ in false }
    @ObservationIgnored var comeToFront: () -> Void = {}
    @ObservationIgnored var presence: any OwnerCheck = NoOwnerCheck()

    init(desk: any HostDesk, now: @escaping () -> Date, patience: Duration = .seconds(5)) {
        self.desk = desk
        self.now = now
        self.patience = patience
    }

    func look() {
        if !isGoing(.account) { ask(.account) }
    }

    var offered: [HostProvider] { logins ?? [.github] }

    var closedLine: String? { owner.closedLine(logins) }

    func seeLogins() async {
        for await told in asksLogins() { logins = told }
    }

    func enter(_ provider: HostProvider) {
        guard !isLoggingIn else { return }
        login = .asking(provider)
        hasGivenUpLogin = false
        isLoginSilent = false
        loginWait?.cancel()
        loginWait = Task { [weak self, patience] in
            guard (try? await Task.sleep(for: patience)) != nil, let self, case .asking = self.login else { return }
            self.isLoginSilent = true
        }
        ask(.login(with: provider))
    }

    func join() {
        guard !isGoing(.join) else { return }
        joining = .calling
        ask(.join)
    }

    func act(_ request: HostRequest) {
        guard doing == nil else { return }
        doing = request
        dismiss()
        guard case .deleteAccount = request else { return ask(request) }
        isConfirming = true
        Task {
            let answer = await presence.confirm(reason: Words.ProfileAsks.reasonMac)
            isConfirming = false
            switch answer {
            case .approved, .unavailable: ask(request)
            case .cancelled: doing = nil
            case .failed: (doing, problem) = (nil, .notPresent)
            }
        }
    }

    var deleteProof: String { presence.canAsk ? Words.ProfileAsks.confirmsMac : Words.ProfileAsks.noLockMac }

    func type(_ number: String) {
        guard let joining, let errand = going.first(where: { $0.value == .join })?.key else { return }
        let sent = joining.sending(number)
        guard sent != joining else { return }
        self.joining = sent
        Task {
            if await !desk.typed(number, for: errand), self.joining == sent { self.joining = joining }
        }
    }

    func giveUpLogin() {
        giveUp { $0.isLogin }
        login = nil
        hasGivenUpLogin = true
        look()
    }

    func closeJoining() {
        giveUp { $0 == .join }
        joining = nil
    }

    func dismiss() {
        hasRemoved = false
        problem = nil
        justForgot = nil
        notForgotten = nil
        hasFailedToName = false
    }

    var forgottenLines: [String] {
        (notForgotten.map { [$0] } ?? (hasFailedToName ? [AccountProfile.unsure] : []))
            + ComputerHub.forgottenLines(forgotten, names: names, just: justForgot, since: since)
    }

    func rename(_ name: String) {
        owner.name = name
        change(.renameMe(name))
    }

    func name(_ machine: HostMachine, _ name: String) {
        dismiss()
        ask(.nameComputer(machine, name: name))
    }

    func vouch(_ typed: String?) {
        guard let vouching, vouching.step == .asking || (vouching.hasFailed && typed == nil) else { return }
        let asked = vouching.asked
        replied.insert(asked.request)
        self.vouching = typed.map { Vouching(asked, .confirming(typed: $0)) }
        ask(.vouch(request: asked.request, typed: typed))
        showAsked()
    }

    func retryVouch() {
        if let vouching, vouching.hasFailed { self.vouching = Vouching(vouching.asked) }
    }

    func typesVouch(_ hasTyped: Bool) {
        typing = hasTyped && vouching?.step == .asking ? vouching?.asked.request : nil
    }

    func closeVouch() {
        guard vouching?.isOver == true else { return }
        vouching = nil
        showAsked()
    }

    private func showAsked() {
        let next = Vouching.next(
            after: vouching, among: asked, replied: replied, isTyping: typing != nil && typing == vouching?.asked.request, at: now())
        if next != vouching { vouching = next }
    }

    private func vouched(_ request: UInt64, _ ended: HostEnded) {
        guard let vouching, case .confirming = vouching.step, vouching.asked.request == request else { return }
        let server = names[vouching.asked.on].map { "“\($0)”" } ?? Words.People.yours
        self.vouching = vouching.answered(ended, among: asked, on: server)
        if self.vouching?.hasFailed == true { replied.remove(request) }
        showAsked()
    }

    func tellGone() {
        for one in gone { tellsGone(one.machine, names[one.machine], one.isFromHere ? .us : .elsewhere) }
        for one in forgotYou { tellsGone(one.machine, names[one.machine], .them) }
    }

    func change(_ request: HostRequest) {
        problem = nil
        ask(request)
    }

    func hear(_ event: HostEvent) {
        switch event {
        case .toldNames(let all): toldNames = Dictionary(all.map { ($0.number, $0.name) }) { first, _ in first }
        case .forgotten(let all): forgotten = all
        case .gone(let all):
            gone = all
            tellGone()
        case .forgotYou(let by):
            forgotYou = by
            tellGone()
        case .standing(let now): standing = now
        case .guests, .used: break
        case .vouchAsked(let all):
            asked = all.map { Vouching.Asked($0, before: asked, now: now()) }
            replied.formIntersection(all.map(\.request))
            showAsked()
            tellsWaiting(asked.first { !$0.answered && !replied.contains($0.request) }?.request)
        case .you(let you):
            know(AccountOwner(you))
            here = you.machine
            tellsHere(you.machine)
        case .opens(let errand, let page):
            guard let request = going[errand] else { return }
            guard openPage(page) else {
                Task { await desk.cancel(errand) }
                return lost(errand, request, .noPage)
            }
            if case .login(let provider) = request { login = .browser(provider) } else { isInBrowser = true }
        case .pageRefused(let errand):
            if let request = going[errand] { lost(errand, request, .noPage) }
        case .news(let errand, let news):
            if let request = going[errand] { hear(news, of: request, errand) }
        case .closed(_, let left):
            for errand in left { if let request = going[errand] { lost(errand, request, .lost) } }
        case .computers(let all):
            for one in all { names[one.machine] = ComputerHub.name(of: one) }
            tellsJoined(all.filter { !$0.waiting }.map(\.machine))
        case .accountPhoto(let photo):
            Task { [desk] in
                let opened = await Task.detached(priority: .utility) { HostPhoto(ofAccount: photo.bytes, photo.kind) }.value
                await desk.openedPhoto(photo.number, opened)
            }
        case .ready, .crosses, .answered, .settled, .path, .reach: break
        }
    }

    private var isLoggingIn: Bool { (Array(going.values) + starting).contains(where: \.isLogin) }

    func shown(_ box: HostBox) -> HostShown? {
        guard going[box.errand] == box.request else { return nil }
        if case .leaves(let at) = box.shows, case .forget(let gone) = box.request {
            return HostShown(agent: names[gone] ?? HostComputer.another, there: names[at] ?? HostComputer.another)
        }
        guard case .vouch(let request, _) = box.request else { return HostShown(agent: "", there: HostComputer.another) }
        guard let vouching, vouching.asked.request == request else { return nil }
        return HostShown(agent: "", there: names[vouching.asked.on] ?? HostComputer.another)
    }

    private func isGoing(_ request: HostRequest) -> Bool { starting.contains(request) || going.values.contains(request) }

    private func giveUp(_ which: (HostRequest) -> Bool) {
        starting.removeAll(where: which)
        for (errand, request) in going where which(request) {
            going[errand] = nil
            Task { await desk.cancel(errand) }
        }
    }

    private func know(_ owner: AccountOwner) { (told, self.owner) = (owner, owner) }

    private func unchanged(_ why: Problem) { (owner, problem) = (told, why) }

    private func changed(_ request: HostRequest, _ ended: HostEnded) {
        switch ended {
        case .youChanged: break
        case .notDone(.notThere) where request == .useAccountPhoto: unchanged(.noAccountPhoto)
        case .notDone(let why): unchanged(.refused(why))
        default: unchanged(.unsure)
        }
    }

    private func ask(_ request: HostRequest) {
        starting.append(request)
        Task {
            let errand = await desk.number()
            guard let at = starting.firstIndex(of: request) else { return }
            starting.remove(at: at)
            going[errand] = request
            do throws(HostUnasked) {
                try await desk.ask(request, as: errand)
                if going[errand] == nil { await desk.cancel(errand) }
            } catch {
                guard going[errand] != nil else { return }
                if request == .account {
                    going[errand] = nil
                    return error == .nothingKept ? out() : (silent = .here)
                }
                lost(errand, request, .lost)
            }
        }
    }

    var isLooking: Bool { isGoing(.account) }

    private func out() {
        isIn = false
        silent = nil
        account = nil
    }

    private func hear(_ news: HostNews, of request: HostRequest, _ errand: UInt64) {
        if request == .join {
            joining = joining?.hearing(news, now: now())
            guard case .ended = news else { return }
            going[errand] = nil
            return look()
        }
        guard case .ended(let ended) = news else { return }
        going[errand] = nil
        switch request {
        case .account: found(ended)
        case .login(let provider): entered(provider, ended)
        case .renameMe, .choosePhoto, .useAccountPhoto, .removePhoto: changed(request, ended)
        case .nameComputer: hasFailedToName = ended != .computerNamed
        case .vouch(let number, _): vouched(number, ended)
        default: finished(request, ended)
        }
    }

    private func found(_ ended: HostEnded) {
        switch ended {
        case .account(let account):
            isIn = true
            silent = nil
            self.account = account
            since.merge(ComputerHub.since(account.machines)) { $1 }
            if case .failed(_, let failure) = login, failure.why == .lost { login = nil }
        case .notDone(.notInAnAccount): out()
        default: silent = .server
        }
    }

    private func entered(_ provider: HostProvider, _ ended: HostEnded) {
        switch ended {
        case .entered:
            failures = 0
            hasLeftOld = nil
            if login != nil { comeToFront() }
            login = nil
            isIn = true
            look()
        case .cancelled, .givenUp:
            login = nil
            look()
        case .notDone(let why): failed(provider, .said(why))
        default: failed(provider, .lost)
        }
    }

    private func failed(_ provider: HostProvider, _ why: LoginFailure.Why) {
        failures += 1
        login = .failed(provider, LoginFailure(why: why, times: failures))
        look()
    }

    private func finished(_ request: HostRequest, _ ended: HostEnded) {
        doing = nil
        isInBrowser = false
        switch ended {
        case .leftAccount, .accountDeleted, .startAgain:
            if ended == .startAgain { startedOver() }
            return out()
        case .switchedAccount(let hasLeft):
            startedOver()
            (hasLeftOld, login) = (hasLeft, nil)
            return out()
        case .accountChanged: hasRemoved = request.isRemoval
        case .forgot:
            if case .forget(let machine) = request { justForgot = machine }
        case .notForgot: notForgotten = AccountProfile.unsure
        case .notConfirmed: notForgotten = AccountProfile.notConfirmed
        case .boxFailed: notForgotten = AccountProfile.boxFailed
        case .accountDeletedLater, .cancelled, .givenUp: break
        case .notDone(let why): problem = .refused(why)
        default: problem = .unsure
        }
        look()
    }

    private func startedOver() {
        know(.nobody)
        (forgotYou, forgotten, joining) = ([], [], nil)
    }

    private func lost(_ errand: UInt64, _ request: HostRequest, _ why: LoginFailure.Why) {
        going[errand] = nil
        switch request {
        case .account: silent = .here
        case .login(let provider): failed(provider, why)
        case .renameMe, .choosePhoto, .useAccountPhoto, .removePhoto: unchanged(.unsure)
        case .nameComputer: hasFailedToName = true
        case .vouch(let number, _): vouched(number, .unsure)
        case .join:
            guard let joining else { return }
            let mayHaveJoined = joining.step == 3
            self.joining = joining.hearing(.ended(mayHaveJoined ? .unsure : .notDone(.failed)), now: now())
            look()
        default:
            doing = nil
            isInBrowser = false
            problem = .unsure
            look()
        }
    }
}

extension HostRequest {
    fileprivate var isLogin: Bool {
        if case .login = self { true } else { false }
    }

    fileprivate var isRemoval: Bool {
        if case .wasNotMe = self { true } else { false }
    }
}
