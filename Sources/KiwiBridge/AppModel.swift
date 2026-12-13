import AppKit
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
    /// What Kiwi Channels says of the agents of each computer. Nil without Channels there.
    private(set) var macSeats: ChannelSeats?
    private(set) var windowsSeats: ChannelSeats?
    private(set) var history: GameHistory?
    private(set) var isRefreshing = false
    /// The mode switch running now, or the last one (until dismissed).
    var modeRun: ModeRunState?
    /// Rex pane → preset id, for the agents the Bridge started on this Mac.
    private(set) var launched: [String: String] = [:]
    /// "Desligar tudo" or "Retomar" on this Mac, running now or the last one (until dismissed).
    var parkRun: ParkRunState?
    /// The agents parked on this Mac, and what went wrong reading them.
    private(set) var parked: [ParkedAgent] = []
    private(set) var parkedProblem: String?

    // The Ponte (see PonteModel.swift).
    /// This Mac as a place for agents. Nil until first read.
    var macPlace: MacPlace?
    /// What the engine needs to move each Windows agent (by `Agent.id`), or why it can't move.
    var crossingAgents: [String: Result<CrossingAgent, CrossingRefusal>] = [:]
    /// The agents that came from the Windows and run here now.
    var arrived: [CrossingRecord] = []
    /// The crossing running now, or the last one (until dismissed).
    var crossing: CrossingRun?
    /// The ids the person chose with "Trocar quem vem"; nil lets the plan choose.
    var picked: Set<String>?
    /// What was left for a person after the app undid crossings it had left halfway.
    var recoveryProblems: [String] = []
    var crossingCancel: (@Sendable () -> Void)?
    /// When the Windows agents were last asked what they need to move.
    var resolvedAt: Date?
    let sleepGuard = ponteSleepGuard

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
            // Once, before the first look: crossings the app left halfway are undone.
            if let self { self.recoveryProblems = await self.service.recoverCrossings() }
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
        case .code:
            async let seats = service.windowsSeats()
            agents = await service.agents()
            windowsSeats = await seats
        case .game:
            agents = AgentList(agents: [])  // the WSL is off: nobody runs
            windowsSeats = nil
        case .offline, .unknown:
            agents = nil  // can't tell
            windowsSeats = nil
        }
        await mac
        await refreshPonte()
    }

    private func refreshMacAgents() async {
        async let seats = service.macSeats()
        macAgents = await service.macAgents()
        macSeats = await seats
        launched = service.launchedPresets()
        switch service.parkedMac() {
        case .success(let list): (parked, parkedProblem) = (list, nil)
        case .failure(let error): (parked, parkedProblem) = ([], error.description)
        }
    }

    var isParking: Bool { parkRun?.isRunning == true }

    /// "Desligar tudo": the Mac's agents park at a safe point, and the Windows goes to game mode
    /// (the `win down` path) when it's in code mode. `now`: no warning, no waiting.
    func shutdownAll(now: Bool) {
        guard !isParking, !isSwitching else { return }
        if mode == .code { switchMode(to: .game(now: now)) }
        let mac = macAgents?.agents ?? []
        parkRun = ParkRunState(kind: .park(now: now))
        let stream = service.parkMac(mac, now: now)
        Task {
            for await event in stream { parkRun?.apply(event) }
            parkRun?.finish()
            await refreshMacAgents()
        }
    }

    /// "Retomar": the Mac's parked agents come back with `--resume`, and the Windows to code mode.
    func resumeAll() {
        guard !isParking, !isSwitching else { return }
        if mode == .game { switchMode(to: .code) }
        guard !parked.isEmpty else { return }
        var run = ParkRunState(kind: .resume)
        run.rows = parked.map {
            ParkRunState.Row(
                id: $0.claudeSessionID, tab: $0.tab ?? "agente", project: $0.rexSession ?? URL(fileURLWithPath: $0.folder).lastPathComponent, state: .working)
        }
        parkRun = run
        let presets = loadPresets().presets
        Task {
            let failures = await service.resumeMac(presets: presets)
            parkRun?.finishResume(failures: failures.mapValues(\.description))
            // claude takes a moment to show up in `pgrep`.
            await refreshMacAgents()
            try? await Task.sleep(for: .seconds(3))
            await refreshMacAgents()
        }
    }

    /// Who this agent is in Kiwi Channels, when Channels knows its process.
    func seat(of agent: Agent, on computer: Computer) -> ChannelSeat? {
        switch computer {
        case .mac: macSeats?.seat(of: agent)
        case .windows: windowsSeats?.seat(of: agent)
        }
    }

    /// Channels answered on some computer.
    var channelsConnected: Bool { macSeats != nil || windowsSeats != nil }

    /// Brings the Channels app to the front, where the question waits. The demo opens nothing.
    func openChannels() {
        guard !isDemo, let app = NSWorkspace.shared.urlForApplication(withBundleIdentifier: "com.kiwiinit.channels") else { return }
        NSWorkspace.shared.openApplication(at: app, configuration: NSWorkspace.OpenConfiguration())
    }

    /// The presets "+ Agente" offers, and what went wrong reading them.
    func loadPresets() -> (presets: [Preset], problem: String?) {
        switch service.presets() {
        case .success(let all): (all, nil)
        case .failure(let error): (Preset.builtIns, error.description)
        }
    }

    /// The preset an agent on this Mac came from, when the Bridge started it.
    func preset(of agent: Agent, on computer: Computer, among presets: [Preset]) -> Preset? {
        guard computer == .mac, let id = launched[agent.block] else { return nil }
        return presets.first { $0.id == id }
    }

    /// Starts an agent on this Mac. Nil when it started, else what went wrong.
    func startMacAgent(_ launch: MacAgentLaunch) async -> String? {
        switch await service.startMacAgent(launch) {
        case .failure(let failure):
            return failure.description
        case .success(let done):
            if case .rex(_, _, let block?) = done.place {
                let alive = Set((macAgents?.agents ?? []).map(\.block))
                service.recordLaunch(block: block, presetID: launch.preset.id, alive: alive)
            }
            // claude takes a moment to show up in `pgrep`.
            Task {
                await refreshMacAgents()
                try? await Task.sleep(for: .seconds(3))
                await refreshMacAgents()
            }
            return nil
        }
    }

    func switchMode(to target: ModeTarget) {
        guard !isSwitching else { return }
        Task { await runSwitch(to: target) }
    }

    /// The mode switch, waited for. True when it ended well.
    @discardableResult
    func runSwitch(to target: ModeTarget) async -> Bool {
        guard !isSwitching else { return false }
        modeRun = ModeRunState(target: target)
        for await event in service.switchMode(to: target) {
            modeRun?.apply(event)
        }
        await refresh()
        await refreshHistory()
        return modeRun?.result?.ok == true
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
