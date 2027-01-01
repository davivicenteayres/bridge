import Foundation

public struct HostShown: Sendable, Equatable {
    public let agent: String
    public let there: String

    public init(agent: String, there: String) {
        self.agent = Self.clean(agent)
        self.there = Self.clean(there)
    }

    static let longestName = 60
    static let nameless = "sem nome"

    public static func clean(_ name: String) -> String {
        var kept = String.UnicodeScalarView()
        for scalar in name.unicodeScalars where kept.count <= longestName {
            switch scalar.properties.generalCategory {
            case .spaceSeparator, .lineSeparator, .paragraphSeparator: kept.append(" ")
            case .control: if scalar.properties.isWhitespace { kept.append(" ") }
            case .format, .surrogate, .privateUse, .unassigned: break
            default: if !quotes.contains(scalar), !scalar.properties.isDefaultIgnorableCodePoint { kept.append(scalar) }
            }
            if kept.last == " ", kept.dropLast().last.map({ $0 == " " }) ?? true { kept.removeLast() }
        }
        let isLong = kept.count > longestName
        let words = String(String.UnicodeScalarView(kept.prefix(longestName))).trimmingCharacters(in: .whitespaces)
        return words.isEmpty ? nameless : isLong ? words + "…" : words
    }

    private static let quotes: Set<Unicode.Scalar> = ["“", "”", "„", "‟", "\"", "«", "»", "＂"]
}

public enum HostCommand: String, CaseIterable, Sendable {
    case allow = "bridge-host allow"
    case findClaude = "bridge-host find-claude"
    case join = "bridge-host join"

    public static func within(_ line: String) -> String? {
        let found = allCases.map(\.rawValue).compactMap { one in line.range(of: one, options: .backwards).map { (one, $0.lowerBound) } }
        return found.max { $0.1 < $1.1 }?.0
    }
}

public struct HostPhrases: Sendable, Decodable {
    public static let fileName = "host-phrases"

    enum Box: String, CaseIterable { case open, message, sendAway, bringHere, join, vouch, forget, lookAndStop, everything }
    enum Step: String, CaseIterable { case asking, askingFirst, confirming, going, coming, big, slow, claude }
    enum End: String, CaseIterable {
        case arrived, arrivedAsleep, arrivedCopy, stillListed, stayed, stayedAsleep, unsettled, twoAwake, onHere, onHereAsleep, onHereCopy
        case cancelledComing, setAside, stopped, stoppedListed, opened, openedNotRead, delivered, queued, queuedBehindPermission, refused, noRoad
        case notSent, notConfirmed, boxFailed, cancelled, unsure, forgotten, joinAgain, notAnswered, tooLong, notOpen
    }
    enum Because: String, CaseIterable { case notConfirmed, boxFailed, lineLost, cancelled, twoAwake, forgotten, joinAgain, noAnswer }
    enum Update: String, CaseIterable { case agent, hint, presets }
    enum Left: String, CaseIterable { case skipsPermissions, readsOutside, notOpenFromOutside, claudeCodeWontRead, through }

    public enum Code: String, CaseIterable, Sendable {
        case title, looking, send, bring, branch, branchComes, changed, new, newMore, someoneElse, someoneElseComes, newProject, makes, makesHere, apart,
            apartThrough, noAddress,
            ignored, ignoredComes, stays
        case needsFolder, needsFolderComes, onlyTalk, onlyTalkComes, cannot, cannotComes, notSeen, notSeenComes
        case see, ordersTitle, ordersNote, ordersCome, ordersGo, refusing, added, removed, edited, counts, onlyMode, cut, skips, comes, goes, lastMinute
        case accept, refuse
    }

    private static let unreadable = "unreadable"
    private static let many = "many"
    private static let keptAside = "keptAside"
    private static let keptTalk = "keptTalk"
    private static let talkHere = "talkHere"
    private static let talkThere = "talkThere"
    private static let otherStuck = [unreadable, many, keptAside, keptTalk, talkHere, talkThere]
    private static let linux = "linux"
    private static let other = "other"

