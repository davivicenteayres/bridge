import Foundation

public enum ReturnStep: String, Sendable, Codable, CaseIterable {
    case preflight
    case stopOnMac
    case commitWork
    case sendCode
    case moveConversation
    case startOnWindows
    case cleanUp

    var needsFiles: Bool { [.commitWork, .sendCode].contains(self) }

    func applies(to agent: CrossingAgent) -> Bool { !(agent.filesStay && needsFiles) }

    public static func steps(of agent: CrossingAgent) -> [ReturnStep] { allCases.filter { $0.applies(to: agent) } }

    public var title: String {
        switch self {
        case .preflight: Words.CrossingStep.check
        case .stopOnMac: Words.CrossingStep.pauseMac
        case .commitWork: Words.CrossingStep.keepCode
        case .sendCode: Words.CrossingStep.sendCode
        case .moveConversation: Words.CrossingStep.sendTalk
        case .startOnWindows: Words.CrossingStep.resumeWindows
        case .cleanUp: Words.CrossingStep.tidyMac
        }
    }
}

struct OldJoin: Sendable, Codable, Equatable {
    var handle: String
    var seat: OldSeat
    var files: [CrossingFile]
}

public struct WayBack: Sendable, Codable, Equatable {
    var joined: OldJoin?
    public var done: [ReturnStep] = []
    public var code: CodeSnapshot?
    public var windowsCheckout: MacCheckout?
    public var moved: [CrossingFile.Kind] = []
    public var macSeatToken: String?
    var pauseAsked: Bool?
    public var startedAt: Date

    var options: [String]?
    var mayWake: Bool?

    public init(startedAt: Date = Date()) { self.startedAt = startedAt }

    public init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        joined = try c.decodeIfPresent(OldJoin.self, forKey: .joined)
        done = try c.decode([Lenient<ReturnStep>].self, forKey: .done).values()
        code = try c.decodeIfPresent(CodeSnapshot.self, forKey: .code)
        windowsCheckout = try c.decodeIfPresent(MacCheckout.self, forKey: .windowsCheckout)
        moved = try c.decode([CrossingFile.Kind].self, forKey: .moved)
        macSeatToken = try c.decodeIfPresent(String.self, forKey: .macSeatToken)
        pauseAsked = try c.decodeIfPresent(Bool.self, forKey: .pauseAsked)
        startedAt = try c.decode(Date.self, forKey: .startedAt)
        options = try c.decodeIfPresent([String].self, forKey: .options)
        mayWake = try c.decodeIfPresent(Bool.self, forKey: .mayWake)
    }
}

public enum ReturnEvent: Sendable, Equatable {
    case step(ReturnStep)
    case stepDone(ReturnStep)
    case undoing(ReturnStep)
    case back(CrossingRecord, warnings: [String])
    case stayed(CrossingError, undoProblems: [String])
}

extension CrossingAgent {
    public var returnPrompt: String {
        if filesStay {
            return Words.ToAgent.backTalk(folder: windowsFolder ?? project, from: macFolder)
        }
        return Words.ToAgent.back(folder: windowsFolder ?? "~/code/\(project)", from: macFolder)
    }

    public var stayedPrompt: String { Words.ToAgent.stayedMac(folder: macFolder) }
}
