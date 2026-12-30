import Foundation

public enum ComputerHub {
    public typealias Machine = FirstOpen.Machine

    public static let home = "home"
    static let mostAround = 4

    public enum Reach: Equatable, Sendable {
        case looking, silent
        case answers(agents: Int)
    }

    public enum Opens: Equatable, Sendable { case home, panel, join }

    struct State: Equatable {
        let line: String
        let isWell: Bool
        let isLinked: Bool

        init(_ reach: Reach) {
            switch reach {
            case .looking: (line, isWell, isLinked) = ("Procurando…", true, false)
            case .silent: (line, isWell, isLinked) = ("Não responde agora", false, false)
            case .answers(let agents): (line, isWell, isLinked) = (ComputerHub.count(agents), true, true)
            }
        }
    }

    public struct Home: Equatable, Sendable {
        let name: String
        let drawn: Machine
        let reach: Reach

        public init(name: String, drawn: Machine, reach: Reach) {
            self.name = name
            self.drawn = drawn
            self.reach = reach
        }
    }

    public struct Spoke: Equatable, Sendable, Identifiable {
        public let id: String
        public let name: String
        public let line: String
        public let under: String?
        public let isWell: Bool
        public let isLinked: Bool
        public let opens: Opens
        let drawn: Machine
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

    static func count(_ agents: Int) -> String {
        agents == 0 ? "nenhum agente" : agents == 1 ? "1 agente" : "\(agents) agentes"
    }

    public static func entered(_ since: UInt64, now: Date, calendar: Calendar = .current) -> String {
        let at = Date(timeIntervalSince1970: Double(since))
        let style = Date.FormatStyle(locale: Locale(identifier: "pt_BR"), calendar: calendar, timeZone: calendar.timeZone)
        if calendar.isDate(at, inSameDayAs: now) {
            return "entrou hoje, \(at.formatted(style.hour(.twoDigits(amPM: .omitted)).minute(.twoDigits)))"
        }
        return "entrou em \(at.formatted(style.day().month(.wide)))"
    }

    private static func called(_ name: String?) -> String? {
        name.map(HostShown.clean).flatMap { $0 == HostShown.nameless ? nil : $0 }
    }

    private static func called(_ system: HostAccount.System?) -> String {
        switch system {
        case .mac: "Um Mac"
        case .windows: "Um Windows"
        case .linux: "Um Linux"
        case nil: "Outro computador"
        }
    }

    private static func drawn(_ system: HostAccount.System?) -> Machine {
        switch system {
        case .mac, nil: .note
        case .windows: .desk
        case .linux: .server
        }
    }

    public static func name(of computer: HostComputer) -> String { called(computer.name) ?? called(computer.system) }

    public static func spokes(
        home: Home?, computers: [HostComputer], lists: [HostMachine: HostAgentList], problems: Set<HostMachine>,
        account: [HostAccount.Computer] = [], now: Date = .now, calendar: Calendar = .current
    ) -> [Spoke] {
        func joined(_ one: HostComputer) -> Spoke {
            let since = account.first { $0.machine == one.machine }?.since
            let entered = called(one.name) == nil ? since.map { entered($0, now: now, calendar: calendar) } : nil
            let reach: Reach =
                problems.contains(one.machine) ? .silent : lists[one.machine].map { .answers(agents: $0.agents.count) } ?? .looking
            let state = State(reach)
            return Spoke(
                id: one.machine.text, name: name(of: one), line: one.waiting ? "Esperando o primeiro encontro" : state.line,
                under: one.waiting ? "Deixe os dois ligados e com internet" : entered, isWell: !one.waiting && state.isWell,
                isLinked: !one.waiting && state.isLinked, opens: .panel, drawn: drawn(one.system))
        }
        func alone(_ one: HostAccount.Computer) -> Spoke {
            Spoke(
                id: "account:\(one.number)", name: called(one.saysItIs), line: "Sem ponte", under: entered(one.since, now: now, calendar: calendar),
                isWell: true, isLinked: false, opens: .join, drawn: drawn(one.saysItIs))
        }
        let mine = home.map { home in
            let state = State(home.reach)
            return Spoke(
                id: Self.home, name: home.name, line: state.line, under: "Na rede de casa", isWell: state.isWell, isLinked: state.isLinked,
                opens: .home, drawn: home.drawn)
        }
        return (mine.map { [$0] } ?? []) + computers.map(joined)
            + account.filter { one in !one.isYou && !one.isForgotten && !computers.contains { $0.machine == one.machine } }.map(alone)
    }

