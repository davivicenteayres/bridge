import Foundation

/// Whether the Windows machine answers on `ssh windows`.
public enum Reachability: String, Sendable, Codable {
    case reachable
    case unreachable
}

/// The WSL distro the agents run in. Running means code mode, stopped means game mode.
public enum WSLState: String, Sendable, Codable {
    case running
    case stopped
    /// Windows didn't answer, so we can't tell.
    case unknown
}

/// Memory in bytes.
public struct Memory: Sendable, Codable, Equatable {
    public var usedBytes: UInt64
    public var totalBytes: UInt64

    public init(usedBytes: UInt64, totalBytes: UInt64) {
        self.usedBytes = usedBytes
        self.totalBytes = totalBytes
    }

    public var freeBytes: UInt64 { totalBytes > usedBytes ? totalBytes - usedBytes : 0 }
}

/// One look at the Windows machine and its WSL.
public struct BridgeStatus: Sendable, Codable, Equatable {
    public var windows: Reachability
    public var wsl: WSLState
    /// RAM of the whole Windows machine.
    public var windowsMemory: Memory?
    /// What the WSL Linux uses, from `free -b` inside it. Only when WSL is running and answers.
    public var wslMemory: Memory?
    /// Whether the WSL Linux answered on `ssh win` (port 2222). Nil when WSL is not running.
    public var linuxReachable: Bool?
    /// What went wrong, in Portuguese, for the screen. Empty when all is well.
    public var problems: [String]
    public var checkedAt: Date
    /// How long the check took, in seconds.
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

    /// The mode the way the person thinks of it.
    public enum Mode: String, Sendable, Codable {
        /// WSL on, agents can run.
        case code
        /// WSL off, the RAM is free for games.
        case game
        /// Windows didn't answer.
        case offline
        /// Windows answered, but we couldn't read the WSL state.
        case unknown
    }

    public var mode: Mode {
        switch (windows, wsl) {
        case (.unreachable, _): .offline
        case (.reachable, .running): .code
        case (.reachable, .stopped): .game
        case (.reachable, .unknown): .unknown
        }
    }
}