    private let box: [String: String]
    private let stuck: [String: String]
    private let noPresets: [String: String]
    private let update: [String: String]
    private let steps: [String: String]
    private let ends: [String: String]
    private let code: [String: String]
    private let because: [String: String]
    private let leftOut: [String: String]
    private let why: [String: String]

    var isWhole: Bool {
        box.keys.elementsEqual(Box.allCases)
            && Set(stuck.keys) == Set(HostStuck.May.allCases.map(\.rawValue) + Self.otherStuck)
            && Set(noPresets.keys) == [Self.linux, Self.other]
            && update.keys.elementsEqual(Update.allCases)
            && steps.keys.elementsEqual(Step.allCases) && ends.keys.elementsEqual(End.allCases) && code.keys.elementsEqual(Code.allCases)
            && because.keys.elementsEqual(Because.allCases) && leftOut.keys.elementsEqual(Left.allCases)
            && why.keys.elementsEqual(HostWhy.allCases)
    }

    public static func load(_ url: URL?) -> HostPhrases? {
        guard let url, let data = try? Data(contentsOf: url), let read = try? JSONDecoder().decode(HostPhrases.self, from: data)
        else { return nil }
        return read.isWhole ? read : nil
    }

    public func reason(_ asked: HostBox, _ shown: HostShown) -> String? {
        let which: Box? =
            switch asked.shows {
            case .pass(.lookAndStop): .lookAndStop
            case .pass(.everything): .everything
            case .leaves: .forget
            case .request:
                switch asked.request {
                case .open: .open
                case .say: .message
                case .sendAway: .sendAway
                case .bringHere: .bringHere
                case .join: .join
                case .vouch: .vouch
                case .agents, .stop, .stays, .turnOnHere, .cancelComing, .crossings, .sawKeptAside, .setUnreadableAside, .login, .logout, .account, .wasNotMe,
                    .deleteAccount, .cancelDeletion, .forget, .startAgain, .switchAccount, .renameMe, .choosePhoto, .useAccountPhoto,
                    .removePhoto, .nameComputer, .code:
                    nil
                }
            }
        let number = asked.typed.map { "\($0.prefix(3)) \($0.dropFirst(3))" }
        guard (which != .join && which != .vouch) || number != nil else { return nil }
        return which.map { fill(box[$0.rawValue], shown, ["number": number ?? ""]) }
    }

    public func step(_ at: HostErrand.Step, of request: HostRequest, _ shown: HostShown) -> String {
        switch at {
        case .asking:
            let which: Step =
                switch request {
                case .stays, .turnOnHere(_, .turnOnAnyway), .turnOnHere(_, .takeBack): .askingFirst
                default: .asking
                }
            return fill(steps[which.rawValue], shown)
        case .confirming: return fill(steps[Step.confirming.rawValue], shown)
        case .big(let big):
            let size = (big.bytes + 1_048_575) / 1_048_576
            let minutes = max(1, ((big.slowUntil == nil ? size : size * 4) + 59) / 60)
            let time = minutes == 1 ? "1 minuto" : "\(minutes) minutos"
            let asks = fill(steps[Step.big.rawValue], shown, ["size": String(size), "time": time])
            guard let until = big.slowUntil else { return asks }
            let day = Date(timeIntervalSince1970: Double(until)).formatted(
                .verbatim(
                    "\(day: .defaultDigits) de \(month: .wide)", locale: Locale(identifier: "pt_BR"), timeZone: .gmt,
                    calendar: Calendar(identifier: .gregorian)))
            return asks + " " + fill(steps[Step.slow.rawValue], shown, ["day": day])
        case .claude: return fill(steps[Step.claude.rawValue], shown)
        case .going(let at, let total):
            let percent = total == 0 ? 0 : Int(Double(min(at, total)) / Double(total) * 100)
            let which: Step = if case .bringHere = request { .coming } else { .going }
            return fill(steps[which.rawValue], shown, ["percent": String(percent)])
        }
    }

