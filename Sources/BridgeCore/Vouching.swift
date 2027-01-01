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
        case failed(Said)
    }

    public let asked: Asked
    public let step: Step

    public init(_ asked: Asked, _ step: Step = .asking) {
        self.asked = asked
        self.step = step
    }

    public var hasFailed: Bool { if case .failed = step { true } else { false } }

    public var isOver: Bool { if case .over = step { true } else { false } }

    private static let elsewhere = Said("Já foi respondido em outro computador.")
    private static let there = "Comece de novo no computador novo."
    private static let tooLate = Said("O tempo acabou", "Nada foi ligado. \(there)")
    private static let gone = Said("Este pedido já acabou", "Daqui, nada foi ligado.")
    private static let notOpened = Said("Não deu para abrir a confirmação", "Nada foi ligado.")
    private static let lookThere = "Veja no computador novo se ele ficou ligado. Se não ficou, comece de novo nele."
    private static let unsure = Said("Não sei se a autorização chegou", lookThere)
    private static let soon = 3.0

    public static func next(after now: Vouching?, among all: [Asked], replied: Set<UInt64>, isTyping: Bool = false, at: Date = .now) -> Vouching? {
        let first = all.first { !$0.answered && !replied.contains($0.request) }.map { Vouching($0) }
        guard let now else { return first }
        if case .failed(let said) = now.step, !isOpen(now.asked, in: all) { return Vouching(now.asked, .over(said)) }
        guard now.step == .asking else { return now }
        guard let same = all.first(where: { $0.request == now.asked.request }) else {
            guard isTyping else { return first }
            return Vouching(now.asked, .over(at >= now.asked.endsAt.addingTimeInterval(-soon) ? tooLate : gone))
        }
        return same.answered ? Vouching(same, .over(elsewhere)) : now
    }

    private static func isOpen(_ asked: Asked, in all: [Asked]) -> Bool { all.contains { $0.request == asked.request && !$0.answered } }

    public func answered(_ ended: HostEnded, among all: [Asked], on server: String) -> Vouching? {
        if ended == .notDone(.failed), Self.isOpen(asked, in: all) { return Vouching(asked, .failed(Self.notOpened)) }
        return Self.said(ended, on: server).map { Vouching(asked, .over($0)) }
    }

    public static func said(_ ended: HostEnded, on server: String) -> Said? {
        switch ended {
        case .vouched: return Said("Autorizado", "O computador novo já pode abrir agentes em \(server).", isGood: true)
        case .givenUp, .cancelled: return nil
        case .notDone(let why):
            switch why {
            case .wrongNumber:
                return Said(
                    "Os números não são iguais. Nada foi ligado.", "Se você digitou certo, pare: alguém pode estar no meio da ligação.",
                    "Se foi engano, comece de novo no computador novo. O número muda.")
            case .expired: return tooLate
            case .tooManyTries, .tooManyToday: return Said("Chega por hoje", "Foram muitas tentativas neste computador. Tente amanhã.")
            case .answeredElsewhere: return elsewhere
            case .notThere: return gone
            case .noAnswer: return unsure
            case .notAccepted: return Said("Você não confirmou", "O Touch ID foi cancelado. Nada foi ligado. \(there)")
            case .failed: return Said("Não deu para autorizar", "Nada foi ligado. \(there)")
            default: return Said("Não deu para autorizar", lookThere)
            }
        default: return unsure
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
                    case .unknown, nil: "em outro computador seu"
                    }
                }
            if !places.contains(place) { places.append(place) }
        }
        let last = places.popLast() ?? "em outro computador seu"
        let place = places.isEmpty ? last : "\(places.joined(separator: ", ")) ou \(last)"
        return "Agora abra a Bridge \(place) e digite lá este número."
    }

    public static func confirms(_ machine: HostMachine, controls: Bool, among all: [HostComputer]) -> [String] {
        guard controls else { return [] }
        return all.filter { !$0.controls && !$0.waiting && $0.machine != machine }.map {
            "Para o tirar de “\(ComputerHub.name(of: $0))”, você confirma a seguir. Saem também os que ele deixou entrar lá."
        }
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
