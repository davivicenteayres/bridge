import Foundation

public enum Reachability: String, Sendable, Codable {
    case reachable
    case unreachable
}

public struct Memory: Sendable, Codable, Equatable {
    public var usedBytes: UInt64
    public var totalBytes: UInt64

    public init(usedBytes: UInt64, totalBytes: UInt64) {
        self.usedBytes = usedBytes
        self.totalBytes = totalBytes
    }

    public var freeBytes: UInt64 { totalBytes > usedBytes ? totalBytes - usedBytes : 0 }
}

public struct BridgeStatus: Sendable, Codable, Equatable {
    public var windows: Reachability
    public var windowsMemory: Memory?
    public var parked: Bool?
    public var problems: [String]
    public var checkedAt: Date
    public var elapsedSeconds: Double

    public init(
        windows: Reachability,
        windowsMemory: Memory? = nil,
        parked: Bool? = nil,
        problems: [String] = [],
        checkedAt: Date = Date(),
        elapsedSeconds: Double = 0
    ) {
        self.windows = windows
        self.windowsMemory = windowsMemory
        self.parked = parked
        self.problems = problems
        self.checkedAt = checkedAt
        self.elapsedSeconds = elapsedSeconds
    }

    public enum Mode: String, Sendable, Codable {
        case code
        case game
        case offline
        case unknown
    }

    public var mode: Mode {
        guard windows == .reachable else { return .offline }
        guard let parked else { return .unknown }
        return parked ? .game : .code
    }
}
