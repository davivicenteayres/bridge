import Foundation

public struct HostLanding: Sendable, Equatable, Codable {
    public let kind: HostAgentKind
    public let name: String
    public let preset: String
    public let project: String?
    public let creates: Bool

    private enum CodingKeys: CodingKey { case kind, name, preset, project, creates }

    public init(kind: HostAgentKind = .claude, name: String, preset: String, project: String? = nil, creates: Bool = false) {
        self.kind = kind
        self.creates = creates
        self.name = name
        self.preset = preset
        self.project = project
    }

    public init(from decoder: any Decoder) throws {
        let read = try decoder.container(keyedBy: CodingKeys.self)
        kind = try read.decode(HostAgentKind.self, forKey: .kind)
        name = try read.decode(String.self, forKey: .name)
        preset = try read.decode(String.self, forKey: .preset)
        project = try read.decodeIfPresent(String.self, forKey: .project)
        creates = try read.decodeIfPresent(Bool.self, forKey: .creates) ?? false
    }

    public func encode(to encoder: any Encoder) throws {
        var written = encoder.container(keyedBy: CodingKeys.self)
        try written.encode(kind, forKey: .kind)
        try written.encode(name, forKey: .name)
        try written.encode(preset, forKey: .preset)
        try written.encodeIfPresent(project, forKey: .project)
        if creates { try written.encode(creates, forKey: .creates) }
    }

    public static func nameProblem(_ name: String) -> String? {
        if name.hasPrefix("-") { return "O nome não pode começar com “-”." }
        if name.unicodeScalars.count > 80 { return "O nome pode ter até 80 caracteres." }
        return name.unicodeScalars.contains { $0.properties.generalCategory == .control } ? "O nome tem um caractere que não dá pra usar." : nil
    }
}

public struct HostOpening: Sendable, Equatable, Encodable {
    public let kind: HostAgentKind
    public let preset: String
    public let project: String?
    public let name: String
    public let message: String

    public init(kind: HostAgentKind = .claude, preset: String, project: String? = nil, name: String = "", message: String = "") {
        self.kind = kind
        self.preset = preset
        self.project = project
        self.name = name
        self.message = message
    }

    public static func nameProblem(_ name: String) -> String? { BackgroundSessions.nameProblem(name) }
}

public enum HostProvider: String, Sendable, Codable {
    case github, google
}

public enum HostStays: String, Sendable, Codable {
    case here, there
}

public enum HostRequest: Sendable, Equatable {
    case agents(on: HostMachine)
    case stop(on: HostMachine, agent: String)
    case open(on: HostMachine, HostOpening)
    case say(on: HostMachine, agent: String, text: String)
    case sendAway(to: HostMachine, agent: String, HostLanding, code: HostTree? = nil)
    case bringHere(from: HostMachine, agent: String, HostLanding, code: HostTree? = nil)
    case code(on: HostMachine?, agent: String)
    case turnOnHere(crossing: String, may: HostStuck.May)
    case stays(HostStays, crossing: String, on: HostMachine, agent: String)
    case cancelComing(crossing: String)
    case crossings
    case sawKeptAside(crossing: String, isTalk: Bool)
    case setUnreadableAside
    case login(with: HostProvider)
    case logout
    case account
    case wasNotMe(number: UInt64)
    case deleteAccount(with: HostProvider)
    case cancelDeletion
    case join
    case forget(HostMachine)
    case startAgain, switchAccount
    case renameMe(String)
    case choosePhoto(HostPhoto)
    case useAccountPhoto, removePhoto
    case nameComputer(HostMachine, name: String)
    case vouch(request: UInt64, typed: String?)

    public enum Opens: Sendable, Equatable { case onlyWithABridge, withAList, always }

