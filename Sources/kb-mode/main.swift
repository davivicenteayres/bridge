import BridgeCore
import Foundation

BridgeLog.startForTool("kb-mode")
let args = Array(CommandLine.arguments.dropFirst())
let target: ModeTarget
switch args.first {
case "code": target = .code
case "game": target = .game(now: args.contains("--now"))
default:
    print("uso: kb-mode code | kb-mode game [--now]")
    exit(2)
}

var ok = false
for await event in WindowsBridge(config: .live()).switchMode(to: target) {
    switch event {
    case .plan(let steps): print("passos: " + steps.map(\.title).joined(separator: " → "))
    case .step(let step, .running): print("… \(step.title)")
    case .step(let step, .done(let detail)): print("✓ \(step.title)" + (detail.map { ": \($0)" } ?? ""))
    case .step(let step, .skipped(let why)): print("– \(step.title): \(why)")
    case .step(let step, .warning(let why)): print("! \(step.title): \(why)")
    case .step(let step, .failed(let why)): print("✗ \(step.title): \(why)")
    case .output(_, let line): print("    \(line)")
    case .stillWorking: break
    case .finished(let success, let message):
        ok = success
        print(message)
    }
}
exit(ok ? 0 : 1)
