import Foundation
import Synchronization

public enum HomeWindows {
    public static let answered = "homeWindowsAnswered"

    public static func wasThere(_ defaults: UserDefaults = .standard, keys: [EloKey], kept: HomeRoad.Kept?) -> Bool {
        !keys.isEmpty || kept != nil || defaults.bool(forKey: answered)
    }

    public static func isNew(
        _ defaults: UserDefaults = .standard, keys: [EloKey], kept: HomeRoad.Kept?, answersNow: Bool, hasItsAgents: Bool
    ) -> Bool {
        !answersNow && !hasItsAgents && !wasThere(defaults, keys: keys, kept: kept)
    }

    public static func isNamed(_ host: String, in told: String?) -> Bool {
        let lines = (told ?? "").split(whereSeparator: \.isNewline).map { $0.split(separator: " ", maxSplits: 1) }
        guard let name = lines.first(where: { $0.count == 2 && $0[0].lowercased() == "hostname" })?[1] else { return false }
        return name.lowercased() != host.lowercased()
    }

    public static func whatSshWouldUse(_ host: String) -> String? {
        let (process, out) = (Process(), Pipe())
        process.executableURL = URL(filePath: HomeRoad.ssh)
        process.arguments = ["-G", host]
        (process.standardInput, process.standardOutput, process.standardError) = (FileHandle.nullDevice, out, FileHandle.nullDevice)
        guard (try? process.run()) != nil else { return nil }
        let pid = process.processIdentifier
        let late = DispatchWorkItem { kill(pid, SIGTERM) }
        DispatchQueue.global().asyncAfter(deadline: .now() + 3, execute: late)
        let told = try? out.fileHandleForReading.readToEnd()
        late.cancel()
        process.waitUntilExit()
        return process.terminationStatus == 0 ? told.flatMap { String(data: $0, encoding: .utf8) } : nil
    }
}

public final class HomeLookup: Sendable {
    private let host: String
    private let lasts: Duration
    private let wasThere: @Sendable () -> Bool
    private let ask: @Sendable (String) -> String?
    private let known = Mutex<(at: ContinuousClock.Instant, isNamed: Bool)?>(nil)

    public init(
        host: String, lasts: Duration = .seconds(60), wasThere: @escaping @Sendable () -> Bool,
        ask: @escaping @Sendable (String) -> String? = HomeWindows.whatSshWouldUse
    ) {
        (self.host, self.lasts, self.wasThere, self.ask) = (host, lasts, wasThere, ask)
    }

    public func leads() -> Bool {
        if wasThere() { return true }
        return known.withLock { known in
            if let known, ContinuousClock.now - known.at < lasts { return known.isNamed }
            let isNamed = HomeWindows.isNamed(host, in: ask(host))
            known = (.now, isNamed)
            return isNamed
        }
    }
}
