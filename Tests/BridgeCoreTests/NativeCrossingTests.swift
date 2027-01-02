import Foundation
import Synchronization
import Testing

@testable import BridgeCore

let nativeFolder = "C:\\Users\\dev\\code\\side-project"
let nativeConversation = ".claude/projects/C--Users-dev-code-side-project/\(crossingAgent.sessionID).jsonl"

func gitEnv(_ args: [String]) -> [String] {
    [
        "GIT_CONFIG_GLOBAL=/dev/null", "GIT_CONFIG_NOSYSTEM=1", "GIT_AUTHOR_NAME=dev", "GIT_AUTHOR_EMAIL=dev@example.invalid",
        "GIT_COMMITTER_NAME=dev", "GIT_COMMITTER_EMAIL=dev@example.invalid", "/usr/bin/git",
    ] + args
}

struct CutAfterCommit: Sendable {
    var isArmed = false
    var lost = 0

    func through(
        _ arguments: [String], _ save: (CutAfterCommit) -> Void, _ run: () async -> CommandResult
    ) async -> CommandResult {
        let gone = CommandResult(exitCode: 255, stderr: "Connection closed")
        if lost > 0 {
            save(CutAfterCommit(lost: lost - 1))
            return gone
        }
        let answer = await run()
        guard isArmed, arguments.contains("commit") else { return answer }
        save(CutAfterCommit(lost: 1))
        return gone
    }
}

final class FakeNativeWindows: NativeWindows {
    struct State {
        var log: [String] = []
        var session: BackgroundSession
        var running: Set<Int> = [4242]
        var ignoresStop = false
        var failsRemove: Set<String> = []
        var excluded: [String] = []
        var failsResume = false
        var copiesOnResume = false
        var copyWontStop = false
        var watched: String?
        var resumedWith: [String] = []
        var refusesToLeave = false
        var isDead = false
        var pulse: (@Sendable (String) -> Bool)?
        var meanwhile: (@Sendable () async -> Void)?
        var onStop: (@Sendable () async -> Void)?
        var cut = CutAfterCommit()
        var neighbour: FakeNativeWindows?
    }

    let disk: String
    let repo: String
    let state: Mutex<State>

    init(disk: String, repo: String, session: BackgroundSession) {
        self.disk = disk
        self.repo = repo
        state = Mutex(State(session: session))
    }

    static func state(_ options: [String], worktree: String? = nil) throws -> Data {
        struct Saved: Encodable {
            var respawnFlags: [String]
            var worktreePath: String?
        }
        return try JSONEncoder().encode(Saved(respawnFlags: options, worktreePath: worktree))
    }

    var log: [String] { state.withLock { $0.log } }
    func note(_ line: String) { state.withLock { $0.log.append(line) } }
    func path(_ relative: String) -> String { "\(disk)/\(relative)" }

    var isDead: Bool { state.withLock { $0.isDead } }
    func goes(_ step: String) -> Bool { !isDead && state.withLock { $0.pulse }?("windows \(step)") ?? true }
    var isAwake: Bool { FileManager.default.fileExists(atPath: jobFolder) && state.withLock { $0.session.isAlive } }

    func giveOldSeatBack(_ seat: ParkedSeat, sessionID: String, in folder: String) async -> SessionError? {
        note("seat \(seat.channel) \(seat.handle) \(seat.token ?? "")")
        return nil
    }

    private var saved: Data? { FileManager.default.contents(atPath: "\(jobFolder)/state.json") }

    func keptOptions(_ session: BackgroundSession) async -> [String]? {
        guard goes("options"), let saved else { return nil }
        return KeptOptions.read(saved, cwd: session.cwd, instructions: [], on: .windows)
    }

    func worksInWorktree(_ session: BackgroundSession) async -> Bool {
        KeptOptions.hasWorktree(saved.map(KeptOptions.State.saved) ?? .missing, cwd: session.cwd)
    }

    func takeOff(_ session: BackgroundSession) async -> SessionError? {
        guard goes("rm") else { return .failed("o Windows não respondeu") }
        if await worksInWorktree(session) { return .failed(BackgroundSessions.inWorktree) }
        note("rm \(session.shortID ?? "")")
        guard !state.withLock({ $0.refusesToLeave }) else { return .failed("recusado") }
        try? FileManager.default.removeItem(atPath: jobFolder)
        state.withLock {
            $0.session.pid = nil
            $0.running = []
        }
        return nil
    }

    func realGit(_ arguments: [String]) async -> CommandResult {
        await LimitedRunner().run("/usr/bin/env", gitEnv(["-C", repo] + arguments), timeout: .seconds(30))
    }

