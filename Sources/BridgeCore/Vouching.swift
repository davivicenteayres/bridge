import Foundation

public struct Vouching: Equatable, Sendable {
    public struct Asked: Equatable, Sendable {
        public let request: UInt64
        public let on: HostMachine
        public let joins: HostMachine?
        public let answered: Bool
        public let endsAt: Date

        public init(_ asked: HostVouchAsked, before: [Asked], now: Date) {
            request = asked.request
            on = asked.on
            joins = asked.joins
            answered = asked.answered
            endsAt = before.first { $0.request == asked.request }?.endsAt ?? now.addingTimeInterval(Double(asked.secondsLeft))
        }
    }

    public struct Said: Equatable, Sendable {
        public let title: String
        public let lines: [String]
        public let isGood: Bool

        init(_ title: String, _ lines: String..., isGood: Bool = false) {
            self.title = title
            self.lines = lines
            self.isGood = isGood
        }
    }

    public enum Step: Equatable, Sendable {
        case asking
        case confirming(typed: String)
        case over(Said)
    }

    public let asked: Asked
    public let step: Step

    public init(_ asked: Asked, _ step: Step = .asking) {
        self.asked = asked
        self.step = step
    }

    public var isOver: Bool { if case .over = step { true } else { false } }

    private static let elsewhere = Said("Já foi respondido em outro computador.")

    public static func next(after now: Vouching?, among all: [Asked], replied: Set<UInt64>) -> Vouching? {
        let first = all.first { !$0.answered && !replied.contains($0.request) }.map { Vouching($0) }
        guard let now else { return first }
        guard now.step == .asking else { return now }
        guard let same = all.first(where: { $0.request == now.asked.request }) else { return first }
        return same.answered ? Vouching(same, .over(elsewhere)) : now
    }

    public static func said(_ ended: HostEnded, on server: String) -> Said? {
        let there = "Comece de novo no computador novo."
        switch ended {
        case .vouched: return Said("Autorizado", "O computador novo já pode abrir agentes em \(server).", isGood: true)
        case .givenUp, .cancelled: return nil
        case .notDone(let why):
            switch why {
            case .wrongNumber:
                return Said(
                    "Os números não são iguais. Nada foi ligado.", "Se você digitou certo, pare: alguém pode estar no meio da ligação.",
                    "Se foi engano, comece de novo no computador novo. O número muda.")
            case .expired: return Said("O tempo acabou", "Nada foi ligado. \(there)")
            case .tooManyTries, .tooManyToday: return Said("Chega por hoje", "Foram muitas tentativas neste computador. Tente amanhã.")
            case .answeredElsewhere: return elsewhere
            case .notThere: return Said("Este pedido já acabou", "Daqui, nada foi ligado.")
            case .notAccepted: return Said("Você não confirmou", "O Touch ID foi cancelado. Nada foi ligado. \(there)")
            default: return Said("Não deu para autorizar", "Nada foi ligado. \(there)")
            }
        default:
            return Said("Não sei se a autorização chegou", "Veja no computador novo se ele ficou ligado. Se não ficou, comece de novo nele.")
        }
    }

    public static func place(_ by: [HostMachine], names: [HostMachine: String], among machines: [HostAccount.Computer]) -> String {
        var places: [String] = []
        for machine in by {
            let system = machines.first { $0.machine == machine }?.saysItIs
            let place =
                if let name = names[machine], !ComputerHub.isUnnamed(name) {
                    "em “\(name)”"
                } else {
                    switch system {
                    case .mac: "no Mac"
                    case .windows: "no Windows"
                    case .linux: "no Linux"
                    case nil: "em outro computador seu"
                    }
                }
            if !places.contains(place) { places.append(place) }
        }
        let last = places.popLast() ?? "em outro computador seu"
        let place = places.isEmpty ? last : "\(places.joined(separator: ", ")) ou \(last)"
        return "Agora abra a Bridge \(place) e digite lá este número."
    }

    public static func leavesToo(_ vouched: [HostMachine], names: [HostMachine: String], on server: String) -> [String] {
        var lines: [String] = []
        for machine in vouched {
            let line =
                "\(names[machine].map { "“\($0)”" } ?? "Outro computador seu") também perde a ligação com “\(server)”: entrou nele com o sim deste computador."
            if !lines.contains(line) { lines.append(line) }
        }
        return lines
    }
}

public enum DemoVouch: String, Sendable, CaseIterable {
    case vouch, vouchWrong

    public static let server = HostMachine(String(repeating: "02", count: 32))

    public func opening(now: Date = .now) -> Vouching? {
        guard let server = Self.server else { return nil }
        let asked = Vouching.Asked(
            HostVouchAsked(request: 1, on: server, secondsLeft: 240, joins: nil, answered: false), before: [], now: now)
        let said = self == .vouchWrong ? Vouching.said(.notDone(.wrongNumber), on: "“Servidor”") : nil
        return Vouching(asked, said.map(Vouching.Step.over) ?? .asking)
    }
}