    public static func isAtHome(_ one: HostComputer, among computers: [HostComputer]) -> Bool {
        one.system == .windows && computers.count { $0.system == .windows } == 1
    }

    public static func forgottenLines(_ forgotten: [HostForgotten], names: [HostMachine: String], just: HostMachine? = nil) -> [String] {
        func quoted(_ machine: HostMachine) -> String { names[machine].map { "“\($0)”" } ?? "Um computador" }
        let waiting = forgotten.filter { !$0.notTold.isEmpty }
        let told = just.flatMap { just in waiting.contains { $0.machine == just } ? nil : "\(quoted(just)) foi esquecido." }
        return [told].compactMap(\.self)
            + waiting.map { one in
                let others = one.notTold.map { names[$0] ?? "outro computador" }
                let all = others.count == 1 ? others[0] : others.dropLast().joined(separator: ", ") + " e " + (others.last ?? "")
                return "\(quoted(one.machine)) foi esquecido. \(others.count == 1 ? "Ainda não soube" : "Ainda não souberam"): \(all)."
            }
    }

    public static let view = CGRect(x: 0, y: 0, width: 1180, height: 340)
    static let places: [(x: Double, y: Double)] = [(-285, -122), (285, -122), (-285, 122), (285, 122)]

    public static func layers(here: Machine, _ around: Around, chosen: String) -> [FirstOpen.Layer] {
        let stage = FirstOpen.Stage(x: 590, y: 178, zoom: 1, calm: true)
        let centre = 78.0, far = 50.0
        var lit = stage.floor(1)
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
    public let choosesAnother: Bool
    public let asksToForget: Bool
    public let forgets: Bool
    public let startsAgain: Bool
    public let wasForgottenByAll: Bool
    public static let laptop = HostMachine(String(repeating: "06", count: 32))

    public init?(word: String, now: Date = .now) {
        guard ["hub", "hubOther", "hubFull", "hubForget", "hubForgot", "startAgain", "startAgainAll"].contains(word) else { return nil }
        func one(_ at: Int, _ name: String?, _ system: HostAccount.System, waiting: Bool = false) -> HostComputer? {
            HostMachine(String(repeating: "0\(at)", count: 32)).map {
                HostComputer(machine: $0, name: name, system: system, controls: false, waiting: waiting)
            }
        }
        choosesAnother = word == "hubOther" || word == "hubForget"
        asksToForget = word == "hubForget"
        forgets = word == "hubForgot"
        startsAgain = word.hasPrefix("startAgain")
        wasForgottenByAll = word == "startAgainAll"
        let server = one(2, "Servidor", .linux)
        guard word == "hubFull" else {
            computers = [server].compactMap(\.self)
            account = []
            return
        }
        let unnamed = one(4, nil, .mac)
        computers = [server, one(3, "Computador da sala de reuniões", .windows, waiting: true), unnamed, one(5, "Loja", .windows)].compactMap(\.self)
        let since = UInt64(now.timeIntervalSince1970) - 600
        func entered(_ number: UInt64, _ since: UInt64, _ machine: HostMachine?) -> HostAccount.Computer {
            HostAccount.Computer(
                number: number, since: since, saysItIs: .mac, machine: machine, isYou: false, isLinkedToYou: machine != nil, isLoose: false,
                isForgotten: false, enteredByCode: false)
        }
        account = [entered(3, since, nil), entered(4, since - 1_500_000, unnamed?.machine)]
    }
}
