import BridgeCore
import Foundation
import Observation

/// Everything the screens show, refreshed in the background.
@MainActor @Observable
final class AppModel {
    let service: any BridgeService
    let isDemo: Bool

    private(set) var status: BridgeStatus?
    /// The agents on the Windows. Nil when it can't tell (the Windows doesn't answer).
    private(set) var agents: AgentList?
    /// The agents on this Mac.
    private(set) var macAgents: AgentList?
    private(set) var history: GameHistory?
    private(set) var isRefreshing = false
    /// The mode switch running now, or the last one (until dismissed).
    var modeRun: ModeRunState?

    private var pollTask: Task<Void, Never>?

    init(demo: Bool) {
        isDemo = demo
        service = demo ? DemoService() : WindowsBridge()
    }

    var mode: BridgeStatus.Mode? { status?.mode }
    var isSwitching: Bool { modeRun?.isRunning == true }

    /// Looks at the Windows now and then every `interval`, while the app runs.
    func startPolling(every interval: Duration = .seconds(10)) {
        guard pollTask == nil else { return }
        pollTask = Task { [weak self] in
            while !Task.isCancelled {
                await self?.refresh()
                try? await Task.sleep(for: interval)
            }
        }
    }

    /// The game mode history: read on launch, after each switch and when its screen opens.
    func refreshHistory() async {
        history = await service.history()
    }

    func refresh() async {
        if history == nil { Task { await refreshHistory() } }
        guard !isRefreshing else { return }
        isRefreshing = true
        defer { isRefreshing = false }
        // The Mac's agents don't wait for the Windows, which can take seconds to say it's away.
        async let mac: Void = refreshMacAgents()
        // Status first, so the mode shows in about a second; the agents (slower) come after.
        let status = await service.status()
        self.status = status
        switch status.mode {
        case .code: agents = await service.agents()
        case .game: agents = AgentList(agents: [])  // the WSL is off: nobody runs
        case .offline, .unknown: agents = nil         // can't tell
        }
        await mac
    }

    private func refreshMacAgents() async {
        macAgents = await service.macAgents()
    }

    func switchMode(to target: ModeTarget) {
        guard !isSwitching else { return }
        modeRun = ModeRunState(target: target)
        let stream = service.switchMode(to: target)
        Task {
            for await event in stream {
                modeRun?.apply(event)
            }
            await refresh()
            await refreshHistory()
        }
    }

    func openInRex(_ agent: Agent, on computer: Computer) {
        Task { _ = await service.openInRex(agent, on: computer) }
    }
}

/// A mode switch as the screen shows it: each step with its state and the lines it printed.
struct ModeRunState: Equatable {
    let target: ModeTarget
    var steps: [ModeStep] = []
    var states: [ModeStep: StepState] = [:]
    var output: [ModeStep: [String]] = [:]
    var result: (ok: Bool, message: String)?
    /// When each step started running, and how long it took once it ended.
    var startedAt: [ModeStep: Date] = [:]
    var durations: [ModeStep: TimeInterval] = [:]
    let began = Date()
    var finishedAt: Date?

    init(target: ModeTarget) {
        self.target = target
        steps = ModeStep.plan(for: target)
    }

    var isRunning: Bool { result == nil }

    /// Warnings stay visible after the switch ends (e.g. pc-agents down failed but the WSL went down anyway).
    var warnings: [String] {
        steps.compactMap { if case .warning(let w)? = states[$0] { w } else { nil } }
    }

    mutating func apply(_ event: ModeEvent) {
        switch event {
        case .plan(let s): steps = s
        case .step(let step, let state):
            states[step] = state
            if state == .running {
                startedAt[step] = Date()
            } else if let start = startedAt[step] {
                durations[step] = Date().timeIntervalSince(start)
            }
        case .output(let step, let line): output[step, default: []].append(line)
        case .finished(let ok, let message):
            result = (ok, message)
            finishedAt = Date()
        }
    }

    static func == (a: Self, b: Self) -> Bool {
        a.target == b.target && a.steps == b.steps && a.states == b.states && a.output == b.output
            && a.result?.ok == b.result?.ok && a.result?.message == b.result?.message
    }
}
