import CoreGraphics
import Darwin
import Foundation
import IOKit
import IOKit.ps
import IOKit.pwr_mgt
import Synchronization

// The Mac as a place for agents (spec #689): on the charger, how many more fit by memory
// ("cabem ~3", an estimate), and kept awake only while it holds agents that came from another computer.

/// What the Mac looks like now, for the Ponte's "Trazer pra cá" and "não cabe".
public struct MacHostState: Sendable, Equatable {
    /// On the charger. Nil when macOS didn't say (a desktop Mac has no battery and is always on power).
    public var onPower: Bool?
    /// The lid is open. Nil when there is no lid (a desktop Mac) or macOS didn't say. Never a refusal: a
    /// closed lid on the charger (with an external display, the only way macOS keeps a closed Mac awake) is fine (#1148).
    public var lidOpen: Bool?
    /// A display other than the built-in one is on. Nil when macOS didn't say.
    public var externalDisplay: Bool?
    public var memory: Memory
    /// Memory that can go to new agents without pushing the Mac into swap: free + speculative + inactive
    /// (purgeable pages already sit in the active and inactive lists, so they aren't added again).
    public var availableBytes: UInt64

    public init(onPower: Bool?, lidOpen: Bool?, externalDisplay: Bool? = nil, memory: Memory, availableBytes: UInt64) {
        self.onPower = onPower
        self.lidOpen = lidOpen
        self.externalDisplay = externalDisplay
        self.memory = memory
        self.availableBytes = availableBytes
    }

    /// Why agents shouldn't come now, in Portuguese, or nil when they can.
    public var notReady: String? {
        if onPower == false { return "O Mac está na bateria. Ligue na tomada pra trazer agentes." }
        return nil
    }

    /// What closing the lid would do to the agents here, in Portuguese, or nil when it does nothing to them.
    /// Keeping the Mac awake (`SleepGuard`) stops idle sleep, not lid sleep: with no external display a
    /// closed lid puts the Mac to sleep even on the charger, and the agents stop until it opens (#1164).
    public var lidWarning: String? {
        guard lidOpen == true, externalDisplay == false else { return nil }
        return "Sem monitor externo, fechar a tampa faz o Mac dormir, e os agentes param até abrir de novo."
    }
}

/// How many more agents fit, as an estimate.
public struct MacCapacity: Sendable, Equatable {
    /// What one agent takes, by default, when none runs here to measure: `claude` plus its tools.
    public static let defaultPerAgent: UInt64 = 1_500_000_000
    /// Kept for the Mac itself (apps, the browser, the build an agent starts).
    public static let reserve: UInt64 = 4_000_000_000

    public var fits: Int
    /// The memory one agent was taken to need.
    public var perAgent: UInt64

    /// `available` minus the reserve, divided by what one agent takes. `measured` is the memory of the
    /// agents running here now (resident, in bytes): their average beats the default, when there are any.
    public static func estimate(available: UInt64, measured: [UInt64] = [], reserve: UInt64 = MacCapacity.reserve) -> MacCapacity {
        let real = measured.filter { $0 > 0 }
        // Never below the default: an agent that just started is small and grows.
        let average = real.isEmpty ? defaultPerAgent : max(defaultPerAgent, real.reduce(0, +) / UInt64(real.count))
        let room = available > reserve ? available - reserve : 0
        return MacCapacity(fits: Int(room / average), perAgent: average)
    }

    /// "cabem ~3", "cabe ~1", "não cabe mais nenhum".
    public var label: String {
        switch fits {
        case 0: "não cabe mais nenhum"
        case 1: "cabe ~1"
        default: "cabem ~\(fits)"
        }
    }
}

public enum MacHost {
    /// Reads power, lid and memory now. Cheap: no process is started.
    public static func current() -> MacHostState {
        let (total, available) = memory()
        return MacHostState(
            onPower: onPower(), lidOpen: lidOpen(), externalDisplay: externalDisplay(),
            memory: Memory(usedBytes: total > available ? total - available : 0, totalBytes: total),
            availableBytes: available)
    }

    /// The resident memory of these processes, in bytes (0 for one that's gone).
    public static func residentBytes(pids: [Int]) -> [UInt64] {
        pids.map { pid in
            var info = proc_taskinfo()
            let size = Int32(MemoryLayout<proc_taskinfo>.size)
            return proc_pidinfo(Int32(pid), PROC_PIDTASKINFO, 0, &info, size) == size ? info.pti_resident_size : 0
        }
    }