    func git(_ arguments: [String], in folder: String) async -> CommandResult {
        guard !isDead else { return CommandResult(exitCode: 255, stderr: "a Bridge fechou") }
        guard folder == nativeFolder else { return CommandResult(exitCode: WindowsCommands.folderMissing) }
        if ["commit", "reset", "update-ref"].contains(where: arguments.contains) {
            note("git " + (arguments.first { !$0.hasPrefix("-") && !$0.contains("=") } ?? ""))
        }
        return await state.withLock { $0.cut }.through(arguments, { cut in state.withLock { $0.cut = cut } }) { await realGit(arguments) }
    }

    func bundle(folder: String, branch: String, haves: [String], to path: String) async -> CommandResult {
        guard !isDead else { return CommandResult(exitCode: 255, stderr: "a Bridge fechou") }
        note("bundle")
        var not: [String] = []
        for have in haves where await realGit(["cat-file", "-e", "\(have)^{commit}"]).succeeded { not.append("^\(have)") }
        state.withLock { $0.excluded = not }
        let tip = await realGit(["rev-parse", "refs/heads/\(branch)"])
        try? FileManager.default.createDirectory(atPath: (self.path(path) as NSString).deletingLastPathComponent, withIntermediateDirectories: true)
        let made = await realGit(["bundle", "create", self.path(path), "refs/heads/\(branch)"] + not)
        guard made.succeeded else { return CommandResult(exitCode: WindowsCommands.bundleFailed, stderr: made.stderr) }
        return CommandResult(exitCode: 0, stdout: "tip=\(tip.stdout.trimmingCharacters(in: .whitespacesAndNewlines))\nexcluded=\(not.count)\n")
    }

    func fetchBundle(folder: String, bundle path: String, branch: String, into ref: String) async -> CommandResult {
        guard !isDead else { return CommandResult(exitCode: 255, stderr: "a Bridge fechou") }
        note("fetch")
        guard folder == nativeFolder else { return CommandResult(exitCode: WindowsCommands.folderMissing) }
        let r = await realGit(["-c", "transfer.fsckObjects=true", "fetch", "--quiet", "--no-tags", self.path(path), "+refs/heads/\(branch):\(ref)"])
        return r.succeeded ? r : CommandResult(exitCode: WindowsCommands.bundleFailed, stderr: r.stderr)
    }

    var jobFolder: String { path(".claude/jobs/7f3c2a10") }

    func remote(_ relative: String) -> WindowsFiles.RemoteFile? {
        guard let data = FileManager.default.contents(atPath: path(relative)), let sha = WindowsFiles.sha256(ofFile: path(relative)) else { return nil }
        return WindowsFiles.RemoteFile(sha256: sha, size: data.count)
    }

    func info(_ path: String) async -> Result<WindowsFiles.RemoteFile?, WindowsFiles.Problem> {
        isDead ? .failure(.failed("a Bridge fechou")) : .success(remote(path))
    }

    func download(_ path: String, to local: String, replace: Bool) async -> Result<WindowsFiles.RemoteFile?, WindowsFiles.Problem> {
        guard !isDead else { return .failure(.failed("a Bridge fechou")) }
        note("download \(path)")
        guard let file = remote(path) else { return .success(nil) }
        let fm = FileManager.default
        if fm.fileExists(atPath: local) {
            guard replace else { return .failure(.exists(local)) }
            try? fm.removeItem(atPath: local)
        }
        try? fm.createDirectory(atPath: (local as NSString).deletingLastPathComponent, withIntermediateDirectories: true)
        do { try fm.copyItem(atPath: self.path(path), toPath: local) } catch { return .failure(.failed("cópia")) }
        return .success(file)
    }

    func upload(_ local: String, to path: String, replace: Bool) async -> WindowsFiles.Problem? {
        guard !isDead else { return .failed("a Bridge fechou") }
        note("upload \(path)")
        let fm = FileManager.default
        if fm.fileExists(atPath: self.path(path)) {
            guard replace else { return .exists(path) }
            try? fm.removeItem(atPath: self.path(path))
        }
        try? fm.createDirectory(atPath: (self.path(path) as NSString).deletingLastPathComponent, withIntermediateDirectories: true)
        do { try fm.copyItem(atPath: local, toPath: self.path(path)) } catch { return .failed("cópia") }
        return nil
    }

    func remove(_ path: String) async -> WindowsFiles.Problem? {
        guard !isDead else { return .failed("a Bridge fechou") }
        note("remove \(path)")
        if state.withLock({ $0.failsRemove.contains(path) }) { return .failed("o Windows não apagou") }
        try? FileManager.default.removeItem(atPath: self.path(path))
        return nil
    }

    func removeJob(_ shortID: String) async -> WindowsFiles.Problem? {
        note("removeJob \(shortID)")
        try? FileManager.default.removeItem(atPath: path(".claude/jobs/\(shortID)"))
        return nil
    }

    func onDisk(_ work: () throws -> Void) -> WindowsFiles.Problem? {
        do { try work() } catch { return .failed("\(error)") }
        return nil
    }