    public var opens: Opens {
        switch self {
        case .login, .join: .always
        case .account, .logout, .wasNotMe, .deleteAccount, .cancelDeletion, .startAgain, .switchAccount, .renameMe,
            .choosePhoto, .useAccountPhoto, .removePhoto:
            .withAList
        default: .onlyWithABridge
        }
    }

    public var machine: HostMachine? {
        switch self {
        case .agents(let machine), .stop(let machine, _), .open(let machine, _), .say(let machine, _, _),
            .sendAway(let machine, _, _, _), .bringHere(let machine, _, _, _):
            machine
        case .code(let machine, _): machine
        case .stays, .turnOnHere, .cancelComing, .crossings, .sawKeptAside, .setUnreadableAside, .login, .logout, .account, .wasNotMe, .deleteAccount,
            .cancelDeletion, .join, .forget, .startAgain, .switchAccount, .renameMe, .choosePhoto, .useAccountPhoto, .removePhoto,
            .nameComputer, .vouch:
            nil
        }
    }

    var orderBytes: Int {
        let words =
            switch self {
            case .open(_, let opening): HostWords.opening(opening)
            case .say(_, let agent, let text): HostWords.saying(agent, text)
            case .sendAway(_, let agent, let landing, _):
                HostWords.object([("agent", HostWords.text(agent)), ("landing", HostWords.landing(landing, through: nil))])
            default: ""
            }
        return HostWords.text(words).utf8.count + Self.restOfTheOrder
    }

    static let restOfTheOrder = 2560

    func isAsked(by order: HostOrder) -> Bool {
        guard order.to == ordered, let words = words(for: order) else { return false }
        return words.utf8.elementsEqual(order.data.utf8)
    }

    var ordered: HostMachine? {
        if case .stays(.here, _, let there, _) = self { there } else { machine }
    }

    func looksAtCode(by order: HostOrder) -> Bool {
        guard order.action == .code, order.to == machine,
            let looked = try? JSONDecoder().decode(HostLooked.self, from: Data(order.data.utf8))
        else { return false }
        return switch self {
        case .code(_, let agent): looked.there?.agent == agent && looked.room == nil
        case .bringHere(_, let agent, _, let code):
            looked.room == nil && code != nil && looked.there?.agent == agent
        case .sendAway(_, let agent, _, .some): looked.room?.agent == agent && looked.there == nil
        default: false
        }
    }

    private func words(for order: HostOrder) -> String? {
        switch (self, order.action) {
        case (.agents, .agents): ""
        case (.stop(_, let agent), .stop), (.stays(.here, _, _, let agent), .stop): HostWords.which(agent)
        case (.open(_, let opening), .open): HostWords.opening(opening)
        case (.say(_, let agent, let text), .message): HostWords.saying(agent, text)
        case (.sendAway(_, let agent, let landing, _), .move): invented(order).flatMap { HostWords.taking(agent, landing, $0) }
        case (.bringHere(_, let agent, let landing, let code), .move): invented(order).flatMap { HostWords.giving(agent, landing.kind, code, $0) }
        default: nil
        }
    }

    private func invented(_ order: HostOrder) -> HostInvented? {
        try? JSONDecoder().decode(HostInvented.self, from: Data(order.data.utf8))
    }
}

private struct HostWhich: Encodable {
    let agent: String
}

private struct HostSaying: Encodable {
    let agent: String
    let text: String
}

