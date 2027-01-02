import Foundation

public enum ComputerHub {
    public typealias Machine = FirstOpen.Machine

    public static let home = "home"
    static let mostAround = 4

    public enum Reach: Equatable, Sendable {
        case looking, silent, withoutClaude
        case answers(agents: Int)
    }

    public enum Opens: Equatable, Sendable { case home, panel, join }

    struct State: Equatable {
        let line: String
        let isWell: Bool
        let isLinked: Bool

        init(_ reach: Reach) {
            switch reach {
            case .looking: (line, isWell, isLinked) = (Words.Hub.looking, true, false)
            case .withoutClaude: (line, isWell, isLinked) = (Words.Hub.noClaude, false, true)
            case .silent: (line, isWell, isLinked) = (Words.Hub.silent, false, false)
            case .answers(let agents): (line, isWell, isLinked) = (ComputerHub.count(agents), true, true)
            }
        }
    }

    public struct Home: Equatable, Sendable {
        let name: String
        let drawn: Machine
        public let reach: Reach

        public init(name: String, drawn: Machine, reach: Reach) {
            self.name = name
            self.drawn = drawn
            self.reach = reach
        }
    }

    public struct Spoke: Equatable, Sendable, Identifiable {
        public let id: String
        public let name: String
        public var line: String
        public let under: String?
        public var entered: String?
        public let isWell: Bool
        public let isLinked: Bool
        public let opens: Opens
        let drawn: Machine
        public var tiedTo: [String] = []
        public var tied: String?
    }

    public struct Around: Equatable, Sendable {
        public let seen: [Spoke]
        public let rest: [Spoke]
        public let places: Int
        public var isFull: Bool { places == seen.count }

        public init(_ spokes: [Spoke]) {
            seen = Array(spokes.prefix(mostAround))
            rest = Array(spokes.dropFirst(mostAround))
            places = min(mostAround, seen.count + 1)
        }
    }

    static func count(_ agents: Int) -> String { agents == 0 ? Words.Card.none : Words.Card.agents(count: agents) }

    public static func entered(_ since: UInt64, now: Date, calendar: Calendar = .current, isYours: Bool = false) -> String {
        let at = Date(timeIntervalSince1970: Double(since))
        if calendar.isDate(at, inSameDayAs: now) {
            let clock = Language.clock(at, calendar)
            return isYours ? Words.Join.yoursToday(clock: clock) : Words.Hub.joinedToday(clock: clock)
        }
        let day = Language.day(at, calendar)
        return isYours ? Words.Join.yoursOn(day: day) : Words.Hub.joinedOn(day: day)
    }

    private static func called(_ name: String?) -> String? {
        name.map(HostShown.clean).flatMap { $0 == HostShown.nameless ? nil : $0 }
    }

    private static func called(_ system: HostAccount.System?) -> String {
        switch system {
        case .mac: Words.Hub.aMac
        case .windows: Words.Hub.aWindows
        case .linux: Words.Hub.aLinux
        case .unknown, nil: Words.Hub.other
        }
    }

    private static func drawn(_ system: HostAccount.System?) -> Machine {
        switch system {
        case .mac, .unknown, nil: .note
        case .windows: .desk
        case .linux: .server
        }
    }

    public static func name(of computer: HostComputer) -> String { called(computer.name) ?? called(computer.system) }

