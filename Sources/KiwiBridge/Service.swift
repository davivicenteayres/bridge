import BridgeCore
import Foundation

/// What the screens need from the Windows. The live one is `WindowsBridge`; the demo one fakes it,
/// for screenshots and for working on the design while the Windows is in game mode.
protocol BridgeService: Sendable {
    func status() async -> BridgeStatus
    func agents() async -> AgentList
    /// The agents running on this Mac.
    func macAgents() async -> AgentList
    func history() async -> GameHistory
    func switchMode(to target: ModeTarget) -> AsyncStream<ModeEvent>
    func openInRex(_ agent: Agent, on computer: Computer) async -> Bool
}

extension WindowsBridge: BridgeService {
    func history() async -> GameHistory { await gameHistory() }

    private var local: LocalAgents { LocalAgents(rexPath: config.rexPath) }

    func macAgents() async -> AgentList { await local.agents() }

    func openInRex(_ agent: Agent, on computer: Computer) async -> Bool {
        switch computer {
        case .mac: await local.openInRex(agent)
        case .windows: await openInRex(agent)
        }
    }
}

/// Fake Windows in code mode with four agents, and two more on the Mac. Switching modes plays the steps with pauses.
final class DemoService: BridgeService {
    private let state = DemoState()

    func status() async -> BridgeStatus {
        try? await Task.sleep(for: .milliseconds(300))
        let on = await state.wslOn
        return BridgeStatus(
            windows: .reachable,
            wsl: on ? .running : .stopped,
            windowsMemory: Memory(usedBytes: on ? 9_200_000_000 : 6_100_000_000, totalBytes: 34_115_350_528),
            wslMemory: on ? Memory(usedBytes: 3_330_000_000, totalBytes: 25_769_803_776) : nil,
            linuxReachable: on ? true : nil,
            elapsedSeconds: 0.3)
    }

    func agents() async -> AgentList {
        guard await state.wslOn else { return AgentList(agents: []) }
        return AgentList(agents: Self.sampleAgents)
    }

    func switchMode(to target: ModeTarget) -> AsyncStream<ModeEvent> {
        AsyncStream { continuation in
            let task = Task {
                let steps = ModeStep.plan(for: target)
                continuation.yield(.plan(steps))
                for step in steps {
                    continuation.yield(.step(step, .running))
                    if step == .stopAgents, case .game(let now) = target, !now {
                        continuation.yield(.output(step, "avisei 4 agente(s); esperando 20s…"))
                        try? await Task.sleep(for: .seconds(2))
                        continuation.yield(.output(step, "snapshot: 4 agente(s) em ~/.local/state/pc-agents/snapshot.json"))
                    }
                    if step == .restoreAgents {
                        for a in Self.sampleAgents {
                            try? await Task.sleep(for: .milliseconds(400))
                            continuation.yield(.output(step, "retomado: \(a.rexSession ?? "")/\(a.rexWindow ?? "")  ccd \(a.args) --resume \(a.claudeSessionID)"))
                        }
                    }
                    try? await Task.sleep(for: .milliseconds(700))
                    if Task.isCancelled { break }
                    let state: StepState = switch step {
                    case .waitLinux: .done("WSL ligado em 6 s")
                    case .shutdownWSL: .done("WSL desligado em 3 s")
                    case .connectRex: .done("Rex: host win conectado")
                    case .disconnectRex: .done("Rex: host win desconectado")
                    default: .done(nil)
                    }
                    continuation.yield(.step(step, state))
                }
                let on = target == .code
                await self.state.setWSL(on)
                continuation.yield(.finished(
                    ok: true,
                    message: on ? "Modo código: WSL ligado e agentes retomados" : "Modo jogo: WSL desligado · 26,6 GB livres de 31,8 GB"))
                continuation.finish()
            }
            continuation.onTermination = { _ in task.cancel() }
        }
    }

    func macAgents() async -> AgentList { AgentList(agents: Self.sampleMacAgents) }

    func openInRex(_ agent: Agent, on computer: Computer) async -> Bool { true }

    func history() async -> GameHistory {
        let now = Date()
        func ago(_ hours: Double) -> Date { now.addingTimeInterval(-hours * 3600) }
        func gm(_ i: Int, _ state: ReturnState) -> GameModeAgent {
            var a = Self.sampleAgents[i]
            a.runningSeconds = nil
            return GameModeAgent(agent: a, state: state)
        }
        let on = await state.wslOn
        var sessions = [
            GameModeSession(id: "3", startedAt: ago(21.5), endedAt: ago(14), agents: [gm(0, .returned), gm(1, .returned), gm(2, .returned), gm(3, .notSeen)]),
            GameModeSession(id: "2", startedAt: ago(46), endedAt: ago(40), agents: [gm(0, .returned), gm(1, .returned)]),
            GameModeSession(id: "1", startedAt: ago(70), endedAt: ago(69), agents: []),
        ]
        if !on {
            sessions.insert(GameModeSession(id: "4", startedAt: ago(0.01), endedAt: nil, agents: (0..<4).map { gm($0, .pending) }), at: 0)
        }
        return GameHistory(sessions: sessions, fromCache: !on)
    }

    static let sampleAgents: [Agent] = [
        Agent(pid: 2101, block: "block:a1", claudeSessionID: "7f3c…b1", cwd: "/home/dev/code/kiwinotes", args: "b1",
              source: "startup", runningSeconds: 42 * 60, rexSessionID: "session:kn", rexSession: "kiwinotes",
              rexWindowID: "window:kn1", rexWindow: "b1"),
        Agent(pid: 2188, block: "block:a2", claudeSessionID: "91aa…rv", cwd: "/home/dev/code/kiwinotes", args: "rev",
              source: "resume", runningSeconds: 18 * 60, rexSessionID: "session:kn", rexSession: "kiwinotes",
              rexWindowID: "window:kn2", rexWindow: "rev"),
        Agent(pid: 2290, block: "block:a3", claudeSessionID: "c02e…b1", cwd: "/home/dev/code/kiwi-channels", args: "b1",
              source: "startup", runningSeconds: 65 * 60, rexSessionID: "session:kc", rexSession: "kiwi-channels",
              rexWindowID: "window:kc1", rexWindow: "b1"),
        Agent(pid: 2302, block: "block:a4", claudeSessionID: "5d17…ex", cwd: "/home/dev/code/kiwi-channels", args: "exp",
              source: "startup", runningSeconds: 61 * 60, rexSessionID: "session:kc", rexSession: "kiwi-channels",
              rexWindowID: "window:kc2", rexWindow: "exp"),
    ]
}

extension DemoService {
    /// On the Mac the words after `ccd` and the Claude session aren't known: the tab name says the role.
    static let sampleMacAgents: [Agent] = [
        Agent(pid: 801, block: "block:m1", claudeSessionID: "", cwd: "/Users/dev/code/kiwibridge", args: "",
              runningSeconds: 3 * 3600 + 12 * 60, rexSessionID: "session:kb", rexSession: "Kiwi Bridge",
              rexWindowID: "window:kb1", rexWindow: "lead"),
        Agent(pid: 815, block: "block:m2", claudeSessionID: "", cwd: "/Users/dev/code/kiwibridge", args: "",
              runningSeconds: 47 * 60, rexSessionID: "session:kb", rexSession: "Kiwi Bridge",
              rexWindowID: "window:kb2", rexWindow: "rel"),
    ]
}

private actor DemoState {
    var wslOn = true
    func setWSL(_ on: Bool) { wslOn = on }
}
