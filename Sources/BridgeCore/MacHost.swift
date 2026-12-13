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
        if onPower == false { return "O Mac está na bateria. Ligue na tomada pra trazer agentes." }
        return nil
    }

    public var lidWarning: String? {
        guard lidOpen == true, externalDisplay == false else { return nil }
        return "Sem monitor externo, fechar a tampa faz o Mac dormir, e os agentes param até abrir de novo."
    }
}

public struct MacCapacity: Sendable, Equatable {
    public static let defaultPerAgent: UInt64 = 1_500_000_000
    public static let reserve: UInt64 = 4_000_000_000

    public var fits: Int
    public var perAgent: UInt64

    public static func estimate(available: UInt64, measured: [UInt64] = [], reserve: UInt64 = MacCapacity.reserve) -> MacCapacity {
        let real = measured.filter { $0 > 0 }
        let average = real.isEmpty ? defaultPerAgent : max(defaultPerAgent, real.reduce(0, +) / UInt64(real.count))
        let room = available > reserve ? available - reserve : 0
        return MacCapacity(fits: Int(room / average), perAgent: average)
    }

    public var label: String {
        switch fits {
        case 0: "não cabe mais nenhum"
        case 1: "cabe ~1"
        default: "cabem ~\(fits)"
        }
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
    private let assertions: any SleepAssertions
    private let held = Mutex<UInt32?>(nil)

    public init(assertions: any SleepAssertions = IOKitSleepAssertions()) { self.assertions = assertions }

    public var isHolding: Bool { held.withLock { $0 != nil } }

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
