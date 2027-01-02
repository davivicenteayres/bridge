import Foundation

struct HostName: CodingKey {
    let stringValue: String
    var intValue: Int? { nil }

    init(_ name: String) { stringValue = name }
    init?(stringValue: String) { self.init(stringValue) }
    init?(intValue: Int) { nil }
}

struct HostCase {
    let name: String
    private let inside: KeyedDecodingContainer<HostName>?
    private let path: [any CodingKey]

    init(_ decoder: any Decoder) throws {
        path = decoder.codingPath
        if let name = try? decoder.singleValueContainer().decode(String.self) {
            (self.name, inside) = (name, nil)
            return
        }
        let container = try decoder.container(keyedBy: HostName.self)
        guard container.allKeys.count == 1, let key = container.allKeys.first else {
            throw DecodingError.dataCorrupted(.init(codingPath: path, debugDescription: "not one case"))
        }
        (name, inside) = (key.stringValue, container)
    }

    func read<T: Decodable>(_ type: T.Type = T.self) throws -> T {
        guard let inside else { throw unknown }
        return try inside.decode(type, forKey: HostName(name))
    }

    func alone<T>(_ value: T) throws -> T {
        guard inside == nil else { throw unknown }
        return value
    }

    var unknown: DecodingError {
        .dataCorrupted(.init(codingPath: path, debugDescription: "an unknown case"))
    }
}

public enum HostWhy: String, Sendable, Decodable, CaseIterable {
    case notUnderstood, kindUnknown, listUnread, notFound, inTerminal, notRunning, parked, presetsUnread, presetClosed
    case projectOutside, noStandardFolder, badMessage, nameTaken, needsPerson, needsAnswer, tooManyWaiting
    case tooManyOrders, orderRefused, notDelivered, unsure, stoppedNotBack, stopped, forgotten, waitedTooLong
    case busy, messagesWaiting, codeToSend, talkUnread, talkUnpackable, talkTooBig
    case codeNotThere, codeFolderTaken, codeFolderGone, olderThere, worktreeThere, codeBelow, codeNoBranch, codeShallow, codeMidway
    case codeFilters, codeHidden, codeInnerRepo, codeOtherRepo, codeFolderChanged, codeSomeoneThere
    case codeLosesCommits, codeBranchElsewhere, codeNames, codeTooBig, codeLink, codeNewFiles
    case codeNotAccepted, codeNotUndone, codeUnread
    case talkChanged, didNotLeave, noRoom, talkTwice, talkNotTheSame, folderName, copyAwake, stillRunning
    case moving, oneAtATime, crossingClosed, wentElsewhere, crossingsUnread, failed, notYet
    case noClaude, noClaudeOnServer, noClaudeHere

    public var isNoClaude: Bool { self == .noClaude || self == .noClaudeOnServer || self == .noClaudeHere }
}

public enum HostArrival: String, Sendable, Decodable {
    case awake, asleep, copyAwake
}

public enum HostBecause: Sendable, Equatable, Decodable {
    case refused(HostWhy)
    case notConfirmed, boxFailed, lineLost, cancelled, twoAwake, forgotten, joinAgain, noAnswer

    public init(from decoder: any Decoder) throws {
        let one = try HostCase(decoder)
        self =
            switch one.name {
            case "refused": .refused(try one.read())
            case "notConfirmed": try one.alone(.notConfirmed)
            case "boxFailed": try one.alone(.boxFailed)
            case "lineLost": try one.alone(.lineLost)
            case "cancelled": try one.alone(.cancelled)
            case "twoAwake": try one.alone(.twoAwake)
            case "noAnswer": try one.alone(.noAnswer)
            case "forgotten": try one.alone(.forgotten)
            case "joinAgain": try one.alone(.joinAgain)
            default: throw one.unknown
            }
    }
}

public enum HostMoved: Sendable, Equatable, Decodable {
    case arrived(HostArrival)
    case arrivedStillListed(HostArrival)
    case stayed(HostBecause)
    case unsettled(HostBecause)

    public init(from decoder: any Decoder) throws {
        let one = try HostCase(decoder)
        self =
            switch one.name {
            case "arrived": .arrived(try one.read())
            case "arrivedStillListed": .arrivedStillListed(try one.read())
            case "stayed": .stayed(try one.read())
            case "unsettled": .unsettled(try one.read())
            default: throw one.unknown
            }
    }
}

public struct HostLeftOut: Sendable, Equatable, Decodable {
    public enum Why: Sendable, Equatable, Decodable {
        case notOpenFromOutside, claudeCodeWontRead
        case through(HostMachine)