    public static func spokes(
        home: Home?, computers: [HostComputer], lists: [HostMachine: HostAgentList], problems: Set<HostMachine>,
        withoutClaude: Set<HostMachine> = [],
        paths: [HostMachine: HostPath] = [:], account: [HostAccount.Computer] = [], toldNames: [UInt64: String] = [:],
        standing: HostStanding = .fine, now: Date = .now,
        calendar: Calendar = .current
    ) -> [Spoke] {
        func joined(_ one: HostComputer) -> Spoke {
            let since = account.first { $0.machine == one.machine }?.since
            let entered = called(one.name) == nil ? since.map { entered($0, now: now, calendar: calendar) } : nil
            if let cut = cutWord(standing) ?? one.stopped?.word {
                return Spoke(
                    id: one.machine.text, name: name(of: one), line: cut, under: nil, entered: entered, isWell: false, isLinked: false, opens: .panel,
                    drawn: drawn(one.system))
            }
            let path = paths[one.machine]
            let isLost = path?.how == .noAnswer
            let lacksClaude = !isLost && withoutClaude.contains(one.machine)
            let isSilent = isLost || problems.contains(one.machine)
            let answered: Reach = lists[one.machine].map { .answers(agents: $0.agents.count) } ?? .looking
            let reach: Reach = lacksClaude ? .withoutClaude : isSilent ? .silent : answered
            let way = isLost ? nil : path.map { $0.how == .direct ? Words.Hub.direct : Words.Hub.byInternet }
            let isOnTheWay = reach == .looking && way != nil && !one.waiting
            let state = State(reach)
            let seen = isLost ? path?.lastSeen.map { seenAgo($0, now: now) } : nil
            let isWell = !one.waiting && state.isWell
            let wellUnder = entered ?? (isOnTheWay ? nil : way)
            let under = isWell ? wellUnder : lacksClaude ? way : seen
            return Spoke(
                id: one.machine.text, name: name(of: one), line: one.waiting ? Words.Hub.firstMeeting : isOnTheWay ? way ?? state.line : state.line,
                under: one.waiting ? Words.Hub.keepBoth : under, entered: isWell ? nil : entered, isWell: isWell,
                isLinked: isOnTheWay || !one.waiting && state.isLinked, opens: .panel, drawn: drawn(one.system))
        }
        func alone(_ one: HostAccount.Computer) -> Spoke {
            Spoke(
                id: "account:\(one.number)", name: called(toldNames[one.number]) ?? called(one.saysItIs), line: Words.Hub.noLink,
                under: entered(one.since, now: now, calendar: calendar),
                isWell: true, isLinked: false, opens: .join, drawn: drawn(one.saysItIs))
        }
        let mine = home.map { home in
            let state = State(home.reach)
            return Spoke(
                id: Self.home, name: home.name, line: state.line, under: Words.Hub.bySsh, isWell: state.isWell, isLinked: state.isLinked,
                opens: .home, drawn: home.drawn)
        }
        return (mine.map { [$0] } ?? []) + computers.map(joined)
            + account.filter { one in !one.isYou && !one.isForgotten && !computers.contains { $0.machine == one.machine } }.map(alone)
    }

    private static let mostNamed = 3

    static func tiedLine(_ names: [String]) -> String? {
        let names = names.map { isUnnamed($0) ? $0.prefix(1).lowercased() + $0.dropFirst() : $0 }
        guard !names.isEmpty else { return nil }
        guard names.count > mostNamed else { return Words.Hub.tied(names: Words.list(names)) }
        let first = names.prefix(mostNamed - 1).joined(separator: ", ")
        return Words.Hub.tiedMore(names: first, more: String(names.count - mostNamed + 1))
    }

    public static func withTies(
        _ spokes: [Spoke], links: [HostAccount.Link], account: [HostAccount.Computer], twin: HostMachine? = nil
    ) -> [Spoke] {
        let named = Dictionary(spokes.map { ($0.id, $0.name) }, uniquingKeysWith: { first, _ in first })
        let ids = Dictionary(
            account.map { one in
                let id = one.machine.map { named[$0.text] == nil && $0 == twin ? home : $0.text }
                return (one.number, id ?? "account:\(one.number)")
            }, uniquingKeysWith: { first, _ in first })
        let pairs = links.map { (ids[$0.one], ids[$0.other]) }
        return spokes.map { spoke in
            var spoke = spoke
            spoke.tiedTo = pairs.compactMap { from, to in
                let other = from == spoke.id ? to : to == spoke.id ? from : nil
                return other.flatMap { $0 != spoke.id && named[$0] != nil ? $0 : nil }
            }
            spoke.tied = tiedLine(spoke.tiedTo.compactMap { named[$0] })
            if spoke.opens == .join, let tied = spoke.tied { spoke.line = tied }
            return spoke
        }
    }