    public func left(_ left: HostLeftOut, _ shown: HostShown, through: (HostMachine) -> String) -> [String] {
        var said: [String] = []
        if left.skipsPermissions { said.append(fill(leftOut[Left.skipsPermissions.rawValue], shown)) }
        if left.readsOutside { said.append(fill(leftOut[Left.readsOutside.rawValue], shown)) }
        guard !said.isEmpty else { return [] }
        switch left.why {
        case .notOpenFromOutside: said.append(fill(leftOut[Left.notOpenFromOutside.rawValue], shown))
        case .claudeCodeWontRead: said.append(fill(leftOut[Left.claudeCodeWontRead.rawValue], shown))
        case .through(let machine): said.append(fill(leftOut[Left.through.rawValue], shown, ["through": HostShown.clean(through(machine))]))
        case nil: break
        }
        return said
    }

    public func end(_ ended: HostEnded, of request: HostRequest, _ shown: HostShown) -> String? {
        switch ended {
        case .moved(let moved): self.moved(moved, of: request, shown)
        case .here(let here): self.here(here, shown)
        case .crossings, .done(.agents), .code: nil
        case .setAside: say(.setAside, shown)
        case .unsure where request.isLook: say(.notAnswered, shown)
        case .unsure, .refused(.unsure), .done(.notDone(.unsure)): say(.unsure, shown)
        case .refused(let why), .done(.notDone(let why)):
            why.isNoClaude ? Self.sentence(word(why, shown)) : say(.refused, shown, ["why": word(why, shown)])
        case .done(.stopped(let stopped)): say(stopped.stillListed ? .stoppedListed : .stopped, shown)
        case .done(.opened(let opened)):
            say(opened.withoutReading ? .openedNotRead : .opened, HostShown(agent: opened.name, there: shown.there))
        case .done(.said(let said)): say(said == .delivered ? .delivered : said == .queued ? .queued : .queuedBehindPermission, shown)
        case .noRoad: say(.noRoad, shown)
        case .notSent: say(.notSent, shown)
        case .notConfirmed: say(.notConfirmed, shown)
        case .boxFailed: say(.boxFailed, shown)
        case .cancelled: say(.cancelled, shown)
        case .forgotten: say(.forgotten, shown)
        case .joinAgain: say(.joinAgain, shown)
        case .entered, .account, .accountDeletedLater, .joined, .notDone, .leftAccount, .accountChanged, .accountDeleted, .youChanged, .givenUp, .unknown,
            .computerNamed, .vouched, .forgot, .notForgot, .startAgain, .switchedAccount:
            nil
        }
    }

    public func code(_ word: Code) -> String { code[word.rawValue] ?? "" }

    public func code(_ there: HostCode, isComing: Bool) -> [String] {
        let nobody = HostShown(agent: "", there: "")
        var said = [fill(code[(isComing ? Code.branchComes : .branch).rawValue], nobody, ["branch": HostShown.clean(there.branch)])]
        if there.others > 0 { said.append(fill(code[Code.changed.rawValue], nobody, ["count": String(there.others)])) }
        if !there.new.isEmpty {
            let files = there.new.map(HostShown.clean).joined(separator: ", ")
            let which: Code = there.moreNew > 0 ? .newMore : .new
            said.append(fill(code[which.rawValue], nobody, ["files": files, "count": String(there.moreNew)]))
        }
        if there.someoneElse { said.append(code(isComing ? .someoneElseComes : .someoneElse)) }
        return said + [code(isComing ? .ignoredComes : .ignored), code(.stays)]
    }

    public func newProject(_ folder: String) -> String { project(.newProject, folder, "") }

    public func makes(_ folder: String, _ there: String, isComing: Bool) -> String { project(isComing ? .makesHere : .makes, folder, there) }

    public func apart(_ there: String) -> String { project(.apart, "", there) }
    public func apartThrough(_ name: String) -> String { project(.apartThrough, "", name) }

