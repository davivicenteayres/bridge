import Foundation

/// The mode to switch to: the same as `win up` (code) and `win down [--now]` (game).
public enum ModeTarget: Sendable, Equatable {
    case code
    /// `now` skips the 20 s the agents get to save their work.
    case game(now: Bool)
}

/// One step of a mode switch, in the order the `win` function runs them.
public enum ModeStep: String, Sendable, Codable, CaseIterable {
    case reachWindows
    case startWSL
    case waitLinux
    case connectRex
    case restoreAgents
    case stopAgents
    case shutdownWSL
    case disconnectRex

    /// What the screen shows next to the step.
    public var title: String {
        switch self {
        case .reachWindows: "Alcançar o Windows"
        case .startWSL: "Ligar o lado dos agentes"
        case .waitLinux: "Esperar ele responder"
        case .connectRex: "Conectar o Windows no Rex"
        case .restoreAgents: "Retomar os agentes"
        case .stopAgents: "Avisar os agentes e salvar"
        case .shutdownWSL: "Liberar a memória do Windows"
        case .disconnectRex: "Desconectar o Windows do Rex"
        }
    }

    public static func plan(for target: ModeTarget) -> [ModeStep] {
        switch target {
        case .code: [.reachWindows, .startWSL, .waitLinux, .connectRex, .restoreAgents]
        case .game: [.reachWindows, .stopAgents, .shutdownWSL, .disconnectRex]
        }
    }
}

public enum StepState: Sendable, Equatable {
    case running
    case done(String?)
    /// Didn't need to run, with why.
    case skipped(String)
    /// Went wrong, but the switch goes on (the `win` function does the same).
    case warning(String)
    /// Went wrong and the switch stopped here.
    case failed(String)
}

public enum ModeEvent: Sendable, Equatable {
    /// First event: every step that may run, in order.
    case plan([ModeStep])
    case step(ModeStep, StepState)
    /// A line printed by the command behind the step (pc-agents talks while it works).
    case output(ModeStep, String)
    /// Last event.
    case finished(ok: Bool, message: String)
}

extension WindowsBridge {
    /// Switches the mode and tells how it goes, step by step. Dropping the stream cancels the switch
    /// and kills the command running at that moment.
    public func switchMode(to target: ModeTarget) -> AsyncStream<ModeEvent> {
        AsyncStream { continuation in
            let task = Task {
                let run = ModeRun(bridge: self, emit: { continuation.yield($0) })
                continuation.yield(.plan(ModeStep.plan(for: target)))
                let (ok, message) =
                    switch target {
                    case .code: await run.toCode()
                    case .game(let now): await run.toGame(now: now)
                    }
                continuation.yield(.finished(ok: ok, message: message))
                continuation.finish()
            }
            continuation.onTermination = { _ in task.cancel() }
        }
    }
}

/// One mode switch in progress.
struct ModeRun: Sendable {
    let bridge: WindowsBridge
    let emit: @Sendable (ModeEvent) -> Void
    var config: BridgeConfig { bridge.config }

    func toCode() async -> (Bool, String) {
        guard await reachWindows() else { return (false, "Não alcancei o Windows") }

        emit(.step(.startWSL, .running))
        let clock = ContinuousClock()
        let start = clock.now
        // Like `win up`: the exit code doesn't matter, what counts is the Linux answering next.
        _ = await bridge.ssh(config.windowsHost, "wsl -d \(config.distro) -- true", timeout: config.wslStartTimeout)
        emit(.step(.startWSL, .done(nil)))

        emit(.step(.waitLinux, .running))
        guard await waitForLinux() else {
            let message = "O lado dos agentes ligou, mas não respondeu (ssh win, porta 2222)"
            emit(.step(.waitLinux, .failed(message)))
            return (false, message)
        }
        let seconds = Int((clock.now - start).seconds.rounded())
        emit(.step(.waitLinux, .done("respondeu em \(seconds) s")))

        await rexHost(connect: true)

        emit(.step(.restoreAgents, .running))
        let restore = await bridge.ssh(
            config.linuxHost, "\(config.pcAgentsPath) restore",
            timeout: config.agentsTimeout, onLine: { emit(.output(.restoreAgents, $0)) })
        if Task.isCancelled { return (false, "Cancelado") }
        guard restore.succeeded else {
            let message = Self.failure("pc-agents restore", restore)
            emit(.step(.restoreAgents, .failed(message)))
            return (false, message)
        }
        emit(.step(.restoreAgents, .done(nil)))
        return (true, "O Windows voltou ao trabalho: agentes retomados")
    }