        public init(from decoder: any Decoder) throws {
            let one = try HostCase(decoder)
            self =
                switch one.name {
                case "notOpenFromOutside": try one.alone(.notOpenFromOutside)
                case "claudeCodeWontRead": try one.alone(.claudeCodeWontRead)
                case "through": .through(try one.read())
                default: throw one.unknown
                }
        }
    }

    public let why: Why?
    public let skipsPermissions: Bool
    public let readsOutside: Bool
}

public enum HostHere: Sendable, Equatable, Decodable {
    case arrived(HostArrival)
    case back, backAsleep, copyAwake, neverArrives, thePersonTurnedItOn, gaveWay

    public init(from decoder: any Decoder) throws {
        let one = try HostCase(decoder)
        self =
            switch one.name {
            case "arrived": .arrived(try one.read())
            case "back": try one.alone(.back)
            case "backAsleep": try one.alone(.backAsleep)
            case "copyAwake": try one.alone(.copyAwake)
            case "neverArrives": try one.alone(.neverArrives)
            case "thePersonTurnedItOn": try one.alone(.thePersonTurnedItOn)
            case "gaveWay": try one.alone(.gaveWay)
            default: throw one.unknown
            }
    }
}

public enum HostAgentKind: String, Sendable, Codable {
    case claude, unknown
}

public struct HostAgentList: Sendable, Equatable, Decodable {
    public enum Shown: String, Sendable, Decodable {
        case ready, working, waiting, needsYou, leftWaiting, asleep, stopped, failed, unknown
    }

    public struct Agent: Sendable, Equatable, Decodable {
        public let kind: HostAgentKind
        public let id: String
        public let name: String
        public let project: String
        public let shown: Shown
        public let inTerminal: Bool
        public let canStop: Bool
        public let runningSinceMs: Double?
        public let messagesWaiting: Int
        public let isMoving: Bool
    }

    public struct Preset: Sendable, Equatable, Decodable {
        public let kind: HostAgentKind
        public let id: String
        public let name: String
        public let skipsPermissions: Bool

        public init(kind: HostAgentKind = .claude, id: String, name: String, skipsPermissions: Bool) {
            self.kind = kind
            self.id = id
            self.name = name
            self.skipsPermissions = skipsPermissions
        }
    }

    public enum Ending: Sendable, Equatable, Decodable {
        case delivered
        case lost(HostWhy)
        case unknown

        public init(from decoder: any Decoder) throws {
            let one = try HostCase(decoder)
            self =
                switch one.name {
                case "delivered": try one.alone(.delivered)
                case "lost": .lost(try one.read())
                case "unknown": try one.alone(.unknown)
                default: throw one.unknown
                }
        }
    }

    public struct LastMessage: Sendable, Equatable, Decodable {
        public let agent: String
        public let ending: Ending
        public let howMany: Int
    }

    public let agents: [Agent]
    public let leftOut: Int
    public let presets: [Preset]
    public let projects: [String]
    public let lastMessages: [LastMessage]

    public var openPresets: [Preset] { presets.filter { $0.kind != .unknown } }
}

public enum HostOutcome: Sendable, Equatable, Decodable {
    public struct Stopped: Sendable, Equatable, Decodable {
        public let stillListed: Bool
    }

    public struct Opened: Sendable, Equatable, Decodable {
        public let name: String
        public let withoutReading: Bool
        public let seen: StartedSession.Seen

        init(name: String, withoutReading: Bool, seen: StartedSession.Seen = .running) {
            self.name = name
            self.withoutReading = withoutReading
            self.seen = seen
        }

        enum CodingKeys: String, CodingKey {
            case name, withoutReading, seen
        }

        public init(from decoder: any Decoder) throws {
            let keys = try decoder.container(keyedBy: CodingKeys.self)
            name = try keys.decode(String.self, forKey: .name)
            withoutReading = try keys.decode(Bool.self, forKey: .withoutReading)
            seen = try keys.decodeIfPresent(StartedSession.Seen.self, forKey: .seen) ?? .running
        }
    }

    public enum Said: String, Sendable, Decodable {
        case delivered, queued, queuedBehindPermission
    }

    case agents(HostAgentList)
    case stopped(Stopped)
    case opened(Opened)
    case said(Said)
    case notDone(HostWhy)

    public init(from decoder: any Decoder) throws {
        let one = try HostCase(decoder)
        self =
            switch one.name {
            case "agents": .agents(try one.read())
            case "stopped": .stopped(try one.read())
            case "opened": .opened(try one.read())
            case "said": .said(try one.read())
            case "notDone": .notDone(try one.read())
            default: throw one.unknown
            }
    }
}

