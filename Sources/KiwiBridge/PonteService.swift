import BridgeCore
import Foundation

struct MacPlace: Sendable, Equatable {
    var state: MacHostState
    var capacity: MacCapacity
}

struct CrossingHandle: Sendable {
    let events: AsyncStream<CrossingEvent>
    let cancel: @Sendable () -> Void
}

struct ReturnHandle: Sendable {
    let events: AsyncStream<ReturnEvent>
    let cancel: @Sendable () -> Void
}

let ponteSleepGuard = SleepGuard()

private let liveEngine = CrossingEngine(
    ops: LiveCrossingOps(bridge: WindowsBridge(), launcher: MacLauncher()), sleepGuard: ponteSleepGuard)

extension WindowsBridge {
    func macPlace(agentPIDs: [Int]) async -> MacPlace {
        let state = MacHost.current()
        return MacPlace(
            state: state,
            capacity: MacCapacity.estimate(available: state.availableBytes, measured: MacHost.residentBytes(pids: agentPIDs)))
    }

    func resolveCrossing(_ agent: Agent, seat: ChannelSeat?) async -> Result<CrossingAgent, CrossingRefusal> {
        await LiveCrossingResolver(builder: CrossingAgentBuilder(windows: self)).resolve(agent, seat: seat)
    }

    var crossingRefusal: String? { LiveCrossingSwitch.refusal(demo: false) }

    func cross(_ agent: CrossingAgent) -> CrossingHandle {
        let (events, continuation) = AsyncStream.makeStream(of: CrossingEvent.self)
        if let refusal = crossingRefusal {
            continuation.yield(.returned(.refused(refusal, twin: false), undoProblems: []))
            continuation.finish()
            return CrossingHandle(events: events, cancel: {})
        }
        let task = Task {
            _ = await liveEngine.cross(agent) { continuation.yield($0) }
            continuation.finish()
        }
        return CrossingHandle(events: events, cancel: { task.cancel() })
    }

    func sendBack(_ sessionID: String) -> ReturnHandle {
        let (events, continuation) = AsyncStream.makeStream(of: ReturnEvent.self)
        if let refusal = crossingRefusal {
            continuation.yield(.stayed(.refused(refusal, twin: false), undoProblems: []))
            continuation.finish()
            return ReturnHandle(events: events, cancel: {})
        }
        let task = Task {
            _ = await liveEngine.sendBack(sessionID) { continuation.yield($0) }
            continuation.finish()
        }
        return ReturnHandle(events: events, cancel: { task.cancel() })
    }

    func arrivedCrossings() async -> [CrossingRecord] {
        CrossingStore().all().filter { $0.phase == .arrived }
    }

    func recoverCrossings() async -> [String] {
        await liveEngine.recover().flatMap { session, problems in problems.map { "Travessia \(session.prefix(8)): \($0)" } }.sorted()
    }
}

extension DemoService {
    private static func argument(_ name: String) -> String? {
        let args = CommandLine.arguments
        return args.firstIndex(of: name).flatMap { $0 + 1 < args.count ? args[$0 + 1] : nil }
    }

    func macPlace(agentPIDs: [Int]) async -> MacPlace {
        let fits = Self.argument("--demo-fits").flatMap(Int.init) ?? 3
        let here = await state.crossed.count
        return MacPlace(
            state: MacHostState(
                onPower: !CommandLine.arguments.contains("--demo-battery"), lidOpen: true,
                externalDisplay: CommandLine.arguments.contains("--demo-no-monitor") ? false : nil,
                memory: Memory(usedBytes: 9_500_000_000, totalBytes: 17_179_869_184), availableBytes: 8_500_000_000),
            capacity: MacCapacity.estimate(
                available: MacCapacity.reserve + UInt64(max(0, fits - here)) * MacCapacity.defaultPerAgent))
    }

    func resolveCrossing(_ agent: Agent, seat: ChannelSeat?) async -> Result<CrossingAgent, CrossingRefusal> {
        .success(
            CrossingAgent(
                handle: seat?.handle ?? agent.name, channelCode: "demo", roomId: "demo", windowsAlias: seat?.channel ?? "demo",
                macAlias: seat?.channel ?? "demo", sessionID: "demo-\(agent.pid)", pid: agent.pid, project: agent.project,
                macFolder: "/Users/dev/code/\(agent.project)", tab: agent.name))
    }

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
                    stopped = .failed(
                        step, "o repo no Mac tem mudanças sem commit em ~/code/\(agent.project); o código que vem do Windows precisa de um checkout limpo")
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

    var crossingRefusal: String? {
        CommandLine.arguments.contains("--demo-locked") ? LiveCrossingSwitch.offReason : nil
    }

    func sendBack(_ sessionID: String) -> ReturnHandle {
        let (events, continuation) = AsyncStream.makeStream(of: ReturnEvent.self)
        let state = state
        let task = Task {
            let n = await state.nextCrossing()
            let fails = n == 2 && CommandLine.arguments.contains("--demo-fail")
            var done: [ReturnStep] = []
            var stopped: CrossingError?
            for step in ReturnStep.allCases {
                continuation.yield(.step(step))
                try? await Task.sleep(for: .milliseconds(step == .startOnWindows ? 800 : 260))
                if Task.isCancelled { stopped = .cancelled; break }
                if fails, step == .sendCode {
                    stopped = .failedBack(step, "o branch no Windows tem commits que o do Mac não tem")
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
                continuation.yield(.stayed(stopped, undoProblems: []))
            } else if let record = await state.leave(sessionID) {
                continuation.yield(.back(record, warnings: []))
            } else {
                continuation.yield(.stayed(.refused("Esse agente não veio do Windows pela Ponte: não há o que devolver.", twin: false), undoProblems: []))
            }
            continuation.finish()
        }
        return ReturnHandle(events: events, cancel: { task.cancel() })
    }

    func recoverCrossings() async -> [String] { [] }
}