    func sideTree(_ folder: String) async -> Result<SideTree, WindowsFiles.Problem> {
        do { return .success(try SideFolder.tree(path(folder))) } catch { return .failure(.failed("\(error)")) }
    }

    func sidePack(_ folder: String, _ list: [SideFile], to archive: String) async -> WindowsFiles.Problem? {
        onDisk {
            try FileManager.default.createDirectory(atPath: (path(archive) as NSString).deletingLastPathComponent, withIntermediateDirectories: true)
            try SideFolder.pack(path(folder), list, to: path(archive))
        }
    }

    func sideUnpack(_ archive: String, _ list: [SideFile], into folder: String) async -> WindowsFiles.Problem? {
        onDisk { try SideFolder.unpack(path(archive), list, into: path(folder)) }
    }

    func sideClear(_ folder: String, _ list: [SideFile]) async -> WindowsFiles.Problem? { onDisk { try SideFolder.clear(path(folder), list) } }

    func isRunning(pid: Int) async -> Bool? { state.withLock { $0.running.contains(pid) } }

    func sessions() async -> BackgroundSessionList {
        guard goes("list") else { return BackgroundSessionList(device: .windows, sessions: [], problem: "o Windows não respondeu") }
        return BackgroundSessionList(device: .windows, sessions: own + (state.withLock { $0.neighbour }?.own ?? []))
    }

    var own: [BackgroundSession] { FileManager.default.fileExists(atPath: jobFolder) ? [state.withLock { $0.session }] : [] }

    func stop(_ shortID: String) async -> SessionError? {
        guard goes("stop") else { return .failed("o Windows não respondeu") }
        await state.withLock { $0.onStop }?()
        note("stop \(shortID)")
        if shortID == copyShortID { return state.withLock { $0.copyWontStop } ? .failed("a cópia não parou") : nil }
        state.withLock { s in
            guard !s.ignoresStop else { return }
            s.session.pid = nil
            s.running = []
        }
        return nil
    }

    func resume(_ request: SessionResume) async -> Result<StartedSession, SessionError> {
        await state.withLock { $0.meanwhile }?()
        guard goes("resume") else { return .failure(.failed("o Windows não respondeu")) }
        let job = FileManager.default.fileExists(atPath: jobFolder)
        let watched = state.withLock { $0.watched }.map { FileManager.default.fileExists(atPath: $0) ? " mac=1" : " mac=0" } ?? ""
        note("resume windows \(request.options.isEmpty ? "sem opções" : "com opções") \(job ? "com" : "sem") jobs\(watched)")
        return state.withLock { s in
            s.resumedWith = (request.name.map { ["--name", $0] } ?? []) + request.options + [request.message].compactMap(\.self)
            guard !s.failsResume else { return .failure(.failed("o Claude não abriu no Windows")) }
            if s.copiesOnResume { return .success(StartedSession(shortID: copyShortID, copyOf: request.sessionID)) }
            guard s.session.pid == nil || !job else { return .failure(.stillRunning(request.sessionID)) }
            try? FileManager.default.createDirectory(atPath: jobFolder, withIntermediateDirectories: true)
            if !job { try? Self.state(request.options).write(to: URL(filePath: "\(jobFolder)/state.json")) }
            s.session.pid = 5151
            s.running = [5151]
            return .success(StartedSession(shortID: "7f3c2a10"))
        }
    }
}

let copyShortID = "c0c0c0c0"

final class FakeMac: CommandRunner {
    struct State {
        var gits: [String] = []
        var log: [String] = []
        var alive = false
        var listed = false
        var failsResume = false
        var ignoresStop = false
        var resumedWith: [String] = []
        var resumes = 0
        var saves = ["--model", "opus"]
        var worktree: String?
        var cut = CutAfterCommit()
        var pulse: (@Sendable (String) -> Bool)?
        var meanwhile: (@Sendable () async -> Void)?
        var onStop: (@Sendable () async -> Void)?
        var isDead = false
        var neighbour: FakeMac?
    }

    let home: String
    let sessionID: String
    let folder: String
    let state = Mutex(State())
    init(home: String, sessionID: String = crossingAgent.sessionID, folder: String = "/x") {
        (self.home, self.sessionID, self.folder) = (home, sessionID, folder)
    }

    var own: [String] {
        state.withLock { s in
            let pid = s.alive ? #""pid":7070,"# : ""
            let line =
                #"{\#(pid)"id":"7f3c2a10","cwd":"\#(folder)","kind":"background","startedAt":1797268338669,"sessionId":"\#(sessionID)","name":"b1","status":"busy","state":"working"}"#
            return s.listed ? [line] : []
        }
    }
    var log: [String] { state.withLock { $0.log } }