public struct HostStuck: Sendable, Equatable, Decodable {
    public enum May: String, Sendable, Decodable, CaseIterable { case turnOn, turnOnAnyway, cancel, takeBack, choose }

    public let crossing: String
    public let with: HostMachine
    public let agent: String
    public let name: String?
    public let may: May
    public let two: BothStand?

    public struct Stands: Sendable, Equatable, Decodable {
        public let changed: UInt64?
        public let messages: UInt64?
    }

    public struct BothStand: Sendable, Equatable, Decodable {
        public let here: Stands
        public let there: Stands
    }

    public init(crossing: String, with: HostMachine, agent: String, name: String?, may: May, two: BothStand? = nil) {
        self.crossing = crossing
        self.with = with
        self.agent = agent
        self.name = name
        self.may = may
        self.two = two
    }

    public var request: HostRequest {
        switch may {
        case .cancel: .cancelComing(crossing: crossing)
        case .choose: .stays(.here, crossing: crossing, on: with, agent: agent)
        case .turnOn, .turnOnAnyway, .takeBack: .turnOnHere(crossing: crossing, may: may)
        }
    }

    public var staysThere: HostRequest? { may == .choose ? .stays(.there, crossing: crossing, on: with, agent: agent) : nil }
}

public struct HostCrossing: Sendable, Equatable, Decodable {
    public enum Phase: String, Sendable, Decodable {
        case asked, receiving, waking, arrived, dead, paused, sent, released, back, gaveWay
    }

    public let id: String
    public let with: HostMachine
    public let agent: String
    public let phase: Phase
    public let since: UInt64
    public let isAsleep: Bool
    public let isBrought: Bool
    public let landing: HostLanding?
    public let leftOut: HostLeftOut

    private enum CodingKeys: CodingKey {
        case id, with, agent, phase, since, isAsleep, isBrought, landing, leftOut
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        id = try container.decode(String.self, forKey: .id)
        with = try container.decode(HostMachine.self, forKey: .with)
        agent = try container.decode(String.self, forKey: .agent)
        phase = try container.decode(Phase.self, forKey: .phase)
        since = try container.decode(UInt64.self, forKey: .since)
        isAsleep = try container.decodeIfPresent(Bool.self, forKey: .isAsleep) ?? false
        isBrought = try container.decodeIfPresent(Bool.self, forKey: .isBrought) ?? false
        landing = try container.decodeIfPresent(HostLanding.self, forKey: .landing)
        leftOut = try container.decode(HostLeftOut.self, forKey: .leftOut)
    }
}

public enum HostAccountWhy: String, Sendable, Decodable {
    case noServer, noAnswer, noPort, expired, saidNo, notAllowed, busy, providerBusy, providerNoAnswer, providerClosed
    case notInAnAccount, inAnotherAccount, anotherAccount, tooManyMachines, tooManyToday, mayNotCancel
    case notThere, forgotten, noPower, sameGroup, notNewer
    case twoOthers, onlyReceives, wrongNumber, wrongNumberThere, otherStopped, incomplete, notAccepted
    case moving, forgottenHere, needsAVouch, notVouched, answeredElsewhere, tooManyTries, noKey, notOpenYet, needsUpdate, failed
}

public struct HostAccount: Sendable, Equatable, Decodable {
    public enum System: String, Sendable, Decodable {
        case mac, windows, linux, unknown
    }

    public struct Deletion: Sendable, Equatable, Decodable {
        public let at: UInt64
        public let askedBy: UInt64
    }

    public struct Computer: Sendable, Equatable, Decodable {
        public let number: UInt64
        public let since: UInt64
        public let saysItIs: System
        public let machine: HostMachine?
        public let isYou: Bool
        public let isLinkedToYou: Bool
        public let isLoose: Bool
        public let isForgotten: Bool
        public let enteredByCode: Bool
    }

    public struct Link: Sendable, Equatable, Decodable {
        public let one: UInt64
        public let other: UInt64

        public init(_ one: UInt64, _ other: UInt64) { (self.one, self.other) = (one, other) }

        public init(from decoder: any Decoder) throws {
            var ends = try decoder.unkeyedContainer()
            self.init(try ends.decode(UInt64.self), try ends.decode(UInt64.self))
            guard ends.isAtEnd else {
                throw DecodingError.dataCorruptedError(in: ends, debugDescription: "a link is between two")
            }
        }
    }