    func toGame(now: Bool) async -> (Bool, String) {
        guard await reachWindows() else { return (false, "Não alcancei o Windows") }

        let status = await bridge.status()
        if status.wsl == .running {
            emit(.step(.stopAgents, .running))
            let down = await bridge.ssh(
                config.linuxHost, "\(config.pcAgentsPath) down\(now ? " --now" : "")",
                timeout: config.agentsTimeout, onLine: { emit(.output(.stopAgents, $0)) })
            if Task.isCancelled { return (false, "Cancelado") }
            // Like `win down`: even if pc-agents failed, the WSL still goes down, so the RAM frees up.
            emit(.step(.stopAgents, down.succeeded ? .done(nil) : .warning(Self.failure("pc-agents down", down))))

            // The snapshot pc-agents just wrote can only be read while the WSL is on: copy the history
            // to the Mac now, so the game mode screen can show it (T355).
            if let store = config.historyStore {
                _ = await bridge.gameHistory(store: store, snapshotIsCurrent: true)
            }

            emit(.step(.shutdownWSL, .running))
            let clock = ContinuousClock()
            let start = clock.now
            let shutdown = await bridge.ssh(config.windowsHost, "wsl --shutdown", timeout: config.wslStartTimeout)
            if Task.isCancelled { return (false, "Cancelado") }
            guard shutdown.succeeded else {
                let message = Self.failure("wsl --shutdown", shutdown)
                emit(.step(.shutdownWSL, .failed(message)))
                return (false, message)
            }
            let seconds = Int((clock.now - start).seconds.rounded())
            emit(.step(.shutdownWSL, .done("memória livre em \(seconds) s")))
        } else {
            let why = status.wsl == .stopped ? "O Windows já estava livre" : "Não consegui ver se o Windows está livre ou trabalhando"
            emit(.step(.stopAgents, .skipped(why)))
            emit(.step(.shutdownWSL, .skipped(why)))
            if status.wsl == .unknown { return (false, why) }
        }

        await rexHost(connect: false)

        let after = await bridge.status()
        var message = "O Windows está livre"
        if let m = after.windowsMemory { message += " · \(Self.gb(m.freeBytes)) livres de \(Self.gb(m.totalBytes))" }
        return (true, message)
    }

    // MARK: - Steps

    func reachWindows() async -> Bool {
        emit(.step(.reachWindows, .running))
        let result = await bridge.ssh(config.windowsHost, "exit")
        if result.succeeded {
            emit(.step(.reachWindows, .done(nil)))
            return true
        }
        emit(.step(.reachWindows, .failed("Não alcancei o Windows. Ele está ligado e na mesma rede de casa?")))
        return false
    }

    /// Tries `ssh win true` until it answers or the time runs out.
    func waitForLinux() async -> Bool {
        let clock = ContinuousClock()
        let deadline = clock.now + config.linuxWaitTimeout
        while clock.now < deadline, !Task.isCancelled {
            if await bridge.ssh(config.linuxHost, "true", timeout: .seconds(5)).succeeded { return true }
            try? await Task.sleep(for: .seconds(1))
        }
        return false
    }

    /// Connects or disconnects the host `win` in every Rex app on this Mac. Failing only warns,
    /// like in `win`: the Rex Remote Control may be off.
    func rexHost(connect: Bool) async {
        let step: ModeStep = connect ? .connectRex : .disconnectRex
        emit(.step(step, .running))
        guard let rex = config.rexPath else {
            emit(.step(step, .warning("Não achei o comando rex neste Mac")))
            return
        }
        let list = await bridge.runner.run(rex, ["client", "ls", "--json"], timeout: .seconds(5))
        var ok = false
        for client in Self.rexAppClients(list.stdout) {
            let action = connect ? "client.host.connect" : "client.host.disconnect"
            let result = await bridge.runner.run(rex, ["-C", client, "do", action, "host=win"], timeout: .seconds(10))
            ok = ok || result.succeeded
        }
        if ok {
            emit(.step(step, .done(connect ? "Rex: Windows conectado" : "Rex: Windows desconectado")))
        } else {
            let verb = connect ? "conectar" : "desconectar"
            emit(.step(step, .warning("Rex: não consegui \(verb) o Windows (o Remote Control do Rex está ligado?)")))
        }
    }

    // MARK: - Helpers

    /// Client ids of the Rex apps, from `rex client ls --json` (the `select(.info.kind=="app")` of `win`).
    static func rexAppClients(_ json: String) -> [String] {
        struct Info: Decodable { let kind: String? }
        struct Client: Decodable {
            let clientID: String?
            let info: Lenient<Info>?
            enum CodingKeys: String, CodingKey {
                case clientID = "client_id"
                case info
            }
        }
        struct Root: Decodable { let clients: [Lenient<Client>] }
        guard let root = JSONDecoder.lenient(Root.self, from: Data(json.utf8)) else { return [] }
        return root.clients.values().compactMap { $0.info?.value?.kind == "app" ? $0.clientID : nil }
    }

    static func failure(_ what: String, _ result: CommandResult) -> String {
        if result.timedOut { return "\(what) passou do tempo" }
        var message = "\(what) saiu com erro \(result.exitCode)"
        if let detail = WindowsBridge.firstLine(result.stderr) { message += ": \(detail)" }
        return message
    }

    /// `20,1 GB`: the screen is in Portuguese.
    static func gb(_ bytes: UInt64) -> String {
        String(format: "%.1f GB", Double(bytes) / 1_073_741_824).replacingOccurrences(of: ".", with: ",")
    }
}
