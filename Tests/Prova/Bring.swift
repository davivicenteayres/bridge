import Foundation

@testable import BridgeCore

enum BringForProof {
    static func run(_ name: String?) async -> Int32 {
        guard ProcessInfo.processInfo.environment["GITHUB_ACTIONS"] == "true" else {
            return said("traz um agente sem perguntar à pessoa: só corre no CI.")
        }
        guard let name else { return said("uso: kb-prova --bring NOME") }
        let bridge = BridgeConfig.live()
        let list = await BackgroundSessions(device: .windows, bridge: bridge).list()
        guard let agent = list.sessions.lazy.compactMap({ Agent(session: $0, on: .windows) }).first(where: { $0.sessionName == name }) else {
            return said("o \(name) não está no Windows: \(list.problem ?? "a lista veio sem ele")")
        }
        let resolver = LiveCrossingResolver(builder: CrossingAgentBuilder(windows: WindowsBridge(config: bridge)))
        switch await resolver.resolve(agent) {
        case .failure(let refusal): return said("a Bridge recusou trazer o \(name): \(refusal.reason)")
        case .success(let move):
            switch await CrossingEngine(ops: NativeCrossingOps(bridge: bridge)).cross(move) {
            case .failure(let error): return said("o \(name) não veio: \(error)")
            case .success(let record):
                print("kb-prova: o \(name) veio. Avisos: \(record.warnings)")
                return 0
            }
        }
    }

    private static func said(_ why: String) -> Int32 {
        FileHandle.standardError.write(Data("kb-prova: \(why)\n".utf8))
        return 1
    }
}