    public static func entered(_ name: String, since: UInt64?, now: Date = .now) -> String? {
        isUnnamed(name) ? since.map { entered($0, now: now) } : nil
    }

    static func isUnnamed(_ name: String) -> Bool { [HostAccount.System.mac, .windows, .linux, nil].contains { called($0) == name } }

    static func quoted(_ name: String, since: UInt64?, now: Date) -> String {
        "“\(name)”" + (entered(name, since: since, now: now).map { " (\($0))" } ?? "")
    }

    public static func since(_ account: [HostAccount.Computer]) -> [HostMachine: UInt64] {
        Dictionary(account.compactMap { one in one.machine.map { ($0, one.since) } }, uniquingKeysWith: max)
    }

    static func seenAgo(_ last: UInt64, now: Date) -> String {
        let minutes = Int(((now.timeIntervalSince1970 - Double(last)) / 60).rounded(.down))
        return switch minutes {
        case ..<1: Words.Hub.agoLess
        case ..<60: Words.Hub.agoMinutes(count: minutes)
        case ..<1440: Words.Hub.agoHours(count: minutes / 60)
        default: Words.Hub.agoDays(count: minutes / 1440)
        }
    }

    public static func standingLine(_ standing: HostStanding) -> String? {
        switch standing {
        case .fine: return nil
        case .cut: return Words.Hub.noAccount
        case .anotherAccount:
            return Words.Hub.otherAccount
        case .loosens(let at):
            return Words.Hub.until(day: Language.day(Date(timeIntervalSince1970: Double(at))))
        }
    }

    public static func cutWord(_ standing: HostStanding) -> String? {
        switch standing {
        case .cut: Words.Hub.enterAccount
        case .anotherAccount: Words.Hub.fromOther
        case .fine, .loosens: nil
        }
    }

    public static func enterWord(_ standing: HostStanding, among computers: [HostComputer]) -> String? {
        guard !computers.isEmpty, standing != .fine else { return nil }
        return standing == .anotherAccount ? Words.Hub.openProfile : Words.Hub.enter
    }

    public struct AwakeNote: Equatable, Sendable {
        public let line: String
        public let details: String
    }

    public static func awakeNote(guests: Int, on mac: MacHostState?) -> AwakeNote? {
        guard guests > 0 else { return nil }
        let sleepsWithTheLid = mac?.lidOpen != nil && mac?.externalDisplay != true
        let details = [Words.StaysAwake.mac] + (sleepsWithTheLid ? [Words.StaysAwake.lid] : [])
        return AwakeNote(line: Words.StaysAwake.line(count: guests), details: details.joined(separator: " "))
    }

    public static func pontesLines(
        _ standing: HostStanding, _ reach: HostReach?, among computers: [HostComputer], since: [HostMachine: UInt64] = [:]
    ) -> [String] {
        guard !computers.isEmpty, let line = standingLine(standing) else { return reachLines(reach, among: computers, since: since) }
        return [line] + (cutWord(standing) == nil ? reachLines(reach, among: computers, since: since) : [])
    }

    public static func reachLines(_ reach: HostReach?, among computers: [HostComputer], since: [HostMachine: UInt64] = [:], now: Date = .now) -> [String] {
        guard let reach else { return [] }
        let server =
            reach.server == .noAnswer
            ? [
                Words.Hub.noServer
            ] : []
        return server
            + computers.filter { reach.wrongClocks.contains($0.machine) }.map {
                Words.Hub.clocks(name: quoted(name(of: $0), since: since[$0.machine], now: now))
            }
    }

    public static var awayTitle: String { Words.Hub.awayTitle }
    public static var awayLine: String { Words.Hub.awayLine }

    public static func twin(_ heard: HostMachine?, ours: HostMachine?, among computers: [HostComputer]) -> HostMachine? {
        guard heard != ours else { return nil }
        return computers.first { $0.machine == heard && $0.system == .windows && !$0.waiting }?.machine
    }