    private func project(_ which: Code, _ folder: String, _ there: String) -> String {
        fill(code[which.rawValue], HostShown(agent: "", there: there), ["project": HostShown.clean(folder)])
    }

    public func orders(of request: HostRequest, _ shown: HostShown) -> String {
        let which: Code = if case .bringHere = request { .ordersCome } else { .ordersGo }
        return fill(code[which.rawValue], shown)
    }

    public func counts(_ change: HostClaudeChange) -> String {
        guard !change.lines.isEmpty || change.isCut else { return code(.onlyMode) }
        return fill(code[Code.counts.rawValue], HostShown(agent: "", there: ""), ["come": String(change.come), "go": String(change.go)])
    }

    public func noCode(_ ended: HostEnded?, isComing: Bool, _ shown: HostShown) -> String {
        switch ended {
        case .refused(let why) where why != .unsure, .done(.notDone(let why)) where why != .unsure:
            fill(code[(isComing ? Code.cannotComes : .cannot).rawValue], HostShown(agent: "", there: ""), ["why": word(why, shown)])
        default: code(isComing ? .notSeenComes : .notSeen)
        }
    }

    public func notAsked(_ why: HostUnasked, _ shown: HostShown) -> String {
        say(why == .tooLong ? .tooLong : .notOpen, shown)
    }

    public func stuck(_ may: HostStuck.May, _ shown: HostShown) -> String { fill(stuck[may.rawValue], shown) }

    public func stuck(_ one: HostStuck, _ shown: HostShown, now: Date = .now) -> String {
        let talks = [(Self.talkHere, one.two?.here), (Self.talkThere, one.two?.there)].compactMap { which, stands -> String? in
            guard let stands, let changed = stands.changed else { return nil }
            let at = Date(timeIntervalSince1970: Double(changed))
            return fill(stuck[which], shown, ["when": Self.when(at, now: now), "more": Self.more(stands.messages)])
        }
        return ([stuck(one.may, shown)] + talks).joined(separator: " ")
    }

    static func when(_ at: Date, now: Date) -> String {
        let (calendar, locale) = (Calendar.current, Locale(identifier: "pt_BR"))
        let yesterday = calendar.date(byAdding: .day, value: -1, to: now)
        let day =
            if calendar.isDate(at, inSameDayAs: now) { "hoje" } else if let yesterday, calendar.isDate(at, inSameDayAs: yesterday) { "ontem" } else {
                "em "
                    + at.formatted(
                        .verbatim("\(day: .defaultDigits) de \(month: .wide)", locale: locale, timeZone: calendar.timeZone, calendar: calendar))
            }
        let clock = at.formatted(
            .verbatim(
                "\(hour: .twoDigits(clock: .twentyFourHour, hourCycle: .zeroBased)):\(minute: .twoDigits)", locale: locale,
                timeZone: calendar.timeZone, calendar: calendar))
        return "\(day) às \(clock)"
    }

    private static func more(_ messages: UInt64?) -> String {
        switch messages {
        case nil: ""
        case 0: ", sem mensagens novas desde que se separaram"
        case 1: ", com 1 mensagem nova desde que se separaram"
        case .some(let many): ", com \(many) mensagens novas desde que se separaram"
        }
    }

    public func keptAside(_ kept: HostKeptAside) -> String {
        let shown = HostShown(agent: kept.name ?? "um agente", there: "")
        guard let commit = kept.commit else { return fill(stuck[Self.keptTalk], shown, ["folder": kept.folder]) }
        return fill(stuck[Self.keptAside], shown, ["folder": kept.folder, "commit": commit.text])
    }

    public func end(_ errand: HostErrand) -> String? {
        errand.ended.flatMap { end($0, of: errand.request, errand.shown) }
    }

    public func noPresets(on system: HostAccount.System?, _ there: String) -> String {
        fill(noPresets[system == .linux ? Self.linux : Self.other], HostShown(agent: "", there: there))
    }

