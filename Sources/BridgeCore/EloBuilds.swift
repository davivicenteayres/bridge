import Foundation
import Synchronization

public struct PendingBuild: Sendable, Equatable {
    public var id: String
    public var repo: String
    public var commit: String
    public var command: String
    public var from: String
    public var channel: String
    public var task: String?
    public var until: Date
    public var run: String?
    public var branch: String?
    public var subject: String?
    public var asked: Date?

    public init(
        id: String, repo: String, commit: String, command: String, from: String, channel: String, task: String?, until: Date,
        run: String? = nil, branch: String? = nil, subject: String? = nil, asked: Date? = nil
    ) {
        self.id = id
        self.repo = repo
        self.commit = commit
        self.command = command
        self.from = from
        self.channel = channel
        self.task = task
        self.until = until
        self.run = run
        self.branch = branch
        self.subject = subject
        self.asked = asked
    }
}

public final class BuildApprovals: Sendable {
    public enum Answer: Sendable, Equatable {
        case approved
        case denied
    }

    private struct Waiting {
        var build: PendingBuild
        var waiter: CheckedContinuation<Answer?, Never>?
        var early: Answer?
    }

    private let state = Mutex<[String: Waiting]>([:])
    private let open = Mutex(false)

    public init() {}

    public var serving: Bool { open.withLock { $0 } }

    public func serve(_ on: Bool) { open.withLock { $0 = on } }

    public var pending: [PendingBuild] {
        state.withLock { $0.values.filter { $0.early == nil }.map(\.build).sorted { $0.until < $1.until } }
    }

    public func build(_ id: String) -> PendingBuild? {
        state.withLock { $0[id].flatMap { $0.early == nil ? $0.build : nil } }
    }

    public func answer(for build: PendingBuild) async -> Answer? {
        state.withLock { $0[build.id] = Waiting(build: build) }
        return await withTaskCancellationHandler {
            await withCheckedContinuation { (waiter: CheckedContinuation<Answer?, Never>) in
                let ready: Answer?? = state.withLock { waiting in
                    guard var entry = waiting[build.id] else { return .some(nil) }
                    if let early = entry.early {
                        waiting[build.id] = nil
                        return .some(early)
                    }
                    entry.waiter = waiter
                    waiting[build.id] = entry
                    return .none
                }
                if case .some(let answer) = ready { waiter.resume(returning: answer) }
            }
        } onCancel: {
            state.withLock { $0.removeValue(forKey: build.id)?.waiter }?.resume(returning: nil)
        }
    }

    public func answer(_ id: String, _ answer: Answer) -> Bool {
        let (taken, waiter): (Bool, CheckedContinuation<Answer?, Never>?) = state.withLock { waiting in
            guard var entry = waiting[id], entry.early == nil else { return (false, nil) }
            guard let waiter = entry.waiter else {
                entry.early = answer
                waiting[id] = entry
                return (true, nil)
            }
            waiting[id] = nil
            return (true, waiter)
        }
        waiter?.resume(returning: answer)
        return taken
    }
}

extension EloOut {
    struct Build: Encodable {
        var request: String
        var repo: String
        var commit: String
        var command: String
        var from: String
        var channel: String
        var task: String?
        var until: Date
        var run: String?
        var branch: String?
        var subject: String?
        var asked: Date?

        init(_ build: PendingBuild) {
            request = build.id
            repo = build.repo
            commit = build.commit
            command = build.command
            from = build.from
            channel = build.channel
            task = build.task
            until = build.until
            run = build.run
            branch = build.branch
            subject = build.subject
            asked = build.asked
        }
    }

    struct Builds: Encodable {
        var builds: [Build]
    }

    struct BuildAnswered: Encodable {
        var done: [String]
    }
}

extension Elo.Failure {
    static let buildGone = Elo.Failure(.notFound, "Esse pedido de build não está mais esperando: foi respondido no Mac ou passou do prazo.")
}

extension EloConversation {
    static let buildsServed: [Elo.Action] = [.buildPending, .buildApprove, .buildDeny]

    static func short(_ commit: String) -> String { String(commit.prefix(10)) }

    func buildsCheck(_ command: Elo.Command) -> Result<Elo.Checked, Elo.Failure> {
        let id: String
        let verb: String
        switch command {
        case .buildApprove(let request): (id, verb) = (request, "Aprovar")
        case .buildDeny(let request): (id, verb) = (request, "Negar")
        default: return .failure(.notServed)
        }
        guard let builds else { return .failure(.notServed) }
        guard let build = builds.build(id) else { return .failure(.buildGone) }
        let asked = "Pedido por @\(build.from) no canal \(build.channel)" + (build.task.map { " (\($0))" } ?? "")
        return .success(
            Elo.Checked(
                summary: ["\(verb) o build de \(build.repo) no Mac: \(build.command) em \(Self.short(build.commit))", asked],
                signed: [Elo.Line("repo", build.repo), Elo.Line("commit", build.commit), Elo.Line("command", build.command)]))
    }

    func buildsAnswer(_ id: String, _ command: Elo.Command) -> String {
        guard let builds else { return EloOut.failure(id, .notServed) }
        switch command {
        case .buildPending:
            return EloOut.ok(id, EloOut.Builds(builds: builds.pending.map(EloOut.Build.init)))
        case .buildApprove(let request):
            guard builds.answer(request, .approved) else { return EloOut.failure(id, .buildGone) }
            return EloOut.ok(id, EloOut.BuildAnswered(done: ["Aprovado pelo Windows: o build roda no Mac, e o resultado sai no canal."]))
        case .buildDeny(let request):
            guard builds.answer(request, .denied) else { return EloOut.failure(id, .buildGone) }
            return EloOut.ok(id, EloOut.BuildAnswered(done: ["Negado pelo Windows: nada roda no Mac."]))
        default:
            return EloOut.failure(id, .notServed)
        }
    }
}
