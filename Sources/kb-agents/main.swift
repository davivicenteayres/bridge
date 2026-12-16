import BridgeCore
import Foundation

BridgeLog.startForTool("kb-agents")
let list = await BackgroundSessions(device: .windows, bridge: BridgeConfig()).list()
if let problem = list.problem {
    print("problema: \(problem)")
    exit(1)
}
let background = list.sessions.filter { $0.kind == .background }
if background.isEmpty { print("nenhuma sessão em segundo plano no Windows") }
for session in background {
    let state = session.isAlive ? "rodando" : "dormindo"
    print("\(session.name ?? session.shortID ?? "?")\t\(state)\t\(session.cwd)\t\(session.sessionID ?? "?")")
}
exit(0)