    public static func opensInstead(_ all: [Spoke], twin: HostMachine?, home: Reach) -> Bool {
        guard let twin, !State(home).isLinked else { return false }
        return all.contains { $0.id == twin.text && $0.isLinked }
    }

    public static func holds(_ held: Bool, showsAway: Bool, isBusy: Bool) -> Bool { showsAway || held && isBusy }

    public static func place(_ chosen: String, twin: HostMachine?, isAway: Bool) -> String {
        guard let twin else { return chosen }
        return chosen == (isAway ? Self.home : twin.text) ? (isAway ? twin.text : Self.home) : chosen
    }

    public static func asOne(_ all: [Spoke], twin: HostMachine?, isAway: Bool) -> [Spoke] {
        guard let twin, let same = all.first(where: { $0.id == twin.text }) else { return all }
        guard isAway else { return all.filter { $0.id != twin.text } }
        return all.filter { $0.id != twin.text }.map { $0.id == Self.home ? same : $0 }
    }

    public static func mayBeHome(_ one: HostComputer, hasHome: Bool) -> Bool { hasHome && one.system == .windows }

    public static func forgottenLines(
        _ forgotten: [HostForgotten], names: [HostMachine: String], just: HostMachine? = nil,
        since: [HostMachine: UInt64] = [:], now: Date = .now
    ) -> [String] {
        func called(_ machine: HostMachine) -> String {
            names[machine].map { quoted($0, since: since[machine], now: now) } ?? Words.Forgetting.some
        }
        let waiting = forgotten.filter { !$0.notTold.isEmpty }
        let told = just.flatMap { just in waiting.contains { $0.machine == just } ? nil : Words.Forgetting.wasForgotten(name: called(just)) }
        return [told].compactMap(\.self)
            + waiting.map { one in
                let others = one.notTold.map { names[$0] ?? Words.People.another }
                let (name, all) = (called(one.machine), Words.list(others))
                return others.count == 1
                    ? Words.Forgetting.oneWaits(name: name, others: all) : Words.Forgetting.manyWait(name: name, others: all)
            }
    }

    public static let view = CGRect(x: 0, y: 0, width: 1180, height: 340)
    static let places: [(x: Double, y: Double)] = [(-285, -122), (285, -122), (-285, 122), (285, 122)]

    private static func tie(_ stage: FirstOpen.Stage, _ from: (x: Double, y: Double), _ to: (x: Double, y: Double), clear: Double) -> FirstOpen.Shape {
        let isBeside = from.y == to.y
        let out = isBeside ? (from.y < 0 ? -230.0 : 70) : from.x == to.x ? 0 : 230
        let bend = (x: (from.x + to.x) / 2, y: (from.y + to.y) / 2 + out)
        let steps = 40
        let points = (0...steps).compactMap { step -> SVGPoint? in
            let u = Double(step) / Double(steps)
            func at(_ a: Double, _ b: Double, _ c: Double) -> Double { (1 - u) * (1 - u) * a + 2 * u * (1 - u) * b + u * u * c }
            let here = (x: at(from.x, bend.x, to.x), y: at(from.y, bend.y, to.y))
            let isClear = [from, to].allSatisfy { hypot(here.x - $0.x, here.y - $0.y) >= clear }
            return isClear ? stage.project(here.x, here.y) : nil
        }
        return FirstOpen.Shape(form: .poly(points, closed: false), stroke: .flat(.link, 0.9), width: 2.5, dash: [1, 7])
    }

    private static func ties(_ stage: FirstOpen.Stage, _ seen: [Spoke], clear: Double) -> [FirstOpen.Shape] {
        seen.indices.flatMap { from in
            seen.indices.dropFirst(from + 1).filter { seen[from].tiedTo.contains(seen[$0].id) }.map {
                tie(stage, places[from], places[$0], clear: clear)
            }
        }
    }

