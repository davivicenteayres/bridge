import BridgeCore
import Foundation

if CommandLine.arguments.contains("--script") {
    print(WindowsBridge.agentsCommand)
    exit(0)
}

func since(_ seconds: Int?) -> String {
    guard let s = seconds else { return "?" }
    if s < 3600 { return "\(s / 60) min" }
    if s < 86400 { return "\(s / 3600) h \(s % 3600 / 60) min" }
    return "\(s / 86400) d \(s % 86400 / 3600) h"
}

let list = await WindowsBridge().agents()
if list.agents.isEmpty && list.problems.isEmpty { print("nenhum agente rodando") }
for group in list.groups {
    print("\(group.name)")
    for a in group.agents {
        print("  \(a.rexWindow ?? "?")\tpid \(a.pid)\t\(a.displayCwd)\tccd \(a.args)\thá \(since(a.runningSeconds))\t\(a.claudeSessionID)")
    }
}
for problem in list.problems { print("problema: \(problem)") }
exit(list.problems.isEmpty ? 0 : 1)
