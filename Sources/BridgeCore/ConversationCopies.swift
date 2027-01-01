import Foundation

public enum ConversationRelation: Sendable, Equatable {
    case same
    case macAhead
    case windowsAhead
    case diverged

    public init(mac: Data, windows: Data) {
        if mac == windows {
            self = .same
        } else if mac.count > windows.count, mac.starts(with: windows) {
            self = .macAhead
        } else if windows.count > mac.count, windows.starts(with: mac) {
            self = .windowsAhead
        } else {
            self = .diverged
        }
    }
}

public struct LeftOnWindows: Sendable, Equatable {
    public var kept: String?
    public var problems: [String]
    public var warnings: [String]

    public init(kept: String?, problems: [String], warnings: [String] = []) {
        self.kept = kept
        self.problems = problems
        self.warnings = warnings
    }

    public var notice: String {
        if !problems.isEmpty { return Words.StuckMove.still(why: problems.joined(separator: " ")) }
        let done =
            kept.map { Words.StuckMove.doneKept(folder: $0) }
            ?? Words.StuckMove.done
        return ([done] + warnings).joined(separator: " ")
    }
}

public struct StuckCrossing: Sendable, Equatable, Identifiable {
    public var record: CrossingRecord
    public var problems: [String]

    public init(record: CrossingRecord, problems: [String]) {
        self.record = record
        self.problems = problems
    }

    public var id: String { record.agent.sessionID }

    public var title: String { Words.StuckMove.title(agent: record.agent.handle) }

    public var reached: String {
        let last = record.lastStepDone.map { Words.StuckMove.lastStep(step: $0.title) } ?? Words.StuckMove.noStep
        return record.partlyUndone ? Words.StuckMove.partlyUndone(last: last) : last
    }

    public static func leaveNote(leftovers: String) -> String {
        Words.StuckMove.leaveNote(folder: leftovers)
    }
}
