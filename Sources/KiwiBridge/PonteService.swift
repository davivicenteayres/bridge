import BridgeCore
import Foundation

// What the Ponte needs from the two computers (T1037): how many agents fit here, what the engine
// needs to move each one, the crossing itself and who already came. Live, it is the engine of T960
// over `ssh win`; in the demo, a fake that plays the steps and touches nothing.

/// This Mac as a place for agents.
struct MacPlace: Sendable, Equatable {
    var state: MacHostState
    var capacity: MacCapacity
}

/// One crossing under way: what it says as it goes, and the way to call it off. Cancelling undoes
/// what was done; the events keep coming until the agent is back where it was.
struct CrossingHandle: Sendable {
    let events: AsyncStream<CrossingEvent>
    let cancel: @Sendable () -> Void
}

extension WindowsBridge {
    func macPlace(agentPIDs: [Int]) async -> MacPlace {
        let state = MacHost.current()
        return MacPlace(
            state: state,
            capacity: MacCapacity.estimate(available: state.availableBytes, measured: MacHost.residentBytes(pids: agentPIDs)))
    }

    /// The live resolver (T1068): reads the agent's channel on the Windows, the folder of the same repo
    /// here, the preset and the "nunca sai daqui" list. Reads only.
    func resolveCrossing(_ agent: Agent, seat: ChannelSeat?) async -> Result<CrossingAgent, CrossingRefusal> {
        await LiveCrossingResolver(builder: CrossingAgentBuilder(windows: self)).resolve(agent, seat: seat)
    }

    private var engine: CrossingEngine {
        CrossingEngine(ops: LiveCrossingOps(bridge: self, launcher: MacLauncher(rexPath: config.rexPath)))
    }

    func cross(_ agent: CrossingAgent) -> CrossingHandle {
        let (events, continuation) = AsyncStream.makeStream(of: CrossingEvent.self)
        let engine = engine
        let task = Task {
            _ = await engine.cross(agent) { continuation.yield($0) }
            continuation.finish()
        }
        return CrossingHandle(events: events, cancel: { task.cancel() })
    }

    func arrivedCrossings() async -> [CrossingRecord] {
        CrossingStore().all().filter { $0.phase == .arrived }
    }

    func recoverCrossings() async -> [String] {
        await engine.recover().flatMap { session, problems in problems.map { "Travessia \(session.prefix(8)): \($0)" } }.sorted()
    }
}

// MARK: - Demo

extension DemoService {
    private static func argument(_ name: String) -> String? {
        let args = CommandLine.arguments
        return args.firstIndex(of: name).flatMap { $0 + 1 < args.count ? args[$0 + 1] : nil }
    }

    /// `--demo-fits N`: how many agents the fake Mac takes (3, as in the design). `--demo-battery`: off the charger.
    func macPlace(agentPIDs: [Int]) async -> MacPlace {
        let fits = Self.argument("--demo-fits").flatMap(Int.init) ?? 3
        let here = await state.crossed.count
        return MacPlace(
            state: MacHostState(
                onPower: !CommandLine.arguments.contains("--demo-battery"), lidOpen: true,
                memory: Memory(usedBytes: 9_500_000_000, totalBytes: 17_179_869_184), availableBytes: 8_500_000_000),
            capacity: MacCapacity.estimate(
                available: MacCapacity.reserve + UInt64(max(0, fits - here)) * MacCapacity.defaultPerAgent))
    }

    func resolveCrossing(_ agent: Agent, seat: ChannelSeat?) async -> Result<CrossingAgent, CrossingRefusal> {
        .success(CrossingAgent(
            handle: seat?.handle ?? agent.name, channelCode: "demo", roomId: "demo", windowsAlias: seat?.channel ?? "demo",
            macAlias: seat?.channel ?? "demo", sessionID: "demo-\(agent.pid)", pid: agent.pid, project: agent.project,
            macFolder: "/Users/dev/code/\(agent.project)", tab: agent.name))
    }

    /// Plays a crossing step by step. `--demo-stall` stalls the third one in the middle (for
    /// the "atravessando" screenshot); `--demo-fail` makes the second one fail and come back.
    func cross(_ agent: CrossingAgent) -> CrossingHandle {
        let (events, continuation) = AsyncStream.makeStream(of: CrossingEvent.self)
        let state = state
        let task = Task {
            let n = await state.nextCrossing()
            let stalls = n == 3 && CommandLine.arguments.contains("--demo-stall")
            let fails = n == 2 && CommandLine.arguments.contains("--demo-fail")
            var done: [CrossingStep] = []
            var stopped: CrossingError?
            for step in CrossingStep.allCases {
                continuation.yield(.step(step))
                if stalls, step == .moveConversation {
                    while !Task.isCancelled { try? await Task.sleep(for: .milliseconds(200)) }
                }
                try? await Task.sleep(for: .milliseconds(step == .waitForSeat ? 900 : 260))
                if Task.isCancelled { stopped = .cancelled; break }
                if fails, step == .bringCode {
                    stopped = .failed(step, "o repo no Mac tem mudanças sem commit em ~/code/\(agent.project); o código que vem do Windows precisa de um checkout limpo")
                    break
                }
                done.append(step)
                continuation.yield(.stepDone(step))
            }
            if let stopped {
                for step in done.reversed() where step != .preflight {
                    continuation.yield(.undoing(step))
                    try? await Task.sleep(for: .milliseconds(180))
                }
                continuation.yield(.returned(stopped, undoProblems: []))
            } else {
                var record = CrossingRecord(agent: agent)
                record.phase = .arrived
                record.done = done
                record.arrivedAt = Date()
                record.macHandle = "rex:block:x\(agent.pid)"
                let here = Agent(
                    pid: agent.pid, block: "block:x\(agent.pid)", claudeSessionID: "", cwd: agent.macFolder, args: "",
                    runningSeconds: 0, rexSessionID: "session:x", rexSession: agent.project,
                    rexWindowID: "window:x\(agent.pid)", rexWindow: agent.tab)
                await state.arrive(record, here: here)
                continuation.yield(.arrived(record))
            }
            continuation.finish()
        }
        return CrossingHandle(events: events, cancel: { task.cancel() })
    }

    func arrivedCrossings() async -> [CrossingRecord] { await state.crossed.map(\.record) }

    func recoverCrossings() async -> [String] { [] }
}