    public static func layers(here: Machine, _ around: Around, chosen: String) -> [FirstOpen.Layer] {
        let stage = FirstOpen.Stage(x: 590, y: 178, zoom: 1, calm: true)
        let centre = 78.0, far = 50.0
        var lit = stage.floor(1) + ties(stage, around.seen, clear: far + 6)
        var faded: [FirstOpen.Shape] = []
        var gray: [FirstOpen.Shape] = []
        var live: [FirstOpen.Shape] = []
        for (at, place) in places.prefix(around.places).enumerated() {
            guard at < around.seen.count else {
                lit += stage.emptyPlate(place.x, place.y, far, alpha: 1)
                continue
            }
            let spoke = around.seen[at]
            let edge: FirstOpen.Tint = spoke.id == chosen ? .ink : spoke.isLinked ? .live : .ring
            let drawn =
                stage.plate(place.x, place.y, far, alpha: 1, grown: 1, edge: edge)
                + stage.standing(spoke.drawn, .init(x: place.x, y: place.y, size: 0.82), alpha: 1, agent: nil, clock: 0)
            if spoke.isLinked { lit += drawn } else { faded += drawn }
            guard spoke.opens != .join else { continue }
            let span = FirstOpen.Span(SVGPoint(0, 0), SVGPoint(place.x, place.y), centre, far)
            if spoke.isLinked {
                live += stage.bridge(span, built: 1, start: .live, end: .live)
            } else {
                gray += stage.bridge(span, built: 1, start: .ring, end: .ring)
            }
        }
        let middle =
            stage.plate(0, 0, centre, alpha: 1, grown: 1, edge: .link)
            + stage.standing(here, .init(x: 0, y: 0, size: 1.15), alpha: 1, agent: nil, clock: 0)
        return [.init(alpha: 1, shapes: lit), .init(alpha: 0.5, shapes: faded + gray), .init(alpha: 1, shapes: middle + live)]
    }
}

public struct DemoHub: Sendable {
    public let computers: [HostComputer]
    public let account: [HostAccount.Computer]
    public let links: [HostAccount.Link]
    public let choosesAnother: Bool
    public let asksToForget: Bool
    public let forgets: Bool
    public let isHomeOff: Bool
    public let startsAgain: Bool
    public let wasForgottenByAll: Bool
    public let wasForgottenByServer: Bool
    public let news: [HostEvent]
    public let shows: DemoHostDesk.Shows?
    public let showsAllStuck: Bool
    public let twin: HostMachine?
    public let isAway: Bool
    public let standing: HostStanding
    public let guests: Int
    public let opensUse: Bool
    public static let laptop = HostMachine(String(repeating: "06", count: 32))

    private static func used(by one: HostComputer, isCut: Bool, now: UInt64) -> HostUsed {
        let hour: UInt64 = 3600
        return HostUsed(
            machine: one.machine, name: one.name,
            times: [
                .init(.wrote, .direct, .done, first: now - 4 * hour, last: now - 3 * hour, count: 3),
                .init(.opened, .direct, .done, first: now - 4 * hour, last: now - 4 * hour),
                .init(.stopped, .internet, .notDone, first: now - 26 * hour, last: now - 26 * hour),
                .init(.brought, .internet, .done, first: now - 27 * hour, last: now - 27 * hour),
                .init(.opened, .internet, .refused, first: now - 50 * hour, last: now - 49 * hour, count: 2),
            ], cut: isCut ? now - 60 * hour : nil)
    }