extension HostRequest: Encodable {
    public func encode(to encoder: any Encoder) throws {
        func inside(_ name: String, _ fill: (inout KeyedEncodingContainer<HostName>) throws -> Void) throws {
            var outer = encoder.container(keyedBy: HostName.self)
            var fields = outer.nestedContainer(keyedBy: HostName.self, forKey: HostName(name))
            try fill(&fields)
        }
        func alone(_ name: String) throws {
            var container = encoder.singleValueContainer()
            try container.encode(name)
        }
        switch self {
        case .agents(let machine):
            try inside("agents") { try $0.encode(machine, forKey: HostName("on")) }
        case .stop(let machine, let agent):
            try inside("stop") {
                try $0.encode(machine, forKey: HostName("on"))
                try $0.encode(HostWhich(agent: agent), forKey: HostName("agent"))
            }
        case .open(let machine, let opening):
            try inside("open") {
                try $0.encode(machine, forKey: HostName("on"))
                try $0.encode(opening, forKey: HostName("opening"))
            }
        case .say(let machine, let agent, let text):
            try inside("say") {
                try $0.encode(machine, forKey: HostName("on"))
                try $0.encode(HostSaying(agent: agent, text: text), forKey: HostName("saying"))
            }
        case .sendAway(let machine, let agent, let landing, let code):
            try inside("sendAway") {
                try $0.encode(machine, forKey: HostName("to"))
                try $0.encode(agent, forKey: HostName("agent"))
                try $0.encode(landing, forKey: HostName("landing"))
                try $0.encodeIfPresent(code, forKey: HostName("code"))
            }
        case .bringHere(let machine, let agent, let landing, let code):
            try inside("bringHere") {
                try $0.encode(machine, forKey: HostName("from"))
                try $0.encode(agent, forKey: HostName("agent"))
                try $0.encode(landing, forKey: HostName("landing"))
                try $0.encodeIfPresent(code, forKey: HostName("code"))
            }
        case .code(let machine, let agent):
            try inside("code") {
                try $0.encode(machine, forKey: HostName("on"))
                try $0.encode(agent, forKey: HostName("agent"))
            }
        case .turnOnHere(let crossing, let may):
            try inside("turnOnHere") {
                try $0.encode(crossing, forKey: HostName("crossing"))
                try $0.encode(may.rawValue, forKey: HostName("may"))
            }
        case .cancelComing(let crossing):
            try inside("cancelComing") { try $0.encode(crossing, forKey: HostName("crossing")) }
        case .crossings: try alone("crossings")
        case .stays(let side, let crossing, _, _):
            try inside("choose") {
                try $0.encode(crossing, forKey: HostName("crossing"))
                try $0.encode(side, forKey: HostName("stays"))
            }
        case .sawKeptAside(let crossing, let isTalk):
            try inside("sawKeptAside") {
                try $0.encode(crossing, forKey: HostName("crossing"))
                if isTalk { try $0.encode(isTalk, forKey: HostName("isTalk")) }
            }
        case .setUnreadableAside: try alone("setUnreadableAside")
        case .login(let provider):
            try inside("login") { try $0.encode(provider, forKey: HostName("with")) }
        case .logout: try alone("logout")
        case .account: try alone("account")
        case .wasNotMe(let number):
            try inside("wasNotMe") { try $0.encode(number, forKey: HostName("number")) }
        case .deleteAccount(let provider):
            try inside("deleteAccount") { try $0.encode(provider, forKey: HostName("with")) }
        case .cancelDeletion: try alone("cancelDeletion")
        case .join: try alone("join")
        case .startAgain: try alone("startAgain")
        case .switchAccount: try alone("switchAccount")
        case .renameMe(let name):
            try inside("renameMe") { try $0.encode(name, forKey: HostName("name")) }
        case .choosePhoto(let photo):
            try inside("choosePhoto") { try $0.encode(photo, forKey: HostName("pixels")) }
        case .useAccountPhoto: try alone("useAccountPhoto")
        case .removePhoto: try alone("removePhoto")
        case .nameComputer(let machine, let name):
            try inside("nameComputer") {
                try $0.encode(machine, forKey: HostName("machine"))
                try $0.encode(name, forKey: HostName("name"))
            }
        case .vouch(let request, let typed):
            try inside("vouch") {
                try $0.encode(request, forKey: HostName("request"))
                try $0.encode(typed, forKey: HostName("typed"))
            }
        case .forget(let machine):
            try inside("forget") { try $0.encode(machine, forKey: HostName("machine")) }
        }
    }
}