    static func onPower() -> Bool? {
        guard let info = IOPSCopyPowerSourcesInfo()?.takeRetainedValue(),
            let type = IOPSGetProvidingPowerSourceType(info)?.takeUnretainedValue() as String?
        else { return nil }
        return type == kIOPMACPowerKey
    }

    /// `AppleClamshellState` on the power root domain: true = closed. A Mac without a lid has no such key (nil).
    static func lidOpen() -> Bool? {
        let root = IOServiceGetMatchingService(kIOMainPortDefault, IOServiceMatching("IOPMrootDomain"))
        guard root != 0 else { return nil }
        defer { IOObjectRelease(root) }
        guard
            let value = IORegistryEntryCreateCFProperty(root, "AppleClamshellState" as CFString, kCFAllocatorDefault, 0)?
                .takeRetainedValue() as? Bool
        else { return nil }
        return !value
    }

    /// True when an active display other than the built-in one is on.
    static func externalDisplay() -> Bool? {
        var count: UInt32 = 0
        guard CGGetActiveDisplayList(0, nil, &count) == .success else { return nil }
        var ids = [CGDirectDisplayID](repeating: 0, count: Int(count))
        guard CGGetActiveDisplayList(count, &ids, &count) == .success else { return nil }
        return ids.prefix(Int(count)).contains { CGDisplayIsBuiltin($0) == 0 }
    }

    static func memory() -> (total: UInt64, available: UInt64) {
        let total = ProcessInfo.processInfo.physicalMemory
        var stats = vm_statistics64()
        var count = mach_msg_type_number_t(MemoryLayout<vm_statistics64>.size / MemoryLayout<integer_t>.size)
        let result = withUnsafeMutablePointer(to: &stats) {
            $0.withMemoryRebound(to: integer_t.self, capacity: Int(count)) { host_statistics64(mach_host_self(), HOST_VM_INFO64, $0, &count) }
        }
        guard result == KERN_SUCCESS else { return (total, 0) }
        let page = UInt64(getpagesize())
        let pages = UInt64(stats.free_count) + UInt64(stats.speculative_count) + UInt64(stats.inactive_count)
        return (total, min(total, pages * page))
    }
}

// MARK: - Not sleeping while it holds agents

/// The power assertion, behind a protocol so the rules are tested without touching the Mac's sleep.
public protocol SleepAssertions: Sendable {
    /// Returns an id to release with, or nil when macOS refused.
    func hold(reason: String) -> UInt32?
    func release(_ id: UInt32)
}

/// The real one: `PreventUserIdleSystemSleep`, which keeps the Mac awake but lets the screen sleep.
public struct IOKitSleepAssertions: SleepAssertions {
    public init() {}

    public func hold(reason: String) -> UInt32? {
        var id = IOPMAssertionID(0)
        let result = IOPMAssertionCreateWithName(
            kIOPMAssertPreventUserIdleSystemSleep as CFString, IOPMAssertionLevel(kIOPMAssertionLevelOn), reason as CFString, &id)
        return result == kIOReturnSuccess ? id : nil
    }

    public func release(_ id: UInt32) { IOPMAssertionRelease(id) }
}

/// Keeps the Mac awake exactly while it holds agents that came from another computer, and lets it
/// sleep again when the last one leaves. One assertion at most, however many agents.
public final class SleepGuard: Sendable {
    private let assertions: any SleepAssertions
    private let held = Mutex<UInt32?>(nil)

    public init(assertions: any SleepAssertions = IOKitSleepAssertions()) { self.assertions = assertions }

    /// The Mac is being kept awake now.
    public var isHolding: Bool { held.withLock { $0 != nil } }

    /// Call with how many agents came here from another computer, each time it changes.
    public func update(migratedAgents count: Int) {
        held.withLock { held in
            if count > 0, held == nil {
                held = assertions.hold(reason: "Kiwi Bridge: \(count == 1 ? "1 agente veio" : "\(count) agentes vieram") de outro computador")
            } else if count <= 0, let id = held {
                assertions.release(id)
                held = nil
            }
        }
    }

    deinit {
        if let id = held.withLock({ $0 }) { assertions.release(id) }
    }
}
