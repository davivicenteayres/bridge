import Foundation

public enum Joining: Equatable, Sendable {
    public struct Meeting: Equatable, Sendable {
        public let met: HostMet
        public let endsAt: Date
    }

    public enum After: String, Equatable, Sendable, Decodable { case again, account, close }

    public struct Failure: Equatable, Sendable, Decodable {
        public let title: String
        public let lines: [String]
        public let first: After
        public let second: After?

        init(_ title: String, _ lines: [String], first: After = .again, second: After? = nil) {
            self.title = title
            self.lines = lines
            self.first = first
            self.second = second
        }
    }

    case calling
    case waiting
    case numbers(Meeting)
    case confirming(Meeting, typed: String)
    case theirs(Meeting)
    case vouch(Meeting, by: [HostMachine])
    case joined(HostMachine)
    case unsure
    case failed(Failure, step: Int)

    public static let steps = ["Achou o computador", "Trocou as chaves", "Conferiu os números", "Abriu a ponte"]

    private static let numbersStep = 2

    public var step: Int {
        switch self {
        case .calling, .waiting: 0
        case .numbers: Self.numbersStep
        case .confirming, .theirs, .vouch, .unsure: 3
        case .joined: Self.steps.count
        case .failed(_, let step): step
        }
    }

    public var wasForgotten: Bool {
        if case .failed(let why, _) = self { why == Self.failure(.forgottenHere) } else { false }
    }

    public var isBad: Bool {
        switch self {
        case .unsure, .failed: true
        default: false
        }
    }

    var meeting: Meeting? {
        switch self {
        case .numbers(let meeting), .confirming(let meeting, _), .theirs(let meeting), .vouch(let meeting, _): meeting
        case .calling, .waiting, .joined, .unsure, .failed: nil
        }
    }

    private var isOver: Bool { step == Self.steps.count || isBad }

    public func hearing(_ news: HostNews, now: Date = .now) -> Joining {
        guard !isOver else { return self }
        switch news {
        case .waitsForOther: return .waiting
        case .waitsForTheirYes: return meeting.map { .theirs($0) } ?? self
        case .waitsForAVouch(let wait):
            guard let meeting else { return self }
            return .vouch(Meeting(met: meeting.met, endsAt: now.addingTimeInterval(Double(wait.secondsLeft))), by: wait.by)
        case .met(let met):
            guard self == .calling || self == .waiting else { return self }
            return .numbers(Meeting(met: met, endsAt: now.addingTimeInterval(Double(met.secondsLeft))))
        case .ended(.joined(let machine)): return .joined(machine)
        case .ended(.unknown), .ended(.unsure), .ended(.notDone(.incomplete)): return .unsure
        case .ended(.notDone(let why)) where why == .wrongNumber || why == .wrongNumberThere:
            return .failed(Self.failure(why), step: min(Self.numbersStep, step))
        case .ended(.notDone(let why)): return .failed(Self.failure(why), step: step)
        case .ended: return .failed(Self.failure(.failed), step: step)
        case .goes, .opensWithout, .isBig, .ordersClaude, .openPage: return self
        }
    }

    public func sending(_ typed: String) -> Joining {
        guard case .numbers(let meeting) = self, Self.isWhole(typed), !Self.isOwn(typed, meeting.met) else { return self }
        return .confirming(meeting, typed: typed)
    }

    public static func digits(_ typed: String) -> String { String(typed.filter { $0.isASCII && $0.isNumber }.prefix(6)) }

    public static func isWhole(_ typed: String) -> Bool { typed.count == 6 && digits(typed) == typed }

    public static func isOwn(_ typed: String, _ met: HostMet) -> Bool { typed == met.number }

    public static func spaced(_ number: String) -> String { "\(number.prefix(3)) \(number.dropFirst(3))" }

    public static func left(until end: Date, now: Date) -> String {
        let seconds = max(0, Int(end.timeIntervalSince(now).rounded(.up)))
        return "Acaba em \(seconds / 60):\(seconds % 60 < 10 ? "0" : "")\(seconds % 60)"
    }

    public static func system(of met: HostMet) -> String {
        switch met.with.saysItIs {
        case .mac: "Mac"
        case .windows: "Windows"
        case .linux: "Linux"
        case .unknown: "computador de outro tipo"
        }
    }

    public static func entered(_ met: HostMet, now: Date, calendar: Calendar = .current) -> String {
        ComputerHub.entered(met.with.since, now: now, calendar: calendar).replacing("entrou", with: "entrou na sua conta")
    }

