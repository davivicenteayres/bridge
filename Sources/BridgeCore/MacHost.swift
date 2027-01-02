import CoreGraphics
import Darwin
import Foundation
import IOKit
import IOKit.ps
import IOKit.pwr_mgt
import Synchronization

public struct MacHostState: Sendable, Equatable {
    public var onPower: Bool?
    public var lidOpen: Bool?
    public var externalDisplay: Bool?
    public var memory: Memory
    public var availableBytes: UInt64

    public init(onPower: Bool?, lidOpen: Bool?, externalDisplay: Bool? = nil, memory: Memory, availableBytes: UInt64) {
        self.onPower = onPower
        self.lidOpen = lidOpen
        self.externalDisplay = externalDisplay
        self.memory = memory
        self.availableBytes = availableBytes
    }

    public var notReady: String? {
        if onPower == false { return Words.MacReady.onBattery }
        return nil
    }

    public var lidWarning: String? {
        guard lidOpen == true, externalDisplay == false else { return nil }
        return Words.MacReady.lidSleeps
    }
}

public enum MacHost {
    public static func current() -> MacHostState {
        let (total, available) = memory()
        return MacHostState(
            onPower: onPower(), lidOpen: lidOpen(), externalDisplay: externalDisplay(),
            memory: Memory(usedBytes: total > available ? total - available : 0, totalBytes: total),
            availableBytes: available)
    }

    static func onPower() -> Bool? {
        guard let info = IOPSCopyPowerSourcesInfo()?.takeRetainedValue(),
            let type = IOPSGetProvidingPowerSourceType(info)?.takeUnretainedValue() as String?
        else { return nil }
        return type == kIOPMACPowerKey
    }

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

public protocol SleepAssertions: Sendable {
    func hold(reason: String) -> UInt32?
    func release(_ id: UInt32)
}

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

public final class SleepGuard: Sendable {
    public enum Road: Sendable { case home, others }

    private struct Held {
        var id: UInt32?
        var counts: [Road: Int] = [:]
        var misses = 0
    }

    private let assertions: any SleepAssertions
    private let held = Mutex(Held())

    public init(assertions: any SleepAssertions = IOKitSleepAssertions()) { self.assertions = assertions }

    public var isHolding: Bool { held.withLock { $0.id != nil } }

    public func guests(on road: Road) -> Int { held.withLock { $0.counts[road, default: 0] } }

    public func update(_ road: Road, guests count: Int) {
        held.withLock { held in
            if road == .home { held.misses = 0 }
            held.counts[road] = count
            settle(&held)
        }
    }

    public func looked(atHome count: Int?) {
        guard let count else { return }
        held.withLock { held in
            held.misses = count < held.counts[.home, default: 0] ? held.misses + 1 : 0
            guard held.misses != 1 else { return }
            held.misses = 0
            held.counts[.home] = count
            settle(&held)
        }
    }

    private func settle(_ held: inout Held) {
        let count = held.counts.values.reduce(0, +)
        if count > 0, held.id == nil {
            held.id = assertions.hold(reason: Words.StaysAwake.reason(count: count))
        } else if count <= 0, let id = held.id {
            assertions.release(id)
            held.id = nil
        }
    }

    deinit {
        if let id = held.withLock({ $0.id }) { assertions.release(id) }
    }
}
