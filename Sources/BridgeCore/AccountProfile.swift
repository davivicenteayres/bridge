import Foundation

extension HostProvider {
    public var site: String {
        switch self {
        case .github: "GitHub"
        case .google: "Google"
        }
    }
}

public struct AccountOwner: Sendable, Equatable {
    public var name: String
    public let provider: HostProvider?
    public var photo: HostPhoto?
    public let hasAccountPhoto: Bool
    public let usesAccountPhoto: Bool

    public static let nobody = AccountOwner(name: "", provider: nil)

    public init(name: String, provider: HostProvider?, photo: HostPhoto? = nil, hasAccountPhoto: Bool = false, usesAccountPhoto: Bool = false) {
        self.name = name
        self.provider = provider
        self.photo = photo
        self.hasAccountPhoto = hasAccountPhoto
        self.usesAccountPhoto = usesAccountPhoto
    }

    public init(_ you: HostYou) {
        self.init(
            name: you.name ?? "", provider: you.provider, photo: you.photo, hasAccountPhoto: you.hasAccountPhoto,
            usesAccountPhoto: you.usesAccountPhoto)
    }

    public func closedLine(_ logins: [HostProvider]?) -> String? {
        guard let provider, let logins, !logins.contains(provider) else { return nil }
        return Words.ProfilePage.lastTime(site: provider.site)
    }

    public var providers: [HostProvider] { provider.map { [$0] } ?? [.github, .google] }

    public func sites(_ link: (HostProvider) -> String = { Words.ProfilePage.ofSite(site: $0.site) }) -> String { Words.either(providers.map(link)) }

    public var letter: String { name.trimmingCharacters(in: .whitespaces).first.map { $0.uppercased() } ?? "" }
}

public struct AccountProfile: Sendable {
    public struct Row: Sendable, Equatable, Identifiable {
        public let id: UInt64
        public let name: String
        public let line: String
        public let tag: String
        public let isGood: Bool
        public let system: HostAccount.System
        public let mayRemove: Bool
    }

    public struct Marked: Sendable, Equatable {
        public let title: String
        public let who: String
        public let cancel: String?
    }

    public struct Deleting: Sendable, Equatable {
        public let first: String
        public let rest: String
        public let yes: String
        public let isNow: Bool

        public func yes(with site: String) -> String {
            isNow ? Words.ProfileAsks.nowYesWith(site: site) : Words.ProfileAsks.weekYesWith(site: site)
        }
    }

    public let account: HostAccount
    public let computers: [HostComputer]
    public let owner: AccountOwner
    public let now: Date
    public let calendar: Calendar

    public init(account: HostAccount, computers: [HostComputer], owner: AccountOwner, now: Date = .now, calendar: Calendar = .current) {
        self.account = account
        self.computers = computers
        self.owner = owner
        self.now = now
        self.calendar = calendar
    }

    private func known(_ one: HostAccount.Computer) -> HostComputer? { computers.first { $0.machine == one.machine } }

    private func mayControl(_ one: HostAccount.Computer) -> Bool { !one.enteredByCode && known(one)?.controls != false }

    private func name(_ one: HostAccount.Computer) -> String? { one.isYou ? Words.ProfilePage.thisMac : known(one).map(ComputerHub.name) }

    private func entered(_ one: HostAccount.Computer) -> String { ComputerHub.entered(one.since, now: now, calendar: calendar) }

    private func enteredByCode(_ one: HostAccount.Computer) -> String {
        let at = Date(timeIntervalSince1970: Double(one.since))
        return calendar.isDate(at, inSameDayAs: now)
            ? Words.ProfilePage.byCodeToday(clock: Language.clock(at, calendar)) : Words.ProfilePage.byCodeOn(day: Language.day(at, calendar))
    }

    private static func capital(_ words: String) -> String { words.prefix(1).uppercased() + words.dropFirst() }

    private static func says(_ system: HostAccount.System) -> String {
        switch system {
        case .mac: Words.ProfilePage.saysMac + " "
        case .windows: Words.ProfilePage.saysWindows + " "
        case .linux: Words.ProfilePage.saysLinux + " "
        case .unknown: ""
        }
    }

    public var isBehind: Bool {
        account.machines.contains { !$0.isYou && !$0.isForgotten && $0.machine == nil }
            && computers.contains { one in !one.waiting && !account.machines.contains { $0.machine == one.machine } }
    }

