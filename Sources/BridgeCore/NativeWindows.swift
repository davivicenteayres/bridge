import Foundation

public protocol NativeWindows: Sendable {
    func git(_ arguments: [String], in folder: String) async -> CommandResult
    func bundle(folder: String, branch: String, haves: [String], to path: String) async -> CommandResult
    func fetchBundle(folder: String, bundle path: String, branch: String, into ref: String) async -> CommandResult

    func info(_ path: String) async -> Result<WindowsFiles.RemoteFile?, WindowsFiles.Problem>
    func download(_ path: String, to local: String, replace: Bool) async -> Result<WindowsFiles.RemoteFile?, WindowsFiles.Problem>
    func upload(_ local: String, to path: String, replace: Bool) async -> WindowsFiles.Problem?
    func remove(_ path: String) async -> WindowsFiles.Problem?
    func removeJob(_ shortID: String) async -> WindowsFiles.Problem?

    func sideTree(_ folder: String) async -> Result<SideTree, WindowsFiles.Problem>
    func sidePack(_ folder: String, _ list: [SideFile], to archive: String) async -> WindowsFiles.Problem?
    func sideUnpack(_ archive: String, _ list: [SideFile], into folder: String) async -> WindowsFiles.Problem?
    func sideClear(_ folder: String, _ list: [SideFile]) async -> WindowsFiles.Problem?

    func isRunning(pid: Int) async -> Bool?
    func sessions() async -> BackgroundSessionList
    func stop(_ shortID: String) async -> SessionError?
    func keptOptions(_ session: BackgroundSession) async -> [String]?
    func worksInWorktree(_ session: BackgroundSession) async -> Bool
    func takeOff(_ session: BackgroundSession) async -> SessionError?
    func giveOldSeatBack(_ seat: ParkedSeat, sessionID: String, in folder: String) async -> SessionError?
    func resume(_ request: SessionResume) async -> Result<StartedSession, SessionError>
}

public struct LiveNativeWindows: NativeWindows {
    let commands: WindowsCommands
    let files: WindowsFiles
    let claude: BackgroundSessions

    public init(bridge: BridgeConfig = BridgeConfig(), runner: any CommandRunner = ProcessRunner()) {
        let windows = WindowsBridge(config: bridge, runner: runner)
        commands = WindowsCommands(bridge: windows)
        files = WindowsFiles(bridge: windows)
        claude = BackgroundSessions(device: .windows, bridge: bridge, runner: runner)
    }

    public func git(_ arguments: [String], in folder: String) async -> CommandResult {
        await commands.run(.git, arguments, in: folder)
    }

    public func bundle(folder: String, branch: String, haves: [String], to path: String) async -> CommandResult {
        await commands.bundle(folder: folder, branch: branch, haves: haves, to: path)
    }

    public func fetchBundle(folder: String, bundle path: String, branch: String, into ref: String) async -> CommandResult {
        await commands.fetchBundle(folder: folder, bundle: path, branch: branch, into: ref)
    }

    public func info(_ path: String) async -> Result<WindowsFiles.RemoteFile?, WindowsFiles.Problem> { await files.info(path) }

    public func download(_ path: String, to local: String, replace: Bool) async -> Result<WindowsFiles.RemoteFile?, WindowsFiles.Problem> {
        await files.download(path, to: local, replace: replace)
    }

    public func upload(_ local: String, to path: String, replace: Bool) async -> WindowsFiles.Problem? {
        await files.upload(local, to: path, replace: replace)
    }

    public func remove(_ path: String) async -> WindowsFiles.Problem? { await files.remove(path) }
    public func removeJob(_ shortID: String) async -> WindowsFiles.Problem? { await files.removeJob(shortID) }

    var side: WindowsSideFolder { WindowsSideFolder(files: files) }
    public func sideTree(_ folder: String) async -> Result<SideTree, WindowsFiles.Problem> { await side.tree(folder) }
    public func sidePack(_ folder: String, _ list: [SideFile], to archive: String) async -> WindowsFiles.Problem? {
        await side.pack(folder, list, to: archive)
    }
    public func sideUnpack(_ archive: String, _ list: [SideFile], into folder: String) async -> WindowsFiles.Problem? {
        await side.unpack(archive, list, into: folder)
    }
    public func sideClear(_ folder: String, _ list: [SideFile]) async -> WindowsFiles.Problem? { await side.clear(folder, list) }

    public func isRunning(pid: Int) async -> Bool? { await commands.isRunning(pid: pid) }
    public func sessions() async -> BackgroundSessionList { await claude.list() }
    public func stop(_ shortID: String) async -> SessionError? { await claude.stop(shortID) }
    public func keptOptions(_ session: BackgroundSession) async -> [String]? {
        let kept = await claude.keptOptions(of: [session])
        return session.sessionID.flatMap { kept[$0] }
    }
    public func worksInWorktree(_ session: BackgroundSession) async -> Bool { await claude.worksInWorktree(session) }
    public func takeOff(_ session: BackgroundSession) async -> SessionError? { await claude.remove(session) }
    public func giveOldSeatBack(_ seat: ParkedSeat, sessionID: String, in folder: String) async -> SessionError? {
        await claude.bindSeat(seat, sessionID: sessionID, in: folder)
    }
    public func resume(_ request: SessionResume) async -> Result<StartedSession, SessionError> { await claude.resume(request) }
}
