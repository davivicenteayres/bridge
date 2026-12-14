import BridgeCore
import Foundation

let json = CommandLine.arguments.contains("--json")
let status = await WindowsBridge(config: .live()).status()

if json {
    let encoder = JSONEncoder()
    encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
    encoder.dateEncodingStrategy = .iso8601
    print(String(decoding: try encoder.encode(status), as: UTF8.self))
} else {
    func gb(_ bytes: UInt64) -> String { String(format: "%.1f GB", Double(bytes) / 1_073_741_824) }

    switch status.mode {
    case .offline: print("Windows: fora do ar")
    case .code: print("WSL: ligado (modo código)")
    case .game: print("WSL: desligado (modo jogo)")
    case .unknown: print("WSL: não sei")
    }
    if let m = status.windowsMemory { print("Windows: \(gb(m.freeBytes)) livres de \(gb(m.totalBytes))") }
    if let m = status.wslMemory { print("memória do WSL: \(gb(m.usedBytes)) usados de \(gb(m.totalBytes))") }
    for problem in status.problems { print("problema: \(problem)") }
    print(String(format: "(em %.1f s)", status.elapsedSeconds))
}

exit(status.mode == .offline ? 1 : 0)