    public init?(word: String, now: Date = .now) {
        guard
            [
                "hub", "hubOther", "hubFull", "hubThree", "hubFive", "hubForget", "hubOne", "hubAway", "hubCut", "hubForgot", "hubStuck",
                "hubStuckAll", "hubBig", "hubBox", "hubOrders", "hubNoClaude", "hubNobody", "hubOpens", "hubHomeForget", "hubHomeOff", "hubStopped",
                "hubNew", "hubAwake", "film", "hubUsed", "startAgain", "startAgainAll", "startAgainServer",
            ]
            .contains(word)
        else { return nil }
        func one(_ at: Int, _ name: String?, _ system: HostAccount.System, waiting: Bool = false) -> HostComputer? {
            HostMachine(String(repeating: "0\(at)", count: 32)).map {
                HostComputer(
                    machine: $0, name: name, system: system, controls: false, waiting: waiting,
                    stopped: system == .linux && word == "hubStopped" ? .twoOfIt : nil)
            }
        }
        func entered(_ number: UInt64, _ since: UInt64, _ machine: HostMachine?) -> HostAccount.Computer {
            HostAccount.Computer(
                number: number, since: since, saysItIs: .mac, machine: machine, isYou: false, isLinkedToYou: machine != nil, isLoose: false,
                isForgotten: false, enteredByCode: false)
        }
        shows =
            switch word {
            case "hubStuck", "hubStuckAll": .stuck
            case "hubBig": .big
            case "hubBox": .box
            case "hubOrders": .orders
            case "hubNoClaude": .noClaude
            case "hubNobody": .nobody
            case "film": .film
            default: nil
            }
        showsAllStuck = word == "hubStuckAll"
        choosesAnother = ["hubOther", "hubForget", "hubBig", "hubBox", "hubOrders", "hubCut", "hubNoClaude", "hubNobody", "hubStopped", "hubUsed"].contains(
            word)
        standing = word == "hubCut" ? .cut : .fine
        guests = ["hubAwake", "hubHomeOff"].contains(word) ? 2 : 0
        opensUse = word == "hubUsed"
        asksToForget = word == "hubForget" || word == "hubHomeForget"
        isHomeOff = word == "hubHomeOff"
        forgets = word == "hubForgot"
        startsAgain = word.hasPrefix("startAgain")
        wasForgottenByAll = word == "startAgainAll"
        wasForgottenByServer = word == "startAgainServer"
        isAway = word == "hubAway"
        let isFilm = word == "film"
        let isTied = word == "hubThree" || word == "hubFive" || isFilm
        let same =
            isAway || isTied || word == "hubOne" || word == "hubHomeForget" ? one(7, isFilm ? Words.DemoNames.tower : "Windows", .windows) : nil
        twin = isFilm ? nil : same?.machine
        let server = one(2, Words.DemoNames.server, .linux)
        let direct =
            server.map {
                [
                    HostEvent.path(HostPath(machine: $0.machine, how: word == "hubBig" || isFilm ? .internet : .direct)),
                    .used(Self.used(by: $0, isCut: word == "hubUsed", now: UInt64(now.timeIntervalSince1970))),
                ]
            } ?? []
        guard word != "hubNew" else {
            (news, computers, links, account) = ([], [], [], [])
            return
        }
        guard word == "hubFull" else {
            news = direct + (same.map { [.path(HostPath(machine: $0.machine, how: isFilm ? .direct : .internet))] } ?? [])
            let cloud = word == "hubFive" ? one(8, Words.DemoNames.cloud, .linux) : nil
            computers = [same, server, cloud].compactMap(\.self)
            let since = UInt64(now.timeIntervalSince1970) - 600
            let loose = word == "hubFive" ? [entered(9, since, nil)] : []
            account = isTied ? zip([7, 2, 8], computers).map { entered($0, since, $1.machine) } + loose : []
            links = isTied ? [.init(2, 7), .init(2, 8), .init(7, 8), .init(7, 9)] : []
            return
        }
        let unnamed = one(4, nil, .mac)
        let threeHoursAgo = UInt64(now.timeIntervalSince1970) - 3 * 3600 - 60
        news =
            direct
            + (unnamed.map {
                [
                    .path(HostPath(machine: $0.machine, how: .noAnswer, lastSeen: threeHoursAgo)),
                    .reach(HostReach(server: .ok, wrongClocks: [$0.machine])),
                ]
            } ?? [])
        computers = [server, one(3, Words.DemoNames.meetingRoom, .windows, waiting: true), unnamed, one(5, Words.DemoNames.shop, .windows)].compactMap(\.self)
        let since = UInt64(now.timeIntervalSince1970) - 600
        links = []
        account = [entered(3, since, nil), entered(4, since - 1_500_000, unnamed?.machine)]
    }
}
