import Foundation

public enum HostStopped: String, Sendable, Equatable, Decodable, CaseIterable {
    case twoOfIt, oneWentBack, unreadable, olderThere, noDiskThere, noDiskHere

    public var triesAgain: Bool {
        switch self {
        case .twoOfIt, .oneWentBack, .unreadable: false
        case .olderThere, .noDiskThere, .noDiskHere: true
        }
    }

    public var word: String {
        switch self {
        case .twoOfIt, .oneWentBack, .unreadable: Words.Stopped.word
        case .olderThere: Words.Stopped.needsUpdate
        case .noDiskThere: Words.Stopped.fullThere
        case .noDiskHere: Words.Stopped.fullHere
        }
    }

    public func line(_ there: String) -> String {
        switch self {
        case .twoOfIt: Words.Stopped.twoOfIt
        case .oneWentBack: Words.Stopped.oneWentBack(there: there)
        case .unreadable: Words.Stopped.unreadable
        case .olderThere: Words.Stopped.olderThere(there: there)
        case .noDiskThere: Words.Stopped.noDiskThere(there: there)
        case .noDiskHere: Words.Stopped.noDiskHere
        }
    }

    public var next: String? {
        switch self {
        case .twoOfIt, .oneWentBack: Words.Stopped.ifCopied
        case .unreadable: Words.Stopped.toUseAgain
        case .olderThere, .noDiskThere, .noDiskHere: nil
        }
    }
}