    public var rows: [Row] {
        let me = account.machines.first(where: \.isYou)
        let hasASay = !account.hasNoOwner && me.map { !$0.isLoose && !$0.isForgotten } == true
        return account.machines.map { one in
            let name = name(one)
            let how = one.enteredByCode ? enteredByCode(one) : entered(one)
            let hasBridge = known(one) != nil
            let tag =
                one.isYou
                ? Words.ProfilePage.youAreHere
                : one.isForgotten
                    ? Words.ProfilePage.forgotten
                    : hasBridge ? Words.ProfilePage.linked : one.isLinkedToYou ? Words.ProfilePage.linkedToYours : Words.ProfilePage.notLinked
            return Row(
                id: one.number, name: name ?? Words.ProfilePage.another,
                line: one.isForgotten && !one.isYou ? Words.ProfilePage.forgottenByAnother : (name == nil ? Self.says(one.saysItIs) : "") + Self.capital(how),
                tag: tag, isGood: one.isYou || !one.isForgotten && hasBridge, system: one.saysItIs,
                mayRemove: hasASay && !one.isYou && !one.isLinkedToYou && !one.isForgotten)
        }
    }

    public var marked: Marked? {
        guard let deletion = account.deletion else { return nil }
        let at = Date(timeIntervalSince1970: Double(deletion.at))
        let asker = account.machines.first { $0.number == deletion.askedBy }
        let notYou = account.hasNoOwner ? "" : " " + Words.ProfileMarked.notYou(sites: owner.sites())
        let who =
            if asker?.isYou == true {
                Words.ProfileMarked.byYou
            } else if let asker, let name = name(asker) {
                Words.ProfileMarked.byNamed(name: name) + notYou
            } else if let asker {
                Words.ProfileMarked.byEntered(entered: entered(asker)) + notYou
            } else {
                Words.ProfileMarked.byAnother + notYou
            }
        let oldest = account.machines.filter { !$0.isYou && !$0.isForgotten && !$0.isLoose && mayControl($0) }.min { $0.since < $1.since }
        let isSilent = account.mayCancel || account.hasNoOwner
        return Marked(
            title: Words.ProfileMarked.title(day: Language.day(at, calendar), clock: Language.clock(at, calendar)), who: who,
            cancel: isSilent
                ? nil
                : oldest.map { one in
                    name(one).map { Words.ProfileMarked.cancelOn(name: $0) } ?? Words.ProfileMarked.cancelEntered(entered: entered(one))
                } ?? Words.ProfileMarked.cannotCancel)
    }

    public var notTold: String? {
        let names = account.machines.filter { !$0.isYou && account.notDelivered.contains($0.number) }
            .map { one in name(one).map { "“\($0)”" } ?? Words.People.another }
        if names.isEmpty { return nil }
        let who = Self.capital(Words.list(names))
        return names.count == 1 ? Words.ProfileAsks.notToldOne(who: who) : Words.ProfileAsks.notToldMany(who: who)
    }

    public var isAlone: Bool { account.machines.allSatisfy(\.isYou) }

    public var deleting: Deleting {
        if account.deletesNow { return Deleting(first: Words.ProfileAsks.now, rest: Words.ProfileAsks.noUndo, yes: Words.ProfileAsks.nowYes, isNow: true) }
        return Deleting(
            first: Words.ProfileAsks.week,
            rest: account.hasNoOwner
                ? Words.ProfileAsks.startsClean
                : Words.ProfileAsks.allTold,
            yes: Words.ProfileAsks.weekYes, isNow: false)
    }

    public static var noAccountPhoto: String { Words.ProfileRefusals.noAccountPhoto }
    public static var notConfirmed: String { Words.ProfileRefusals.notConfirmed }
    public static var boxFailed: String { Words.ProfileRefusals.boxFailed }
    public static var unsure: String { Words.ProfileRefusals.unsure }

    public static func refusal(_ why: HostAccountWhy) -> String {
        switch why {
        case .sameGroup: Words.ProfileRefusals.sameGroup
        case .notNewer: Words.ProfileRefusals.notNewer
        case .noPower: Words.ProfileRefusals.noPower
        case .notThere: Words.ProfileRefusals.notThere
        case .forgotten: Words.ProfileRefusals.forgotten
        case .needsUpdate: Words.ProfileRefusals.needsUpdate
        case .mayNotCancel: Words.ProfileRefusals.mayNotCancel
        case .noServer: Words.ProfileRefusals.noServer
        case .noAnswer: Words.ProfileRefusals.noAnswer
        case .moving:
            Words.ProfileRefusals.moving
        case .busy: Words.ProfileRefusals.busy
        default: Words.ProfileRefusals.nothingChanged
        }
    }
}

public struct LoginFailure: Sendable, Equatable {
    public enum Why: Sendable, Equatable {
        case noPage, lost
        case said(HostAccountWhy)
    }

    public let why: Why
    public let times: Int

    public init(why: Why, times: Int) {
        self.why = why
        self.times = times
    }