    func run(_ executable: String, _ arguments: [String], stdin: Data?, timeout: Duration, onLine: (@Sendable (String) -> Void)?) async -> CommandResult {
        guard !state.withLock({ $0.isDead }) else { return CommandResult(exitCode: 255, stderr: "a Bridge fechou") }
        if executable == "/usr/bin/git" {
            if arguments.count > 4 { state.withLock { $0.gits.append(arguments[4]) } }
            return await state.withLock { $0.cut }.through(arguments, { cut in state.withLock { $0.cut = cut } }) {
                await LimitedRunner().run("/usr/bin/env", gitEnv(arguments), stdin: stdin, timeout: timeout, onLine: nil)
            }
        }
        if ["/usr/bin/pkill", "/usr/bin/pgrep"].contains(executable) { return CommandResult(exitCode: 1) }
        if executable == "/bin/ps" { return CommandResult(exitCode: state.withLock { $0.alive } ? 0 : 1, stdout: "claude") }
        if executable.hasSuffix("kiwi") || arguments.contains(where: { $0.hasSuffix("kiwi") }) {
            state.withLock { $0.log.append("mac kiwi") }
            return CommandResult(exitCode: 127)
        }
        guard executable == "/bin/zsh", arguments.count > 6 else { return CommandResult(exitCode: 99, stderr: "sem regra: \(executable)") }
        let claude = arguments.dropFirst(6).map(plainWord)
        if claude.first == "--resume" { await state.withLock { $0.meanwhile }?() }
        if claude.first == "stop" { await state.withLock { $0.onStop }?() }
        guard state.withLock({ $0.pulse })?("mac \(claude.first ?? "")") ?? true else { return CommandResult(exitCode: 1, stderr: "a Bridge fechou") }
        switch claude.first {
        case "agents":
            return CommandResult(exitCode: 0, stdout: "[\((own + (state.withLock { $0.neighbour }?.own ?? [])).joined(separator: ","))]")
        case "--resume":
            return state.withLock { s in
                s.log.append("mac resume \(arguments[4])")
                s.resumes += 1
                s.resumedWith = claude
                guard !s.failsResume else { return CommandResult(exitCode: 1, stderr: "o Claude não abriu") }
                s.alive = true
                s.listed = true
                let job = "\(home)/.claude/jobs/7f3c2a10"
                try? FileManager.default.createDirectory(atPath: job, withIntermediateDirectories: true)
                try? FakeNativeWindows.state(s.saves, worktree: s.worktree).write(to: URL(filePath: "\(job)/state.json"))
                return CommandResult(exitCode: 0, stdout: "backgrounded · 7f3c2a10 · b1\n")
            }
        case "rm":
            return state.withLock { s in
                s.log.append("mac rm")
                s.alive = false
                s.listed = false
                try? FileManager.default.removeItem(atPath: "\(home)/.claude/jobs/7f3c2a10")
                return CommandResult(exitCode: 0)
            }
        case "stop":
            return state.withLock { s in
                s.log.append("mac stop")
                if !s.ignoresStop { s.alive = false }
                return CommandResult(exitCode: 0)
            }
        default:
            return CommandResult(exitCode: 99, stderr: "sem regra: \(claude)")
        }
    }
}

struct NativeWorld {
    let root: String
    let windows: FakeNativeWindows
    let mac: FakeMac
    let agent: CrossingAgent
    let ops: NativeCrossingOps

    static let options = ["--model", "haiku", "--permission-mode", "plan"]
    static let conversationBytes = Data("{\"type\":\"user\"}\r\n{\"text\":\"olá\"}\r\n".utf8) + Data((0...255).map { UInt8($0) })