    public var updateHere: String { update[Update.agent.rawValue] ?? "" }
    public var updateHint: String { update[Update.hint.rawValue] ?? "" }

    public func updateForPresets(_ there: String) -> String {
        fill(update[Update.presets.rawValue], HostShown(agent: "", there: there))
    }

    public func many(_ count: Int) -> String {
        fill(stuck[Self.many], HostShown(agent: "", there: ""), ["count": String(count)])
    }

    public func unreadable(_ count: Int) -> String {
        fill(stuck[Self.unreadable], HostShown(agent: "", there: ""), ["count": String(count)])
    }

    public func twoAwake(_ shown: HostShown) -> String { say(.twoAwake, shown) }

    private func moved(_ moved: HostMoved, of request: HostRequest, _ shown: HostShown) -> String {
        let isComing = if case .bringHere = request { true } else { false }
        let (here, there) = ("aqui", "em \(shown.there)")
        let places = ["where": isComing ? here : there, "origin": isComing ? there : here]
        switch moved {
        case .arrived(.awake): return say(.arrived, shown, places)
        case .arrived(.asleep): return say(.arrivedAsleep, shown, places)
        case .arrived(.copyAwake): return say(.arrivedCopy, shown, places)
        case .arrivedStillListed(let arrival): return self.moved(.arrived(arrival), of: request, shown) + " " + say(.stillListed, shown, places)
        case .stayed(.twoAwake), .unsettled(.twoAwake): return say(.twoAwake, shown)
        case .stayed(.refused(.stoppedNotBack)):
            return say(.stayedAsleep, shown, places.merging(["why": word(.stoppedNotBack, shown)]) { $1 })
        case .stayed(let why): return say(.stayed, shown, places.merging(["why": word(why, shown)]) { $1 })
        case .unsettled(let why): return say(.unsettled, shown, ["why": word(why, shown)])
        }
    }

    private func here(_ here: HostHere, _ shown: HostShown) -> String {
        switch here {
        case .back, .arrived(.awake), .thePersonTurnedItOn: say(.onHere, shown)
        case .backAsleep, .arrived(.asleep): say(.onHereAsleep, shown)
        case .copyAwake, .arrived(.copyAwake): say(.onHereCopy, shown)
        case .neverArrives, .gaveWay: say(.cancelledComing, shown)
        }
    }

    private func say(_ end: End, _ shown: HostShown, _ more: [String: String] = [:]) -> String {
        fill(ends[end.rawValue], shown, more)
    }

    private func word(_ why: HostWhy, _ shown: HostShown) -> String { fill(self.why[why.rawValue], shown) }

    private static func sentence(_ words: String) -> String { words.prefix(1).uppercased() + words.dropFirst() + "." }

    private func word(_ because: HostBecause, _ shown: HostShown) -> String {
        let which: Because
        switch because {
        case .refused(let why): return word(why, shown)
        case .notConfirmed: which = .notConfirmed
        case .boxFailed: which = .boxFailed
        case .lineLost: which = .lineLost
        case .cancelled: which = .cancelled
        case .twoAwake: which = .twoAwake
        case .forgotten: which = .forgotten
        case .joinAgain: which = .joinAgain
        case .noAnswer: which = .noAnswer
        }
        return fill(self.because[which.rawValue], shown)
    }

    private func fill(_ phrase: String?, _ shown: HostShown, _ more: [String: String] = [:]) -> String {
        let words = more.merging(["agent": shown.agent, "there": shown.there]) { $1 }
        var (out, rest) = ("", Substring(phrase ?? ""))
        while let open = rest.firstIndex(of: "{"), let close = rest[open...].firstIndex(of: "}") {
            out += rest[..<open] + (words[String(rest[rest.index(after: open)..<close])] ?? "")
            rest = rest[rest.index(after: close)...]
        }
        return out + rest
    }
}

extension Collection where Element == String {
    fileprivate func elementsEqual<Key: RawRepresentable<String>>(_ keys: [Key]) -> Bool {
        Set(self) == Set(keys.map(\.rawValue))
    }
}
