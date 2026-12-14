import Foundation

public enum Reachability: String, Sendable, Codable {
    case reachable
    case unreachable
}

public enum WSLState: String, Sendable, Codable {
    case running
    case stopped
    case unknown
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
    public var wsl: WSLState
    public var windowsMemory: Memory?
    public var wslMemory: Memory?
    public var linuxReachable: Bool?
    public var parked: Bool?
    public var problems: [String]
    public var checkedAt: Date
    public var elapsedSeconds: Double

    public init(
        windows: Reachability,
        wsl: WSLState,
        windowsMemory: Memory? = nil,
        wslMemory: Memory? = nil,
        linuxReachable: Bool? = nil,
        problems: [String] = [],
        checkedAt: Date = Date(),
        elapsedSeconds: Double = 0
    ) {
        self.windows = windows
        self.wsl = wsl
        self.windowsMemory = windowsMemory
        self.wslMemory = wslMemory
        self.linuxReachable = linuxReachable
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
        if windows == .reachable, let parked { return parked ? .game : .code }
        return switch (windows, wsl) {
        case (.unreachable, _): .offline
        case (.reachable, .running): .code
        case (.reachable, .stopped): .game
        case (.reachable, .unknown): .unknown
        }
    }
}