    static func sh(_ dir: String, _ script: String) async throws -> String {
        let r = try await TestProcess.run(
            "/bin/sh", ["-c", script], in: dir,
            environment: [
                "PATH": "/usr/bin:/bin", "HOME": dir, "GIT_CONFIG_GLOBAL": "/dev/null", "GIT_CONFIG_NOSYSTEM": "1",
                "GIT_AUTHOR_NAME": "dev", "GIT_AUTHOR_EMAIL": "dev@example.invalid", "GIT_COMMITTER_NAME": "dev",
                "GIT_COMMITTER_EMAIL": "dev@example.invalid",
            ], errorsIntoOut: true)
        if r.status != 0 { throw CocoaError(.fileReadUnknown, userInfo: [NSLocalizedDescriptionKey: r.out]) }
        return r.out.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    private static let template = Task {
        let root = FileManager.default.temporaryDirectory.appending(path: "kb-native-\(UUID().uuidString)").path
        try FileManager.default.createDirectory(atPath: root, withIntermediateDirectories: true)
        _ = try await sh(root, "git init -q -b main windows-repo && cd windows-repo && echo one > a.txt && git add a.txt && git commit -qm base")
        _ = try await sh(root, "git clone -q windows-repo mac-repo && cd windows-repo && git checkout -q -b t12-fix && echo two >> a.txt")
        _ = try await sh("\(root)/windows-repo", "git commit -qam feito && echo three >> a.txt && echo new > b.txt")
        return root
    }

    init(
        named: String? = nil, sessionID: String = crossingAgent.sessionID, macFolder: String? = nil,
        through wire: (FakeNativeWindows) -> any NativeWindows = { $0 }
    ) async throws {
        root = FileManager.default.temporaryDirectory.appending(path: "kb-native-\(UUID().uuidString)").path
        let repo = "\(root)/windows-repo", disk = "\(root)/windows-home", home = "\(root)/mac-home"
        let template = try await Self.template.value
        try FileManager.default.copyItem(atPath: template, toPath: root)
        for dir in [disk, home] { try FileManager.default.createDirectory(atPath: dir, withIntermediateDirectories: true) }
        let files: [(String, Data)] =
            [
                (nativeConversation.replacingOccurrences(of: crossingAgent.sessionID, with: sessionID), Self.conversationBytes),
                (".claude/jobs/7f3c2a10/state.json", try FakeNativeWindows.state(Self.options)),
            ]
        for (path, data) in files {
            let full = "\(disk)/\(path)"
            try FileManager.default.createDirectory(atPath: (full as NSString).deletingLastPathComponent, withIntermediateDirectories: true)
            #expect(FileManager.default.createFile(atPath: full, contents: data))
        }
        let line =
            #"{"pid":4242,"id":"7f3c2a10","cwd":"C:\\Users\\dev\\code\\side-project","kind":"background","startedAt":1797261269617,"sessionId":"\#(sessionID)","name":"b1","status":"idle","state":"done"}"#
        let session = try #require(BackgroundSessions.parseList("[\(line)]")?.first)
        windows = FakeNativeWindows(disk: disk, repo: repo, session: session)
        let folder = macFolder ?? "\(root)/mac-repo"
        mac = FakeMac(home: home, sessionID: sessionID, folder: folder)
        var agent = crossingAgent
        agent.sessionID = sessionID
        agent.macFolder = folder
        agent.windowsFolder = nativeFolder
        agent.preset = Preset.builtIns.first
        if let named {
            agent.tab = named
            agent.handle = named
        }
        self.agent = agent
        ops = Self.ops(wire(windows), root: root, mac: mac)
    }

    func ops(through windows: any NativeWindows) -> NativeCrossingOps { Self.ops(windows, root: root, mac: mac) }

    private static func ops(_ windows: any NativeWindows, root: String, mac: FakeMac) -> NativeCrossingOps {
        var config = BridgeConfig()
        config.historyStore = nil
        var sessions = BackgroundSessionsConfig.lookingOnce
        sessions.macClaudePath = "/fake/claude"
        sessions.macJobs = URL(filePath: mac.home).appending(path: ".claude/jobs")
        var ops = NativeCrossingOps(windows: windows, bridge: config, runner: mac, mac: MacPaths(home: mac.home), sessions: sessions, scratch: root)
        ops.stopStep = .milliseconds(1)
        ops.opened = OpenedPresets(url: URL(filePath: root).appending(path: "opened.json"))
        ops.carried = URL(filePath: root).appending(path: "resultados")
        return ops
    }

    func engine() throws -> (CrossingEngine, URL) {
        let (store, dir) = try tempCrossingStore()
        return (
            CrossingEngine(ops: ops, store: store, awakeTimeout: .seconds(2), awakePoll: .milliseconds(1), clock: .stepped, stayHere: { StayHereList() }), dir
        )
    }

    var macConversation: String { "\(mac.home)/.claude/projects/\(MacCrossingSide.claudeProjectFolder(agent.macFolder))/\(agent.sessionID).jsonl" }
    func onWindows(_ path: String) -> Bool { FileManager.default.fileExists(atPath: windows.path(path)) }
    func git(_ script: String) async throws -> String { try await Self.sh(agent.macFolder, script) }
    func windowsGit(_ script: String) async throws -> String { try await Self.sh(windows.repo, script) }
}

func indexes(_ log: [String], _ wanted: [String]) -> [Int] {
    wanted.map { w in log.firstIndex { $0.hasPrefix(w) } ?? -1 }
}

@Suite struct NativeCrossingTests {
    @Test func theAgentCrossesInTheOrderThatNeverMakesTwoClaudes() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        let (engine, dir) = try world.engine()
        defer { try? FileManager.default.removeItem(at: dir) }

        let result = await engine.cross(world.agent)
        #expect(result.failureValue == nil, "\(String(describing: result.failureValue))")

        let order = indexes(
            world.windows.log,
            ["stop 7f3c2a10", "rm 7f3c2a10", "git commit", "bundle", "download \(nativeConversation)"])
        #expect(!order.contains(-1), "\(world.windows.log)")
        #expect(order == order.sorted(), "\(world.windows.log)")
        let release = indexes(world.windows.log, ["remove \(nativeConversation)", "git update-ref"])
        #expect(!release.contains(-1) && release.allSatisfy { $0 > order.last ?? 0 }, "\(world.windows.log)")
        #expect(world.mac.log == ["mac resume \(world.agent.macFolder)"])

