import Foundation

@testable import BridgeCore

struct DiskWindows: NativeWindows, Computer {
    static let user = "C:\\Users\\dev"

    let home: String
    let claude: BackgroundSessions
    var namesAreWindows = false

    func real(_ folder: String) -> String {
        guard folder.hasPrefix(Self.user) else { return folder }
        return home + folder.dropFirst(Self.user.count).replacingOccurrences(of: "\\", with: "/")
    }

    func shown(_ folder: String) -> String {
        guard folder.hasPrefix(home) else { return folder }
        return Self.user + folder.dropFirst(home.count).replacingOccurrences(of: "/", with: "\\")
    }

    func path(_ relative: String) -> String {
        if namesAreWindows { return "\(home)/\(relative)" }
        let there = MacCrossingSide.claudeProjectFolder(Self.user), here = MacCrossingSide.claudeProjectFolder(home)
        return "\(home)/\(relative.replacingOccurrences(of: ".claude/projects/\(there)", with: ".claude/projects/\(here)"))"
    }

    func keptOptions(_ session: BackgroundSession) async -> [String]? {
        let kept = await claude.keptOptions(of: [session])
        return session.sessionID.flatMap { kept[$0] }
    }
    func worksInWorktree(_ session: BackgroundSession) async -> Bool { await claude.worksInWorktree(session) }
    func takeOff(_ session: BackgroundSession) async -> SessionError? { await claude.remove(session) }
    func giveOldSeatBack(_ seat: ParkedSeat, sessionID: String, in folder: String) async -> SessionError? { nil }

    func git(_ arguments: [String], in folder: String) async -> CommandResult {
        guard FileManager.default.fileExists(atPath: real(folder)) else { return CommandResult(exitCode: WindowsCommands.folderMissing) }
        return await ProcessRunner().run("/usr/bin/git", ["-C", real(folder)] + arguments, timeout: .seconds(60))
    }

    func bundle(folder: String, branch: String, haves: [String], to path: String) async -> CommandResult {
        var not: [String] = []
        for have in haves where await git(["cat-file", "-e", "\(have)^{commit}"], in: folder).succeeded { not.append("^\(have)") }
        let tip = await git(["rev-parse", "refs/heads/\(branch)"], in: folder)
        makeRoom(for: path)
        let made = await git(["bundle", "create", self.path(path), "refs/heads/\(branch)"] + not, in: folder)
        guard made.succeeded else { return CommandResult(exitCode: WindowsCommands.bundleFailed, stderr: made.stderr) }
        return CommandResult(exitCode: 0, stdout: "tip=\(tip.stdout.trimmingCharacters(in: .whitespacesAndNewlines))\nexcluded=\(not.count)\n")
    }

    func fetchBundle(folder: String, bundle path: String, branch: String, into ref: String) async -> CommandResult {
        let fetched = await git(
            ["-c", "transfer.fsckObjects=true", "fetch", "--quiet", "--no-tags", self.path(path), "+refs/heads/\(branch):\(ref)"], in: folder)
        return fetched.succeeded ? fetched : CommandResult(exitCode: WindowsCommands.bundleFailed, stderr: fetched.stderr)
    }

    private func makeRoom(for relative: String) {
        try? FileManager.default.createDirectory(atPath: (path(relative) as NSString).deletingLastPathComponent, withIntermediateDirectories: true)
    }

    private func copy(_ from: String, to: String, replace: Bool) -> WindowsFiles.Problem? {
        let files = FileManager.default
        if files.fileExists(atPath: to) {
            guard replace else { return .exists(to) }
            try? files.removeItem(atPath: to)
        }
        try? files.createDirectory(atPath: (to as NSString).deletingLastPathComponent, withIntermediateDirectories: true)
        return onDisk { try files.copyItem(atPath: from, toPath: to) }
    }

    private func onDisk(_ work: () throws -> Void) -> WindowsFiles.Problem? {
        do { try work() } catch { return .failed("\(error)") }
        return nil
    }

    func info(_ path: String) async -> Result<WindowsFiles.RemoteFile?, WindowsFiles.Problem> {
        guard let data = FileManager.default.contents(atPath: self.path(path)), let sha = WindowsFiles.sha256(ofFile: self.path(path)) else {
            return .success(nil)
        }
        return .success(WindowsFiles.RemoteFile(sha256: sha, size: data.count))
    }

    func download(_ path: String, to local: String, replace: Bool) async -> Result<WindowsFiles.RemoteFile?, WindowsFiles.Problem> {
        guard case .success(let file?) = await info(path) else { return .success(nil) }
        try? await Task.sleep(for: .milliseconds(100))
        if let problem = copy(self.path(path), to: local, replace: replace) { return .failure(problem) }
        return WindowsFiles.sha256(ofFile: local) == file.sha256 ? .success(file) : .failure(.changed(path))
    }

    func upload(_ local: String, to path: String, replace: Bool) async -> WindowsFiles.Problem? { copy(local, to: self.path(path), replace: replace) }

    func remove(_ path: String) async -> WindowsFiles.Problem? {
        try? FileManager.default.removeItem(atPath: self.path(path))
        return nil
    }

    func removeJob(_ shortID: String) async -> WindowsFiles.Problem? { await remove(".claude/jobs/\(shortID)") }

    func sideTree(_ folder: String) async -> Result<SideTree, WindowsFiles.Problem> {
        do { return .success(try SideFolder.tree(path(folder))) } catch { return .failure(.failed("\(error)")) }
    }
    func sidePack(_ folder: String, _ list: [SideFile], to archive: String) async -> WindowsFiles.Problem? {
        makeRoom(for: archive)
        return onDisk { try SideFolder.pack(path(folder), list, to: path(archive)) }
    }
    func sideUnpack(_ archive: String, _ list: [SideFile], into folder: String) async -> WindowsFiles.Problem? {
        onDisk { try SideFolder.unpack(path(archive), list, into: path(folder)) }
    }
    func sideClear(_ folder: String, _ list: [SideFile]) async -> WindowsFiles.Problem? { onDisk { try SideFolder.clear(path(folder), list) } }

    func isRunning(pid: Int) async -> Bool? { await claude.list().sessions.contains { $0.pid == pid } }

    func sessions() async -> BackgroundSessionList {
        let listed = await claude.list()
        let there = listed.sessions.map { session in
            var moved = session
            moved.cwd = shown(session.cwd)
            return moved
        }
        return BackgroundSessionList(device: .windows, sessions: there, problem: listed.problem)
    }

    func stop(_ shortID: String) async -> SessionError? { await claude.stop(shortID) }

    func resume(_ request: SessionResume) async -> Result<StartedSession, SessionError> {
        var here = request
        here.folder = request.folder.map(real)
        return await claude.resume(here)
    }

    func list() async -> BackgroundSessionList { await sessions() }

    func open(_ request: SessionStart) async -> Result<StartedSession, SessionError> {
        var here = request
        here.folder = real(request.folder)
        return await claude.start(here)
    }

    func send(_ text: String, to sessionID: String) async -> MessageOutcome { await claude.send(text, to: sessionID) }
    func stopAgent(_ shortID: String) async -> SessionError? { await claude.stop(shortID) }
    func takeOffTheList(_ shortID: String) async -> SessionError? {
        guard let session = await sessions().sessions.first(where: { $0.shortID == shortID }) else { return .notFound(shortID) }
        return await claude.remove(session)
    }
}