    public let hasNoOwner: Bool
    public let deletesNow: Bool
    public let mayCancel: Bool
    public let deletion: Deletion?
    public let notDelivered: [UInt64]
    public var links: [Link]?
    public let machines: [Computer]
}

public struct HostBig: Sendable, Equatable, Decodable {
    public let bytes: UInt64
    public let slowUntil: UInt64?

    public init(bytes: UInt64, slowUntil: UInt64? = nil) {
        self.bytes = bytes
        self.slowUntil = slowUntil
    }
}

public struct HostComputer: Sendable, Equatable, Decodable {
    public let machine: HostMachine
    public let name: String?
    public let system: HostAccount.System?
    public let controls: Bool
    public let waiting: Bool
    public let vouched: [HostMachine]
    public let stopped: HostStopped?

    public init(
        machine: HostMachine, name: String?, system: HostAccount.System?, controls: Bool, waiting: Bool, vouched: [HostMachine] = [],
        stopped: HostStopped? = nil
    ) {
        self.machine = machine
        self.name = name
        self.system = system
        self.controls = controls
        self.waiting = waiting
        self.vouched = vouched
        self.stopped = stopped
    }
}

public struct HostVouchAsked: Sendable, Equatable, Decodable {
    public let request: UInt64
    public let on: HostMachine
    public let secondsLeft: UInt64
    public let joins: HostMachine?
    public let answered: Bool
}

public struct HostVouchWait: Sendable, Equatable, Decodable {
    public let secondsLeft: UInt64
    public let by: [HostMachine]
}

public struct HostForgotYou: Sendable, Equatable, Decodable {
    public let machine: HostMachine
    public let controls: Bool
    public let by: HostMachine?

    public init(machine: HostMachine, controls: Bool, by: HostMachine? = nil) {
        self.machine = machine
        self.controls = controls
        self.by = by
    }
}

public struct HostGone: Sendable, Equatable, Decodable {
    public let machine: HostMachine
    public let isFromHere: Bool

    public init(machine: HostMachine, isFromHere: Bool) {
        self.machine = machine
        self.isFromHere = isFromHere
    }
}

public struct HostToldName: Sendable, Equatable, Decodable {
    public let number: UInt64
    public let name: String
}

public struct HostForgotten: Sendable, Equatable, Decodable {
    public let machine: HostMachine
    public let notTold: [HostMachine]

    public init(machine: HostMachine, notTold: [HostMachine]) {
        self.machine = machine
        self.notTold = notTold
    }
}

public struct HostPath: Sendable, Equatable, Decodable {
    public enum How: String, Sendable, Decodable {
        case direct, internet
        case noAnswer = "none"
    }

    public let machine: HostMachine
    public let how: How
    public let lastSeen: UInt64?

    public init(machine: HostMachine, how: How, lastSeen: UInt64? = nil) {
        self.machine = machine
        self.how = how
        self.lastSeen = lastSeen
    }
}

public struct HostReach: Sendable, Equatable, Decodable {
    public enum Server: String, Sendable, Decodable {
        case ok, noAnswer, refused
    }

    public let server: Server
    public let wrongClocks: [HostMachine]

    public init(server: Server, wrongClocks: [HostMachine] = []) {
        self.server = server
        self.wrongClocks = wrongClocks
    }
}

public enum HostStanding: Sendable, Equatable, Decodable {
    case fine
    case loosens(at: UInt64)
    case cut
    case anotherAccount

    public init(from decoder: any Decoder) throws {
        let one = try HostCase(decoder)
        self =
            switch one.name {
            case "fine": try one.alone(.fine)
            case "loosensAt": .loosens(at: try one.read())
            case "cut": try one.alone(.cut)
            case "anotherAccount": try one.alone(.anotherAccount)
            default: throw one.unknown
            }
    }
}

public struct HostMet: Sendable, Equatable, Decodable {
    public struct Other: Sendable, Equatable, Decodable {
        public let number: UInt64
        public let since: UInt64
        public let saysItIs: HostAccount.System
        public let enteredByCode: Bool
    }

    public let number: String
    public let secondsLeft: UInt64
    public let with: Other
}

public enum HostEnded: Sendable, Equatable, Decodable {
    private struct Joined: Decodable {
        let machine: HostMachine
    }

    private struct Entered: Decodable {
        let name: String?
    }

    private struct Switched: Decodable {
        let hasLeft: Bool
    }

    private struct Later: Decodable {
        let at: UInt64
    }

    public struct Crossings: Sendable, Equatable, Decodable {
        public let known: [HostCrossing]
        public let unreadable: Int
        public let stuck: [HostStuck]
        public let kept: [HostKeptAside]