    public var mayNeedTheLog: Bool { times > 1 && (why == .noPage || why == .lost || why == .said(.noPort)) }

    public var mayEnterLater: Bool {
        [HostAccountWhy.noServer, .noAnswer, .notOpenYet, .providerBusy, .providerNoAnswer].contains { why == .said($0) } || mayNeedTheLog
    }

    public func lines(_ provider: HostProvider) -> [String] {
        let site = provider.site
        switch why {
        case .said(.saidNo), .said(.notAllowed): return [Words.ProfileLogin.saidNo(site: site)]
        case .said(.providerBusy), .said(.providerNoAnswer): return [Words.ProfileLogin.providerBusy(site: site)]
        case .said(.providerClosed): return [Words.ProfileLogin.providerClosed(site: site)]
        case .said(.notOpenYet): return [Words.ProfileLogin.notOpenYet]
        case .said(.needsUpdate): return [Words.ProfileRefusals.needsUpdate]
        case .said(.expired): return [Words.ProfileLogin.expired]
        case .said(.inAnotherAccount): return [Words.ProfileLogin.inAnotherAccount]
        case .said(.noServer): return [Words.ProfileRefusals.noServer]
        case .said(.noAnswer): return [Words.ProfileRefusals.noAnswer]
        case .said(.tooManyMachines): return [Words.ProfileLogin.tooManyMachines]
        case .said(.tooManyToday): return [Words.ProfileLogin.tooManyToday]
        case .said(.busy): return [Words.ProfileRefusals.busy]
        case .noPage, .lost, .said:
            let again = [Words.ProfileLogin.notOpened]
            return times > 1 ? again + [Words.ProfileLogin.reopen] : again
        }
    }
}

public enum DemoProfile: String, Sendable, CaseIterable {
    case profile, profileMarked, profileElsewhere, profileBlocked, profileDelete, profileRemoved, profileSwitch, profilePhoto, profileAway, enter, enterOther
    case enterSwitched, enterGithub

    public var owner: AccountOwner {
        let photo = self == .profilePhoto ? Self.photo : nil
        return AccountOwner(name: rawValue.hasPrefix("enter") ? "" : "Ana", provider: .github, photo: photo, hasAccountPhoto: photo != nil)
    }

    public static var photo: HostPhoto? {
        let side = HostPhoto.side
        let dots = (0..<side * side).flatMap { at -> [UInt8] in
            let (x, y) = (Double(at % side), Double(at / side))
            if (x - 84) * (x - 84) + (y - 44) * (y - 44) < 400 { return [255, 214, 90] }
            return y > 88 - 18 * sin(x / 26) ? [46, 120, 92] : [120, 170, 235]
        }
        return HostPhoto(pixels: Data(dots))
    }

    public func opening(owner: AccountOwner? = nil, now: Date = .now) -> AccountProfile {
        let day: UInt64 = 86_400
        let today = UInt64(now.timeIntervalSince1970)
        func id(_ at: UInt64) -> HostMachine? { HostMachine(String(repeating: "0\(at)", count: 32)) }
        func one(_ number: UInt64, _ system: HostAccount.System, _ since: UInt64, isYou: Bool = false, isForgotten: Bool = false, byCode: Bool = false)
            -> HostAccount.Computer
        {
            HostAccount.Computer(
                number: number, since: since, saysItIs: system, machine: number == 4 ? nil : id(number), isYou: isYou, isLinkedToYou: number != 4,
                isLoose: false, isForgotten: isForgotten, enteredByCode: byCode)
        }
        let isMarked = self == .profileMarked || self == .profileElsewhere
        let machines = [
            one(1, .mac, today - 17 * day, isYou: true),
            one(2, .windows, today - 18 * day, isForgotten: self == .profileBlocked || self == .profileDelete),
            one(3, .linux, today - 10 * day, byCode: true),
            one(4, .mac, today - 600),
        ]
        return AccountProfile(
            account: HostAccount(
                hasNoOwner: self == .profileBlocked, deletesNow: self == .profileSwitch, mayCancel: self == .profileMarked,
                deletion: isMarked ? .init(at: today + 7 * day, askedBy: 4) : nil, notDelivered: self == .profileDelete ? [2] : [],
                machines: self == .profileSwitch ? Array(machines.prefix(1)) : self == .profileRemoved ? Array(machines.dropLast()) : machines),
            computers: [(2, Words.DemoNames.tower, HostAccount.System.windows), (3, Words.DemoNames.server, .linux)].compactMap { at, name, system in
                id(at).map { HostComputer(machine: $0, name: name, system: system, controls: system != .linux, waiting: false) }
            }, owner: owner ?? self.owner, now: now)
    }
}
