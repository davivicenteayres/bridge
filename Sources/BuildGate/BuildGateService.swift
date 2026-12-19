import BridgeCore
import BuildGateCore
import Foundation
import KiwiBridgeGate

public enum GateEvent: Sendable, Equatable {
    case received(channel: String, seq: Int, from: String, request: BuildRequest)
    case checked(channel: String, seq: Int, commit: SourceMirror.CommitInfo, argv: [String])
    case waitingForFinger(channel: String, seq: Int, reason: String)
    case started(channel: String, seq: Int)
    case building(channel: String, seq: Int, line: String)
    case finished(channel: String, seq: Int, outcome: BuildOutcome)
    case refused(channel: String, seq: Int, why: String)
}

public actor BuildGateService {
    public enum Decision: Sendable, Equatable {
        case ignored
        case refused(String)
        case built(passed: Bool)
    }

    let transport: any KiwiTransport
    let fetcher: any SourceFetching
    let executor: any BuildExecuting
    let allowlist: AgentAllowlist
    let authenticator: any Authenticator
    let loadCatalog: @Sendable () throws -> CommandCatalog
    let now: @Sendable () -> Date
    let builds: BuildApprovals?
    let onEvent: (@Sendable (GateEvent) -> Void)?

    public static let maxAge: TimeInterval = 30 * 60
    public static let fingerTimeout: Duration = .seconds(120)
    public static let logTailLines = 40

    public init(
        transport: any KiwiTransport,
        fetcher: any SourceFetching = SourceMirror(),
        executor: any BuildExecuting = SudoBuildExecutor(),
        allowlist: AgentAllowlist = AgentAllowlist(),
        authenticator: any Authenticator = LocalAuthenticator(),
        loadCatalog: @escaping @Sendable () throws -> CommandCatalog = { try CommandCatalog.load() },
        now: @escaping @Sendable () -> Date = { Date() },
        builds: BuildApprovals? = nil,
        onEvent: (@Sendable (GateEvent) -> Void)? = nil
    ) {
        self.transport = transport
        self.fetcher = fetcher
        self.executor = executor
        self.allowlist = allowlist
        self.authenticator = authenticator
        self.loadCatalog = loadCatalog
        self.now = now
        self.builds = builds
        self.onEvent = onEvent
    }

    @discardableResult
    public func handle(_ message: KiwiMessage, in channel: GateChannel) async -> Decision {
        guard message.kind == "msg", message.from != channel.handle, message.to == [channel.handle] else { return .ignored }

        let request: BuildRequest
        switch BuildRequest.parse(message.body ?? "") {
        case .notARequest:
            guard message.dm == true else { return .ignored }
            return await refuse(message, channel, "format", "Eu só entendo pedidos de build.\n\n\(BuildRequest.formatHelp)")
        case .invalid(let why):
            return await refuse(message, channel, "invalid", "Pedido inválido: \(why).\n\n\(BuildRequest.formatHelp)")
        case .request(let parsed):
            request = parsed
        }

        guard message.isVerified else {
            return await refuse(message, channel, "unverified", "A assinatura deste pedido não confere (trust: \(message.trust ?? "?")). Nada foi rodado.")
        }
        let age = now().timeIntervalSince(message.sentAt)
        guard age <= Self.maxAge, age > -300 else {
            return await refuse(message, channel, "expired", "Pedido vencido (mais de 30 min). Mande de novo se ainda precisar.")
        }
        let receivedAt = now()
        onEvent?(.received(channel: channel.alias, seq: message.seq, from: message.from, request: request))

        let catalog: CommandCatalog
        do { catalog = try loadCatalog() } catch {
            return await refuse(message, channel, "catalog", "O gate está sem uma lista de comandos válida no Mac: \(error). Avise o dono.")
        }
        let repo: CommandCatalog.Repo
        let argv: [String]
        switch catalog.lookup(repo: request.repo, command: request.command, channel: channel.alias) {
        case .found(let r, let a): (repo, argv) = (r, a)
        case .unknownRepo:
            return await refuse(message, channel, "unknownRepo", "O repo `\(request.repo)` não está na lista de builds do Mac.")
        case .wrongChannel:
            return await refuse(message, channel, "wrongChannel", "O repo `\(request.repo)` não aceita pedido deste canal.")
        case .unknownCommand(let available):
            let list = available.map { "`\($0)`" }.joined(separator: ", ")
            return await refuse(message, channel, "unknownCommand", "O comando `\(request.command)` não está na lista de `\(request.repo)`. Tem: \(list).")
        }

        let pk = message.pk ?? ""
        if !allowlist.isAllowed(channel: channel.alias, pk: pk) {
            let reason = "autorizar @\(Self.oneLine(message.from)) (chave \(message.keyPrefix)) a pedir builds pelo canal \(Self.oneLine(channel.alias))"
            onEvent?(.waitingForFinger(channel: channel.alias, seq: message.seq, reason: reason))
            let result = await authenticator.authenticate(reason: reason, policy: .biometricsOnly, timeout: Self.fingerTimeout)
            guard result == .approved else {
                return await refuse(
                    message, channel, "agentDenied", "Este agente não está autorizado a pedir builds (\(Self.denialText(result))). Nada foi rodado.")
            }
            do {
                try allowlist.add(.init(channel: channel.alias, handle: message.from, pk: pk, approvedAt: now()))
            } catch {
                return await refuse(message, channel, "allowlist", "Não consegui guardar a autorização: \(error.localizedDescription)")
            }
        }

        let info: SourceMirror.CommitInfo
        do { info = try await fetcher.fetch(repo: request.repo, source: repo.source, commit: request.commit) } catch {
            return await refuse(message, channel, error == .windowsUnreachable ? "gameMode" : "fetch", "Não rodei: \(error).")
        }

        onEvent?(.checked(channel: channel.alias, seq: message.seq, commit: info, argv: argv))
        let reason = Self.approvalText(request: request, from: message.from, channel: channel.alias, info: info, argv: argv)
        onEvent?(.waitingForFinger(channel: channel.alias, seq: message.seq, reason: reason))
        let pending = PendingBuild(
            id: UUID().uuidString, repo: request.repo, commit: request.commit, command: request.command, from: message.from,
            channel: channel.alias, task: request.task, until: now().addingTimeInterval(TimeInterval(Self.fingerTimeout.components.seconds)),
            run: Self.oneLine(argv.joined(separator: " "), max: 120), branch: request.branch.map { Self.oneLine($0, max: 120) },
            subject: Self.oneLine(info.subject, max: 120), asked: receivedAt)
        let authenticator = self.authenticator
        let windows: (@Sendable () async -> BuildApprovals.Answer?)?
        if let builds { windows = { await builds.answer(for: pending) } } else { windows = nil }
        let approval = await Self.approval(
            finger: { await authenticator.authenticate(reason: reason, policy: .biometricsOnly, timeout: Self.fingerTimeout) },
            windows: windows, timeout: Self.fingerTimeout)
        let approvedBy: String
        switch approval {
        case .finger(.approved): approvedBy = "no Mac"
        case .windows(.approved): approvedBy = "pelo Windows"
        case .finger(let denied):
            return await refuse(message, channel, "denied", "Negado no Mac (\(Self.denialText(denied))). Nada foi rodado.")
        case .windows(.denied):
            return await refuse(message, channel, "denied", "Negado pelo Windows. Nada foi rodado.")
        }

        _ = await transport.reply(
            channel, to: message.seq, text: "Aprovado \(approvedBy). Rodando `\(argv.joined(separator: " "))` em `\(Self.short(request.commit))`…")
        onEvent?(.started(channel: channel.alias, seq: message.seq))
        let seq = message.seq, alias = channel.alias, onEvent = self.onEvent
        let outcome = await executor.run(
            BuildJob(repo: request.repo, commit: request.commit, command: request.command), timeout: repo.timeout,
            onLine: { line in onEvent?(.building(channel: alias, seq: seq, line: line)) })
        onEvent?(.finished(channel: channel.alias, seq: message.seq, outcome: outcome))
        _ = await transport.reply(channel, to: message.seq, text: Self.resultText(request: request, argv: argv, outcome: outcome))
        return .built(passed: outcome.passed)
    }

    private func refuse(_ message: KiwiMessage, _ channel: GateChannel, _ code: String, _ text: String) async -> Decision {
        onEvent?(.refused(channel: channel.alias, seq: message.seq, why: code))
        _ = await transport.reply(channel, to: message.seq, text: text)
        return .refused(code)
    }

    static func approvalText(request: BuildRequest, from: String, channel: String, info: SourceMirror.CommitInfo, argv: [String]) -> String {
        var lines = ["rodar um build pedido por @\(oneLine(from)) no canal \(oneLine(channel)):", ""]
        var repoLine = "repo: \(request.repo)"
        if let branch = request.branch { repoLine += " · branch: \(branch)" }
        if let task = request.task { repoLine += " · task: \(task)" }
        lines.append(repoLine)
        lines.append("commit: \(short(info.sha)) \(oneLine(info.subject, max: 70))")
        lines.append("por \(oneLine(info.author, max: 40)), \(oneLine(info.date, max: 25))")
        lines.append("roda: \(oneLine(argv.joined(separator: " "), max: 120))")
        return lines.joined(separator: "\n")
    }

    static func resultText(request: BuildRequest, argv: [String], outcome: BuildOutcome) -> String {
        let verdict: String
        if outcome.passed {
            verdict = "✅ **passou**"
        } else if outcome.timedOut {
            verdict = "❌ **cortado por tempo**"
        } else if let runnerCode = BuildRunner.Code(rawValue: outcome.exitCode) {
            verdict = "❌ **não rodou** (\(runnerCodeText(runnerCode)))"
        } else {
            verdict = "❌ **falhou** (saída \(outcome.exitCode))"
        }
        let seconds = Int(outcome.duration.seconds.rounded())
        let header =
            "\(verdict) · `\(request.repo)` `\(argv.joined(separator: " "))` @ `\(short(request.commit))` · \(seconds / 60)m\(String(format: "%02d", seconds % 60))s"
        let tail = logTail(outcome.log)
        return tail.isEmpty ? header : "\(header)\n```\n\(tail)\n```"
    }

    public static func runnerCodeText(_ code: BuildRunner.Code) -> String {
        switch code {
        case .badJob: "pedido recusado pelo runner"
        case .badCatalog: "lista de comandos inválida no Mac"
        case .checkoutFailed: "checkout falhou"
        case .commandNotFound: "programa não encontrado"
        case .timedOut: "tempo esgotado"
        }
    }

    static func logTail(_ log: String, lines: Int = logTailLines, maxCharacters: Int = 3500) -> String {
        let kept = log.split(separator: "\n", omittingEmptySubsequences: false)
            .map { $0.replacingOccurrences(of: "```", with: "'''") }
            .suffix(lines)
        var text = kept.joined(separator: "\n").trimmingCharacters(in: .whitespacesAndNewlines)
        if text.count > maxCharacters { text = "…" + text.suffix(maxCharacters) }
        return text
    }

    static func denialText(_ result: AuthResult) -> String {
        switch result {
        case .approved: "aprovado"
        case .denied(let denial): denial.message
        }
    }

    static func oneLine(_ text: String, max: Int = 60) -> String {
        let clean = RequestText.sanitize(text).replacingOccurrences(of: "\n", with: " ")
        return clean.count > max ? String(clean.prefix(max)) + "…" : clean
    }

    static func short(_ sha: String) -> String { String(sha.prefix(10)) }
}
