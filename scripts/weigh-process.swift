import Darwin
import Foundation

typealias ResponsibleFor = @convention(c) (pid_t) -> pid_t

struct Usage {
    let footprint: UInt64
    let cpuNanoseconds: UInt64
}

struct Weight {
    let processes: Int
    let megabytes: Double
    let peakMegabytes: Double
    let cpuPercent: Double
    let drawsPage: Bool
}

let pageDrawer = "com.apple.WebKit.WebContent"

enum WeighError: Error, CustomStringConvertible {
    case usage
    case noResponsibility
    case gone(pid_t)

    var description: String {
        switch self {
        case .usage:
            "uso: swift scripts/weigh-process.swift PID SEGUNDOS"
        case .noResponsibility:
            "não achei o responsibility_get_pid_responsible_for_pid neste macOS."
        case .gone(let pid):
            "o processo \(pid) não está mais rodando."
        }
    }
}

func responsibleFor() throws -> ResponsibleFor {
    guard let handle = dlopen(nil, RTLD_NOW),
        let symbol = dlsym(handle, "responsibility_get_pid_responsible_for_pid")
    else { throw WeighError.noResponsibility }
    return unsafeBitCast(symbol, to: ResponsibleFor.self)
}

func everyPid() -> [pid_t] {
    let room = Int(proc_listallpids(nil, 0)) + 256
    var pids = [pid_t](repeating: 0, count: room)
    let found = pids.withUnsafeMutableBufferPointer { buffer in
        proc_listallpids(buffer.baseAddress, Int32(buffer.count * MemoryLayout<pid_t>.size))
    }
    return pids.prefix(max(0, Int(found))).filter { $0 > 0 }
}

func parent(of pid: pid_t) -> pid_t? {
    var info = proc_bsdinfo()
    let size = Int32(MemoryLayout<proc_bsdinfo>.size)
    guard proc_pidinfo(pid, PROC_PIDTBSDINFO, 0, &info, size) == size else { return nil }
    return pid_t(info.pbi_ppid)
}

func tree(of root: pid_t, responsible: ResponsibleFor) -> Set<pid_t> {
    let pids = everyPid()
    var family: Set<pid_t> = [root]
    for pid in pids where pid != root && responsible(pid) == root {
        family.insert(pid)
    }
    let parents = Dictionary(uniqueKeysWithValues: pids.compactMap { pid in parent(of: pid).map { (pid, $0) } })
    var grew = true
    while grew {
        grew = false
        for (pid, dad) in parents where !family.contains(pid) && family.contains(dad) {
            family.insert(pid)
            grew = true
        }
    }
    return family
}

func executableName(of pid: pid_t) -> String? {
    var path = [CChar](repeating: 0, count: 4 * Int(MAXPATHLEN))
    let length = proc_pidpath(pid, &path, UInt32(path.count))
    guard length > 0 else { return nil }
    let bytes = path.prefix(Int(length)).map { UInt8(bitPattern: $0) }
    return String(decoding: bytes, as: UTF8.self).split(separator: "/").last.map(String.init)
}

func usage(of pid: pid_t, ticks: mach_timebase_info_data_t) -> Usage? {
    var info = rusage_info_v4()
    let read = withUnsafeMutablePointer(to: &info) { pointer in
        pointer.withMemoryRebound(to: rusage_info_t?.self, capacity: 1) { raw in
            proc_pid_rusage(pid, RUSAGE_INFO_V4, raw)
        }
    }
    guard read == 0 else { return nil }
    let ticksSpent = info.ri_user_time + info.ri_system_time
    return Usage(
        footprint: info.ri_phys_footprint,
        cpuNanoseconds: ticksSpent * UInt64(ticks.numer) / UInt64(ticks.denom)
    )
}

func weigh(_ root: pid_t, seconds: Int) throws -> Weight {
    let responsible = try responsibleFor()
    var ticks = mach_timebase_info_data_t()
    mach_timebase_info(&ticks)
    guard kill(root, 0) == 0 else { throw WeighError.gone(root) }

    let startedAt = DispatchTime.now().uptimeNanoseconds
    var cpuAtStart: [pid_t: UInt64] = [:]
    for pid in tree(of: root, responsible: responsible) {
        cpuAtStart[pid] = usage(of: pid, ticks: ticks)?.cpuNanoseconds
    }
    var footprints: [UInt64] = []
    var cpuAtEnd: [pid_t: UInt64] = [:]
    var largest = 0
    var drawsPage = false
    for _ in 0..<seconds {
        Thread.sleep(forTimeInterval: 1)
        guard kill(root, 0) == 0 else { throw WeighError.gone(root) }
        let family = tree(of: root, responsible: responsible)
        largest = max(largest, family.count)
        drawsPage = drawsPage || family.contains { executableName(of: $0) == pageDrawer }
        var total: UInt64 = 0
        for pid in family {
            guard let now = usage(of: pid, ticks: ticks) else { continue }
            total += now.footprint
            cpuAtEnd[pid] = now.cpuNanoseconds
        }
        footprints.append(total)
    }
    let wall = Double(DispatchTime.now().uptimeNanoseconds - startedAt)
    let spent = cpuAtEnd.reduce(UInt64(0)) { sum, entry in
        sum + entry.value - min(entry.value, cpuAtStart[entry.key] ?? 0)
    }
    let average = Double(footprints.reduce(0, +)) / Double(max(1, footprints.count))
    return Weight(
        processes: largest,
        megabytes: average / 1_048_576,
        peakMegabytes: Double(footprints.max() ?? 0) / 1_048_576,
        cpuPercent: Double(spent) / wall * 100,
        drawsPage: drawsPage
    )
}

let words = CommandLine.arguments.dropFirst()
guard words.count == 2, let root = pid_t(words[words.startIndex]),
    let seconds = Int(words[words.startIndex + 1]), seconds > 0
else {
    FileHandle.standardError.write(Data("\(WeighError.usage)\n".utf8))
    exit(2)
}
do {
    let weight = try weigh(root, seconds: seconds)
    print(
        String(
            format: "%.1f %.2f %d %.1f %d", weight.megabytes, weight.cpuPercent, weight.processes,
            weight.peakMegabytes, weight.drawsPage ? 1 : 0))
} catch {
    FileHandle.standardError.write(Data("\(error)\n".utf8))
    exit(1)
}