    static func failure(_ why: HostAccountWhy) -> Failure {
        let inBoth = "Comece de novo nos dois."
        return switch why {
        case .wrongNumber:
            Failure(
                "Os números não são iguais. Nada foi ligado.",
                [
                    "Se você digitou certo, pare: alguém pode estar no meio da ligação.", "Se foi engano, comece de novo nos dois. Os números mudam.",
                ], first: .close, second: .again)
        case .otherStopped: Failure("O outro computador parou", [inBoth])
        case .expired: Failure("Passaram os 5 minutos", ["Os números venceram. \(inBoth)"])
        case .notAccepted: Failure("Você não confirmou", ["O Touch ID foi cancelado. \(inBoth)"])
        case .twoOthers:
            Failure(
                "Há outros dois se juntando agora", ["Só dá um par de cada vez nesta conta. Se não é você, veja os computadores da conta."],
                first: .account)
        case .tooManyTries, .tooManyToday: Failure("Chega por hoje", ["Foram muitas tentativas neste computador. Tente amanhã."], first: .close)
        case .noServer, .noAnswer: Failure("Sem ligação com o servidor", ["Quem já está ligado continua ligado. Confira a internet."])
        case .moving: Failure("Há um agente mudando de computador", ["Nada foi ligado. Espere ele chegar e junte de novo."])
        case .noKey:
            Failure("O Touch ID não respondeu", ["Nada foi ligado. Confira se ele está ativo neste computador e comece de novo nos dois."])
        case .forgottenHere: Failure("Este computador foi esquecido", ["Outro computador seu esqueceu este. Nada foi ligado."], first: .close)
        case .wrongNumberThere:
            Failure(
                "O número digitado no outro não é este. Nada foi ligado.",
                [
                    "Se foi digitado certo, pare: alguém pode estar no meio da ligação.",
                    "Se foi engano, comece de novo nos dois. Os números mudam.",
                ], first: .close, second: .again)
        case .notVouched: Failure("Você disse que não no outro computador", ["Nada foi ligado."], first: .close, second: .again)
        case .needsAVouch: Failure("Falta o sim de um computador seu", ["Os dois já têm pontes diferentes. Nada foi ligado."], first: .close)
        case .anotherAccount:
            Failure(
                "As pontes daqui são de outra conta",
                ["Entre nela de novo, ou use “Trocar de conta…” para começar com esta. Nada foi ligado."], first: .account)
        case .needsUpdate: Failure("A Bridge daqui é antiga", ["Nada foi ligado. Atualize a Bridge e tente de novo."], first: .close)
        case .notInAnAccount: Failure("Entre na conta primeiro", ["Os dois computadores precisam da mesma conta."], first: .account)
        default: Failure("Não deu para juntar", ["Nada foi ligado. \(inBoth)"])
        }
    }
}

public enum DemoJoin: String, Sendable, CaseIterable {
    case join, joinNumbers, joinConfirm, joinTheirs, joinDone, joinWrong, joinUnsure, joinVouch

    private static func met(_ now: Date) -> HostNews {
        .met(
            HostMet(
                number: "482915", secondsLeft: 300,
                with: .init(number: 3, since: UInt64(now.timeIntervalSince1970) - 600, saysItIs: .windows, enteredByCode: false)))
    }

    private static let done: HostNews? = HostMachine(String(repeating: "03", count: 32)).map { .ended(.joined($0)) }

    public func opening(now: Date = .now) -> Joining {
        let numbers = Joining.waiting.hearing(Self.met(now), now: now)
        let confirming = numbers.sending("730264")
        return switch self {
        case .join: .waiting
        case .joinNumbers: numbers
        case .joinConfirm: confirming
        case .joinTheirs: confirming.hearing(.waitsForTheirYes)
        case .joinDone: Self.done.map { confirming.hearing($0) } ?? confirming
        case .joinWrong: confirming.hearing(.ended(.notDone(.wrongNumber)))
        case .joinVouch: confirming.hearing(.waitsForAVouch(HostVouchWait(secondsLeft: 240, by: DemoVouch.server.map { [$0] } ?? [])), now: now)
        case .joinUnsure: confirming.hearing(.ended(.notDone(.incomplete)))
        }
    }

    public static func next(after joining: Joining, now: Date = .now) -> HostNews? {
        switch joining {
        case .calling: .waitsForOther
        case .waiting: met(now)
        case .confirming: .waitsForTheirYes
        case .theirs: done
        case .numbers, .vouch, .joined, .unsure, .failed: nil
        }
    }
}