        #expect(FileManager.default.contents(atPath: world.macConversation) == NativeWorld.conversationBytes)
        #expect(!world.onWindows(nativeConversation))
        #expect(!world.onWindows(".claude/jobs/7f3c2a10") && !world.onWindows(".kiwibridge/\(world.agent.sessionID).bundle"))

        let resumed = world.mac.state.withLock { $0.resumedWith }
        #expect(Array(resumed.prefix(5)) == ["--resume", world.agent.sessionID, "--bg", "--name", world.agent.tab], "a ida mantém o nome")
        let model = try #require(resumed.firstIndex(of: "--model"))
        #expect(resumed[model + 1].hasPrefix("claude-") && resumed.last == world.agent.arrivalPrompt)

        #expect(try await world.git("git symbolic-ref --short HEAD") == "t12-fix")
        #expect(try await world.git("cat a.txt") == "one\ntwo\nthree")
        #expect(try await world.git("git status --porcelain") == "M a.txt\n?? b.txt")
        #expect(try await world.windowsGit("git status --porcelain").isEmpty)
        #expect(try await world.windowsGit("git rev-parse refs/kiwibridge/travessia/\(world.agent.sessionID)").count == 40)
    }

    @Test func theBundleCarriesOnlyWhatTheMacLacks() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        let base = try await world.git("git rev-parse main")
        let code = try await world.ops.commitWork(world.agent)
        #expect(code.wip != nil)