        public init(known: [HostCrossing], unreadable: Int, stuck: [HostStuck], kept: [HostKeptAside] = []) {
            self.known = known
            self.unreadable = unreadable
            self.stuck = stuck
            self.kept = kept
        }
    }

    case moved(HostMoved)
    case here(HostHere)
    case crossings(Crossings)
    case setAside(Int)
    case refused(HostWhy)
    case done(HostOutcome)
    case code(HostCode)
    case noRoad, notSent, notConfirmed, boxFailed, cancelled, unsure, forgotten, joinAgain, forgot, notForgot, startAgain
    case switchedAccount(hasLeft: Bool)
    case entered(name: String?)
    case account(HostAccount)
    case accountDeletedLater(at: UInt64)
    case joined(HostMachine)
    case notDone(HostAccountWhy)
    case leftAccount, accountChanged, accountDeleted, youChanged, computerNamed, vouched, givenUp, unknown

    public init(from decoder: any Decoder) throws {
        let one = try HostCase(decoder)
        self =
            switch one.name {
            case "moved": .moved(try one.read())
            case "here": .here(try one.read())
            case "crossings": .crossings(try one.read())
            case "setAside": .setAside(try one.read())
            case "refused": .refused(try one.read())
            case "done": .done(try one.read())
            case "code": .code(try one.read())
            case "noRoad": try one.alone(.noRoad)
            case "notSent": try one.alone(.notSent)
            case "notConfirmed": try one.alone(.notConfirmed)
            case "boxFailed": try one.alone(.boxFailed)
            case "cancelled": try one.alone(.cancelled)
            case "unsure": try one.alone(.unsure)
            case "forgotten": try one.alone(.forgotten)
            case "joinAgain": try one.alone(.joinAgain)
            case "forgot": try one.alone(.forgot)
            case "notForgot": try one.alone(.notForgot)
            case "startAgain": try one.alone(.startAgain)
            case "switchedAccount": .switchedAccount(hasLeft: try one.read(Switched.self).hasLeft)
            case "entered": .entered(name: try one.read(Entered.self).name)
            case "account": .account(try one.read())
            case "accountDeletedLater": .accountDeletedLater(at: try one.read(Later.self).at)
            case "joined": .joined(try one.read(Joined.self).machine)
            case "notDone": .notDone(try one.read())
            case "leftAccount": try one.alone(.leftAccount)
            case "accountChanged": try one.alone(.accountChanged)
            case "accountDeleted": try one.alone(.accountDeleted)
            case "youChanged": try one.alone(.youChanged)
            case "computerNamed": try one.alone(.computerNamed)
            case "vouched": try one.alone(.vouched)
            case "givenUp": try one.alone(.givenUp)
            case "unknown": try one.alone(.unknown)
            default: throw one.unknown
            }
    }
}

extension HostEnded {
    public var isSilence: Bool {
        switch self {
        case .noRoad, .notSent, .unsure, .refused(.unsure), .done(.notDone(.unsure)): true
        default: false
        }
    }
}

public enum HostNews: Sendable, Equatable, Decodable {
    case goes(at: UInt64, of: UInt64)
    case opensWithout(HostLeftOut)
    case isBig(HostBig)
    case ordersClaude(HostOrdersAsked)
    case openPage(url: String)
    case waitsForOther, waitsForTheirYes
    case met(HostMet)
    case waitsForAVouch(HostVouchWait)
    case ended(HostEnded)

    private struct Page: Decodable {
        let url: String
    }

    private struct Goes: Decodable {
        struct Total: Decodable {
            let bytes: UInt64
        }
        let at: UInt64
        let total: Total
    }

    public init(from decoder: any Decoder) throws {
        let one = try HostCase(decoder)
        switch one.name {
        case "goes":
            let goes: Goes = try one.read()
            self = .goes(at: goes.at, of: goes.total.bytes)
        case "opensWithout": self = .opensWithout(try one.read())
        case "isBig": self = .isBig(try one.read())
        case "ordersClaude": self = .ordersClaude(try one.read())
        case "openPage": self = .openPage(url: try one.read(Page.self).url)
        case "waitsForOther": self = try one.alone(.waitsForOther)
        case "met": self = .met(try one.read())
        case "waitsForAVouch": self = .waitsForAVouch(try one.read())
        case "waitsForTheirYes": self = try one.alone(.waitsForTheirYes)
        case "ended": self = .ended(try one.read())
        default: throw one.unknown
        }
    }
}
