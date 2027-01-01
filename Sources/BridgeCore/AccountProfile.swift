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
        return "Da última vez você entrou com \(provider.site), e o servidor já não o aceita. Entrar de outra forma abre outra conta."
    }

    public var providers: [HostProvider] { provider.map { [$0] } ?? [.github, .google] }

    public func sites(_ link: String) -> String { providers.map { "\(link) \($0.site)" }.joined(separator: " ou ") }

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

    private func name(_ one: HostAccount.Computer) -> String? { one.isYou ? "Este Mac" : known(one).map(ComputerHub.name) }

    private func entered(_ one: HostAccount.Computer) -> String { ComputerHub.entered(one.since, now: now, calendar: calendar) }

    private static func capital(_ words: String) -> String { words.prefix(1).uppercased() + words.dropFirst() }

    private static func says(_ system: HostAccount.System) -> String {
        switch system {
        case .mac: "Diz ser um Mac. "
        case .windows: "Diz ser um Windows. "
        case .linux: "Diz ser um Linux. "
        case .unknown: ""
        }
    }

    public var rows: [Row] {
        let me = account.machines.first(where: \.isYou)
        let hasASay = !account.hasNoOwner && me.map { !$0.isLoose && !$0.isForgotten } == true
        return account.machines.map { one in
            let name = name(one)
            let how = one.enteredByCode ? entered(one).replacing("entrou", with: "entrou por código, no terminal,", maxReplacements: 1) : entered(one)
            let hasBridge = known(one) != nil
            let tag =
                one.isYou
                ? "você está aqui"
                : one.isForgotten ? "esquecido" : hasBridge ? "com ponte" : one.isLinkedToYou ? "ligado a outro seu" : "sem ponte"
            return Row(
                id: one.number, name: name ?? "Outro computador",
                line: one.isForgotten && !one.isYou ? "Esquecido por outro computador" : (name == nil ? Self.says(one.saysItIs) : "") + Self.capital(how),
                tag: tag, isGood: one.isYou || !one.isForgotten && hasBridge, system: one.saysItIs,
                mayRemove: hasASay && !one.isYou && !one.isLinkedToYou && !one.isForgotten)
        }
    }

    public var marked: Marked? {
        guard let deletion = account.deletion else { return nil }
        let at = Date(timeIntervalSince1970: Double(deletion.at))
        let style = Date.FormatStyle(locale: Locale(identifier: "pt_BR"), calendar: calendar, timeZone: calendar.timeZone)
        let day = at.formatted(style.day().month(.wide))
        let hour = at.formatted(style.hour(.twoDigits(amPM: .omitted)).minute(.twoDigits))
        let asker = account.machines.first { $0.number == deletion.askedBy }
        let notYou = account.hasNoOwner ? "" : " Se não foi você, cancele e troque a senha \(owner.sites("do"))."
        let who =
            if asker?.isYou == true {
                "Você pediu neste computador."
            } else if let asker, let name = name(asker) {
                "Quem pediu foi “\(name)”.\(notYou)"
            } else if let asker {
                "Quem pediu foi o computador que \(entered(asker)).\(notYou)"
            } else {
                "Quem pediu foi outro computador.\(notYou)"
            }
        let oldest = account.machines.filter { !$0.isYou && !$0.isForgotten && !$0.isLoose && mayControl($0) }.min { $0.since < $1.since }
        let isSilent = account.mayCancel || account.hasNoOwner
        return Marked(
            title: "A conta será apagada em \(day), \(hour)", who: who,
            cancel: isSilent
                ? nil
                : oldest.map { one in
                    "Para cancelar, abra a Bridge \(name(one).map { "em “\($0)”" } ?? "no computador que \(entered(one))")."
                } ?? "Daqui não dá para cancelar.")
    }

    public var notTold: String? {
        let names = account.machines.filter { !$0.isYou && account.notDelivered.contains($0.number) }
            .map { one in name(one).map { "“\($0)”" } ?? Words.People.another }
        guard let last = names.last else { return nil }
        let isOne = names.count == 1
        let all = isOne ? last : names.dropLast().joined(separator: ", ") + " e " + last
        return Self.capital(all) + (isOne ? " ainda não soube que foi esquecido." : " ainda não souberam que foram esquecidos.")
            + " Se apagar agora, só \(isOne ? "vai" : "vão") saber ao entrar de novo na mesma conta."
    }

    public var isAlone: Bool { account.machines.allSatisfy(\.isYou) }

    public var deleting: Deleting {
        if account.deletesNow { return Deleting(first: "Daqui, apaga na hora.", rest: "Não dá para desfazer.", yes: "Entrar de novo e apagar") }
        return Deleting(
            first: "Daqui, leva 7 dias.",
            rest: account.hasNoOwner
                ? "Depois disso, ela recomeça limpa."
                : "Todos os seus computadores são avisados, e os mais antigos da conta podem cancelar.",
            yes: "Entrar de novo e marcar")
    }

    public static let noAccountPhoto = "A foto da sua conta não está mais guardada aqui. Escolha outra."
    public static let notConfirmed = "Não foi confirmado. Ninguém foi esquecido."
    public static let boxFailed = "Não deu para abrir a confirmação, e ninguém foi esquecido. Tente de novo."
    public static let unsure = "Não sei se deu certo. Confira aqui como ficou."

    public static func refusal(_ why: HostAccountWhy) -> String {
        switch why {
        case .sameGroup: "Ele tem ponte com um computador ligado a este. Para o tirar, esqueça-o na Ponte."
        case .notNewer: "Ele está na conta há mais tempo do que este. Tire-o a partir de um computador mais antigo."
        case .noPower: "Este computador não pode tirar outros: entrou por código, ou ainda não está ligado a um dos seus. Tire-o a partir de outro."
        case .notThere: "Ele não está mais na conta."
        case .forgotten: "Ele já foi esquecido."
        case .needsUpdate: "Atualize a Bridge e tente de novo."
        case .mayNotCancel: "Só um dos computadores mais antigos da conta pode cancelar."
        case .noServer: "Sem ligação com o servidor. Confira a internet e tente de novo."
        case .noAnswer: "O servidor não respondeu. Tente de novo."
        case .moving:
            "Há um agente mudando de computador. Espere ele chegar. Se ele parou, resolva no cartão dele. "
                + "Se não há cartão, ligue o outro computador, ou esqueça-o aqui se já não o tem, e tente de novo."
        case .busy: "Outro pedido está em andamento. Espere ele acabar."
        default: "Não deu certo, e nada mudou. Tente de novo."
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
        case .said(.saidNo), .said(.notAllowed): return ["O \(site) não autorizou a entrada."]
        case .said(.providerBusy), .said(.providerNoAnswer): return ["O \(site) não respondeu. Tente de novo daqui a pouco."]
        case .said(.providerClosed): return ["A entrada com o \(site) ainda não está disponível. Use a outra opção."]
        case .said(.notOpenYet): return ["A Bridge ainda não está aberta a novas contas."]
        case .said(.needsUpdate): return ["Atualize a Bridge e tente de novo."]
        case .said(.expired): return ["O login passou do tempo. Tente de novo."]
        case .said(.inAnotherAccount): return ["Este computador ainda está ligado a outra conta. Entre com ela, ou troque de conta."]
        case .said(.noServer): return ["Sem ligação com o servidor. Confira a internet e tente de novo."]
        case .said(.noAnswer): return ["O servidor não respondeu. Tente de novo."]
        case .said(.tooManyMachines): return ["Esta conta já tem computadores demais."]
        case .said(.tooManyToday): return ["Foram muitas tentativas. Tente amanhã."]
        case .said(.busy): return ["Outro pedido está em andamento. Espere ele acabar."]
        case .noPage, .lost, .said:
            let again = ["A Bridge não conseguiu abrir o login. Tente de novo."]
            return times > 1 ? again + ["Se continuar, feche a Bridge e abra de novo."] : again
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
            computers: [(2, "Torre", HostAccount.System.windows), (3, "Servidor", .linux)].compactMap { at, name, system in
                id(at).map { HostComputer(machine: $0, name: name, system: system, controls: system != .linux, waiting: false) }
            }, owner: owner ?? self.owner, now: now)
    }
}
