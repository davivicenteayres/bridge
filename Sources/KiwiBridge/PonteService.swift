import BridgeCore
import Foundation

struct MacPlace: Sendable, Equatable {
    var state: MacHostState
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
    ops: NativeCrossingOps(bridge: BridgeConfig.live()), sleepGuard: ponteSleepGuard)

extension WindowsBridge {
    func macPlace() async -> MacPlace {
        MacPlace(state: MacHost.current())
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

    func recoverCrossings() async -> CrossingRecovery {
        let result = await liveEngine.recover()
        let stuck = await liveEngine.stuck()
        let ids = Set(stuck.map(\.agent.sessionID))
        let problems = result.filter { !ids.contains($0.key) }.flatMap { session, problems in
            problems.map { "Travessia \(session.prefix(8)): \($0)" }
        }
        let unread = [CrossingStore().unreadLine].compactMap(\.self)
        return CrossingRecovery(
            problems: problems.sorted() + unread, stuck: stuck.map { StuckCrossing(record: $0, problems: result[$0.agent.sessionID] ?? []) })
    }

    func stuckCrossings() async -> [CrossingRecord] { await liveEngine.stuck() }

    func leaveOnWindows(_ sessionID: String) async -> LeftOnWindows { await liveEngine.leaveOnWindows(sessionID) }

    var leftoversFolder: String { (CrossingEngine.defaultLeftovers.path as NSString).abbreviatingWithTildeInPath }
}

extension DemoService {
    private static func argument(_ name: String) -> String? {
        let args = CommandLine.arguments
        return args.firstIndex(of: name).flatMap { $0 + 1 < args.count ? args[$0 + 1] : nil }
    }

    func macPlace() async -> MacPlace {
        MacPlace(
            state: MacHostState(
                onPower: !CommandLine.arguments.contains("--demo-battery"), lidOpen: true,
                externalDisplay: CommandLine.arguments.contains("--demo-no-monitor") ? false : nil,
                memory: Memory(usedBytes: 9_500_000_000, totalBytes: 17_179_869_184), availableBytes: 8_500_000_000))
    }

    func resolveCrossing(_ agent: Agent, seat: ChannelSeat?) async -> Result<CrossingAgent, CrossingRefusal> {
        .success(
            CrossingAgent(
                handle: seat?.handle ?? agent.name,
                seat: seat.map { CrossingSeat(channelCode: "demo", roomId: "demo", windowsAlias: $0.channel, macAlias: $0.channel) },
                sessionID: "demo-\(agent.pid)", pid: agent.pid, project: agent.project,
                macFolder: "/Users/dev/code/\(agent.project)", tab: agent.name,
                filesStay: seat == nil && CommandLine.arguments.contains("--demo-default-folder")))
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
            for step in CrossingStep.steps(of: agent) {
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
                let shortID = String(agent.sessionID.prefix(8))
                record.macHandle = shortID
                let here = Agent(
                    pid: agent.pid, block: Agent.macSessionPrefix + shortID, claudeSessionID: agent.sessionID, cwd: agent.macFolder,
                    args: "", source: "claude --bg", runningSeconds: 0, sessionName: agent.tab)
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

    func recoverCrossings() async -> CrossingRecovery {
        let stuck = await stuckCrossings()
        return CrossingRecovery(
            problems: [],
            stuck: stuck.map {
                StuckCrossing(
                    record: $0,
                    problems: [
                        "Não desfiz nada: a conversa do \($0.agent.handle) mudou no Mac e no Windows depois da travessia, e desfazer perderia turnos de um dos lados."
                    ])
            })
    }

    func stuckCrossings() async -> [CrossingRecord] {
        guard CommandLine.arguments.contains("--demo-stuck"), await !state.leftStuck else { return [] }
        let agent = CrossingAgent(
            handle: "b2",
            seat: CrossingSeat(channelCode: "mc2-demo", roomId: "demo0room", windowsAlias: "kiwi-channels", macAlias: "kiwi-channels"),
            sessionID: "e2674301-0000-4000-8000-000000000000", pid: 2290, project: "kiwi-channels", macFolder: "/Users/dev/code/kiwi-channels",
            tab: "b2")
        var record = CrossingRecord(agent: agent, startedAt: Date(timeIntervalSinceNow: -600))
        record.done = [.preflight, .holdSeat, .stopAgent, .commitWork, .bringCode, .moveConversation, .moveKey, .moveCursor, .startOnMac]
        record.undone = [.startOnMac, .moveCursor, .moveKey]
        record.moved = [.conversation]
        return [record]
    }

    func leaveOnWindows(_ sessionID: String) async -> LeftOnWindows {
        try? await Task.sleep(for: .milliseconds(600))
        await state.leaveStuck()
        return LeftOnWindows(kept: "\(leftoversFolder)/\(sessionID)-1797300000.jsonl", problems: [])
    }

    var leftoversFolder: String { "~/Library/Application Support/KiwiBridge/sobras" }
}