        _ = try await world.ops.bringCode(world.agent, code)
        #expect(world.windows.state.withLock { $0.excluded } == ["^\(base)"])
        #expect(try await world.git("git rev-parse HEAD") == code.base)
        #expect(try await world.git("git rev-parse HEAD^") == base)
        #expect(try await world.git("git for-each-ref refs/kiwibridge").isEmpty)
        #expect(!FileManager.default.fileExists(atPath: "\(world.root)/kb-\(world.agent.sessionID).bundle"))
        #expect(try await world.ops.undoCommit(world.agent, code) == nil)
    }

    @Test(arguments: [".", "..", ".git", ".GIT", "git~1", "a/b", ".claude/settings.json"])
    func codeWithANameGitWouldNotMakeNeverEntersTheMac(_ name: String) async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        let blob = try await world.windowsGit("git rev-parse HEAD:a.txt")
        let bytes = stride(from: 0, to: 40, by: 2).compactMap { UInt8(blob.dropFirst($0).prefix(2), radix: 16) }
        try (Data("100644 \(name)\0".utf8) + Data(bytes)).write(to: URL(filePath: "\(world.root)/raw"))
        let tip = try await world.windowsGit(
            "c=$(git commit-tree $(git hash-object -t tree -w --literally ../raw) -p main -m bad) && git update-ref refs/heads/t12-fix $c && echo $c")
        let code = CodeSnapshot(branch: "t12-fix", base: tip)

        #expect(try await !world.ops.fetchBundle(world.agent, code, folder: nativeFolder).succeeded)
        #expect(world.mac.state.withLock { $0.gits }.suffix(1) == ["index-pack"])
        #expect(try await world.git("git cat-file -e \(tip) 2>/dev/null || echo fora") == "fora")
        #expect(try FileManager.default.contentsOfDirectory(atPath: world.root).allSatisfy { !$0.contains(".bundle") })
    }

    @Test func onlyABundleTheBridgeMakesIsRead() {
        let head = "# v2 git bundle\n-\(String(repeating: "a", count: 40)) antes\n\(String(repeating: "b", count: 40)) refs/heads/x\n"
        #expect(CodeBundle.pack(in: Data("\(head)\nPACK…".utf8)) == Data("PACK…".utf8))
        let v3 = head.replacing("v2", with: "v3")
        for torn in ["", head, "\(head)PACK", "\(head)\n", "\(head)\nPAC", "\(v3)\nPACK", "\nPACK", "PACK"] {
            #expect(CodeBundle.pack(in: Data(torn.utf8)) == nil, "\(torn)")
        }
    }

    @Test func whenTheMacCannotResumeTheWindowsGetsItAllBack() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        world.mac.state.withLock { $0.failsResume = true }
        let (engine, dir) = try world.engine()
        defer { try? FileManager.default.removeItem(at: dir) }

        let result = await engine.cross(world.agent)
        guard case .failed(.startOnMac, _) = result.failureValue else {
            Issue.record("devia falhar no startOnMac: \(String(describing: result.failureValue))")
            return
        }
        let log = world.windows.log
        #expect(!log.contains("remove \(nativeConversation)"), "a conversa nunca sai do Windows antes do --resume no Mac")
        #expect(!log.contains { $0.hasPrefix("removeJob") })
        let back = indexes(log, ["git reset", "resume windows com opções sem jobs"])
        #expect(!back.contains(-1) && back == back.sorted(), "\(log)")

        #expect(world.onWindows(nativeConversation))
        #expect(FileManager.default.contents(atPath: world.windows.path(nativeConversation)) == NativeWorld.conversationBytes)
        #expect(!FileManager.default.fileExists(atPath: world.macConversation))
        #expect(
            world.windows.state.withLock { $0.resumedWith } == ["--name", world.agent.tab] + NativeWorld.options + [
                NativeCrossingOps.stayedMessage(world.agent)
            ])
        #expect(try await world.git("git symbolic-ref --short HEAD") == "main")
        #expect(try await world.git("git status --porcelain").isEmpty)
        #expect(try await world.windowsGit("git status --porcelain") == "M a.txt\n?? b.txt")
    }

    @Test func theUndoPutsAnExistingMacBranchBackWhereItWas() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        _ = try await world.git("git branch t12-fix main")
        let before = try await world.git("git rev-parse t12-fix")
        world.mac.state.withLock { $0.failsResume = true }
        let (engine, dir) = try world.engine()
        defer { try? FileManager.default.removeItem(at: dir) }

        let result = await engine.cross(world.agent)
        guard case .failed(.startOnMac, _) = result.failureValue else {
            Issue.record("devia falhar no startOnMac: \(String(describing: result.failureValue))")
            return
        }
        #expect(try await world.git("git rev-parse t12-fix") == before)
        #expect(try await world.git("git symbolic-ref --short HEAD") == "main")
        #expect(try await world.git("git status --porcelain").isEmpty)
        #expect(try await world.git("git for-each-ref refs/kiwibridge").isEmpty)
    }

    @Test func aClaudeThatDoesNotCloseStopsTheCrossingBeforeAnyFileMoves() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        world.windows.state.withLock { $0.ignoresStop = true }
        let (engine, dir) = try world.engine()
        defer { try? FileManager.default.removeItem(at: dir) }

        let result = await engine.cross(world.agent)
        guard case .failed(.stopAgent, let why) = result.failureValue else {
            Issue.record("devia falhar no stopAgent: \(String(describing: result.failureValue))")
            return
        }
        #expect(why.contains("4242"))
        #expect(!world.windows.log.contains { $0.hasPrefix("download") || $0 == "bundle" })
        #expect(world.windows.isAwake && !world.windows.log.contains { $0.hasPrefix("resume") || $0.hasPrefix("rm") })
        #expect(world.mac.log.isEmpty)
    }

    @Test func aSleepingSessionIsNotStoppedAndAMissingFolderIsRefused() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        world.windows.state.withLock {
            $0.session.pid = nil
            $0.running = []
        }
        #expect(try await world.ops.stopAgent(world.agent, takesOff: false))
        #expect(world.windows.log.isEmpty)

        var elsewhere = world.agent
        elsewhere.windowsFolder = "C:\\Users\\dev\\code\\other"
        await #expect(throws: CrossingError.refused("O agente \(crossingAgent.sessionID) roda em outra pasta no Windows.", twin: false)) {
            _ = try await world.ops.preflight(elsewhere)
        }
        var none = world.agent
        none.windowsFolder = nil
        await #expect(throws: CrossingError.self) { _ = try await world.ops.preflight(none) }
    }

    @Test func aConversationAlreadyOnTheMacIsRefusedBeforeAnythingStops() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        let other = "\(world.mac.home)/.claude/projects/-Users-dev-elsewhere/\(world.agent.sessionID).jsonl"
        try FileManager.default.createDirectory(atPath: (other as NSString).deletingLastPathComponent, withIntermediateDirectories: true)
        #expect(FileManager.default.createFile(atPath: other, contents: Data("antiga".utf8)))
        let (engine, dir) = try world.engine()
        defer { try? FileManager.default.removeItem(at: dir) }

        let result = await engine.cross(world.agent)
        #expect(result.failureValue == .refused("O Mac já tem uma cópia da conversa \(crossingAgent.sessionID): nunca duas cópias.", twin: false))
        #expect(!world.windows.log.contains { $0.hasPrefix("stop") || $0.hasPrefix("git") })
        #expect(FileManager.default.contents(atPath: other) == Data("antiga".utf8))
    }

    @Test func aLeanPresetWithoutTheToolsFileResumesWithoutIt() async throws {
        let lean = try #require(Preset.builtIns.first { $0.tools == .lean })
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        var agent = world.agent
        agent.preset = lean
        _ = try await world.ops.startOnMac(agent, prompt: "chegou", options: nil)
        let resumed = world.mac.state.withLock { $0.resumedWith }
        #expect(!resumed.contains("--mcp-config") && resumed.contains("--strict-mcp-config"))
    }

    @Test func aMacFolderFromAnotherRepoIsRefusedBeforeAnythingStops() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        _ = try await world.git("rm -rf .git && git init -q -b main && git add -A && git commit -qm 'outro repo'")
        let (engine, dir) = try world.engine()
        defer { try? FileManager.default.removeItem(at: dir) }

        let result = await engine.cross(world.agent)
        guard case .refused(let why, _) = result.failureValue else {
            Issue.record("devia recusar: \(String(describing: result.failureValue))")
            return
        }
        #expect(why.hasPrefix("A pasta do Mac é de outro repo"))
        #expect(!world.windows.log.contains { $0.hasPrefix("stop") || $0.hasPrefix("git") })
    }

    @Test func aShallowCloneIsRefusedWithItsReason() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        _ = try await NativeWorld.sh(
            world.root, "rm -rf mac-repo && git clone -q --depth 1 -b t12-fix file://\(world.windows.repo) mac-repo && git -C mac-repo checkout -q -b main")
        #expect(try await world.git("git rev-parse --is-shallow-repository") == "true")

        do {
            _ = try await world.ops.preflight(world.agent)
            Issue.record("devia recusar o clone raso")
        } catch {
            #expect(error.description.hasPrefix("O repo do Mac é um clone raso"), "\(error)")
        }
        #expect(world.windows.log.isEmpty)
    }

    @Test func clonesOfTheSameRepoPassEvenWithAnOrphanBranch() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        _ = try await world.git(
            "git checkout -q --orphan pages && git rm -rqf . && echo p > p.txt && git add p.txt && git commit -qm pages && git checkout -q main")
        #expect(await world.ops.sameRepoProblem(world.agent, folder: nativeFolder, destination: "do Mac") == nil)
    }

    @Test func aMacBranchAheadOfTheWindowsIsRefused() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        _ = try await world.git("git checkout -q -b t12-fix && echo mac > m.txt && git add m.txt && git commit -qm 'só no mac' && git checkout -q main")
        await #expect(throws: CrossingError.refused(MacCrossingSide.losesCommits("t12-fix"), twin: false)) {
            _ = try await world.ops.preflight(world.agent)
        }
    }

    @Test func aConversationThatStaysOnTheWindowsIsAWarningNotAnUndo() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        world.windows.state.withLock { _ = $0.failsRemove.insert(nativeConversation) }
        let (engine, dir) = try world.engine()
        defer { try? FileManager.default.removeItem(at: dir) }

        let record = try await engine.cross(world.agent).get()
        #expect(record.warnings.contains { $0.contains("A conversa ficou também no Windows") })
        #expect(world.mac.state.withLock { $0.alive })
    }

    @Test func aListThatCannotBeReadAtTheEndErasesNothing() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        world.windows.state.withLock { $0.pulse = { $0 != "windows list" } }
        let there = await world.ops.releaseWindows(world.agent, CodeSnapshot(branch: "", base: ""))
        #expect(there == [NativeCrossingOps.leftAsItWas(on: .windows, "o Windows não respondeu")])
        #expect(world.onWindows(nativeConversation) && FileManager.default.fileExists(atPath: world.windows.jobFolder))

        let file = CrossingFile(kind: .conversation, windowsPath: nativeConversation, macPath: world.macConversation)
        #expect(try await world.ops.moveToMac(file))
        world.mac.state.withLock { $0.pulse = { $0 != "mac agents" } }
        let here = await world.ops.finishReturn(world.agent, CodeSnapshot(branch: "", base: ""))
        #expect(here.count == 1 && here[0].hasPrefix("Não consegui ver os agentes do Mac"))
        #expect(FileManager.default.fileExists(atPath: world.macConversation))
    }

    @Test func theUndoOfAConversationThatNeverLeftOnlyDropsTheMacCopy() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        let file = CrossingFile(kind: .conversation, windowsPath: nativeConversation, macPath: world.macConversation)
        #expect(try await world.ops.moveToMac(file))
        #expect(world.onWindows(nativeConversation))

        #expect(try await world.ops.moveToWindows(file))
        #expect(!world.windows.log.contains { $0.hasPrefix("upload") })
        #expect(!FileManager.default.fileExists(atPath: world.macConversation))
        #expect(FileManager.default.contents(atPath: world.windows.path(nativeConversation)) == NativeWorld.conversationBytes)

        #expect(try await world.ops.moveToMac(file))
        #expect(FileManager.default.createFile(atPath: world.windows.path(nativeConversation), contents: Data("outra".utf8)))
        await #expect(throws: CrossingError.self) { _ = try await world.ops.moveToWindows(file) }
        #expect(FileManager.default.fileExists(atPath: world.macConversation))
    }
}

private func plainWord(_ argument: String) -> String {
    guard argument.hasPrefix("kb64:"), let data = Data(base64Encoded: String(argument.dropFirst(5))) else { return argument }
    return String(decoding: data, as: UTF8.self)
}
