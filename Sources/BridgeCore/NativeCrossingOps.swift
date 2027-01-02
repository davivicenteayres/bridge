import Foundation

public struct NativeCrossingOps: CrossingOps {
    let windows: any NativeWindows
    let macSide: MacCrossingSide
    let macSessions: BackgroundSessions
    let scratch: String
    var standard = DefaultFolderStore()
    var trust = ClaudeTrust()
    var opened = OpenedPresets()
    var carried = URL.applicationSupportDirectory.appending(path: "KiwiBridge/resultados")
    var stopTries = 20
    var stopStep: Duration = .milliseconds(500)

    public init(
        windows: any NativeWindows = LiveNativeWindows(), bridge: BridgeConfig = BridgeConfig(), runner: any CommandRunner = ProcessRunner(),
        mac: MacPaths = MacPaths(), sessions: BackgroundSessionsConfig = BackgroundSessionsConfig(), scratch: String = NSTemporaryDirectory()
    ) {
        self.windows = windows
        self.macSide = MacCrossingSide(runner: runner, mac: mac)
        self.macSessions = BackgroundSessions(device: .mac, config: sessions, bridge: bridge, runner: runner)
        self.scratch = scratch
    }

    static func stayedMessage(_ a: CrossingAgent) -> String {
        Words.ToAgent.stayedWindows
    }

    static var nothingSaid: String { Words.Crossing.nothingSaid }

    func folder(_ a: CrossingAgent, _ step: CrossingStep) throws(CrossingError) -> String {
        guard let folder = a.windowsFolder else { throw .failed(step, Words.Crossing.folderUnknown) }
        return folder
    }

    static func conversationPath(_ a: CrossingAgent, folder: String) -> String {
        ".claude/projects/\(MacCrossingSide.claudeProjectFolder(folder))/\(a.sessionID).jsonl"
    }

    static func sameFolder(_ x: String, _ y: String) -> Bool {
        func plain(_ s: String) -> String {
            var t = s.replacingOccurrences(of: "/", with: "\\").lowercased()
            while t.count > 3, t.hasSuffix("\\") { t.removeLast() }
            return t
        }
        return plain(x) == plain(y)
    }

    enum Lookup: Sendable {
        case listed(BackgroundSession?)
        case failed(String)
    }

    func session(_ a: CrossingAgent) async -> Lookup {
        let listed = await windows.sessions()
        if let problem = listed.problem { return .failed(problem) }
        return .listed(listed.sessions.first { $0.sessionID == a.sessionID })
    }

    public func preflight(_ a: CrossingAgent) async throws(CrossingError) -> [CrossingFile] {
        guard let folder = a.windowsFolder else { throw .refused(Words.Crossing.folderUnknownFull, twin: false) }
        let conversation = Self.conversationPath(a, folder: folder)
        async let listed = session(a)
        async let head = a.filesStay ? nil : windows.git(Self.askBranch, in: folder)
        async let talk = windows.info(conversation)
        async let otherRepo = a.filesStay ? nil : sameRepoProblem(a, folder: folder, destination: Words.Crossing.onMac)

        let found: BackgroundSession?
        switch await listed {
        case .failed(let why): throw .refused(Words.Crossing.agentsUnread(why: why), twin: false)
        case .listed(let s): found = s
        }
        guard let found, found.shortID != nil else { throw .refused(Words.Crossing.agentMissing(id: a.sessionID), twin: false) }
        guard found.kind == .background else { throw .refused(Words.Crossing.notBackground(id: a.sessionID), twin: false) }
        guard Self.sameFolder(found.cwd, folder) else { throw .refused(Words.Crossing.otherFolder(id: a.sessionID), twin: false) }

        let branch: String? = if let head = await head { try Self.windowsBranch(head, folder) } else { nil }

        switch await talk {
        case .failure(let problem): throw .refused(Words.Crossing.talkUnread(why: "\(problem)"), twin: false)
        case .success(nil) where found.state == .fresh: throw .refused(Self.nothingSaid, twin: false)
        case .success(nil): throw .refused(Words.Crossing.talkMissing(id: a.sessionID), twin: false)
        case .success: break
        }

        try await macSide.macChecks(a)
        if let branch {
            try await macSide.cleanRepo(a) { await hasNothingToCarry(a, folder: folder, branch: branch, from: .windows) }
            if let why = await otherRepo { throw .refused(why, twin: false) }
            if let why = await branchProblem(a, folder: folder, branch: branch) { throw .refused(why, twin: false) }
        } else {
            try readyStandard(a)
        }

        return [
            CrossingFile(
                kind: .conversation, windowsPath: conversation,
                macPath: "\(macSide.onMac(".claude/projects"))/\(MacCrossingSide.claudeProjectFolder(a.macFolder))/\(a.sessionID).jsonl")
        ]
    }

    func hasNothingToCarry(_ a: CrossingAgent, folder: String, branch: String, from leaving: SessionDevice) async -> Bool {
        let (look, place) = (["status", "--porcelain"], ["rev-parse", "HEAD", "--symbolic-full-name", "HEAD"])
        async let changes = leaving == .mac ? macSide.git(a, look) : windows.git(look, in: folder)
        async let mine = macSide.git(a, place)
        async let theirs = windows.git(place, in: folder)
        let (left, mac, there) = await (changes, mine, theirs)
        let (here, over) = (mac.stdout.split(whereSeparator: \.isWhitespace), there.stdout.split(whereSeparator: \.isWhitespace))
        guard left.succeeded, Self.trimmed(left).isEmpty, mac.succeeded, there.succeeded, here == over,
            here.count == 2, here[1] == "refs/heads/\(branch)"
        else { return false }
        return await cameWithAnAgent(a, folder: folder, on: String(here[0]), from: leaving)
    }

    private func cameWithAnAgent(_ a: CrossingAgent, folder: String, on commit: String, from leaving: SessionDevice) async -> Bool {
        let look = ["for-each-ref", "--format=%(parent) %(refname)", MacCrossingSide.parkedRefs]
        let marks = leaving == .mac ? await macSide.git(a, look) : await windows.git(look, in: folder)
        let went = marks.stdout.split(whereSeparator: \.isNewline).compactMap { line -> String? in
            let words = line.split(separator: " ")
            return words.count == 2 && words[0] == commit ? String(words[1].dropFirst(MacCrossingSide.parkedRefs.count)) : nil
        }
        guard marks.succeeded, !went.isEmpty else { return false }
        let there = leaving == .mac ? await windows.sessions() : await macSessions.list()
        let arrival = leaving == .mac ? folder : a.macFolder
        return there.sessions.contains { one in
            one.sessionID.map { $0 != a.sessionID && went.contains($0) } == true && Self.sameFolder(one.cwd, arrival)
        }
    }

    static let askBranch = ["symbolic-ref", "-q", "--short", "HEAD"]

    static func windowsBranch(_ head: CommandResult, _ folder: String) throws(CrossingError) -> String {
        if head.exitCode == WindowsCommands.folderMissing { throw .refused(Words.Crossing.noFolderOnWindows(folder: folder), twin: false) }
        let branch = head.stdout.trimmingCharacters(in: .whitespacesAndNewlines)
        guard head.succeeded, MacCrossingSide.isBranch(branch) else {
            throw .refused(Words.Crossing.looseHeadWindows, twin: false)
        }
        return branch
    }

    static var standardMoved: String { Words.Crossing.standardMoved }
    static var standardUntrusted: String { Words.Crossing.standardNotTrusted }

    func readyStandard(_ a: CrossingAgent) throws(CrossingError) {
        let folder: String
        do { folder = try standard.ready() } catch { throw .refused(error.description, twin: false) }
        guard folder == a.macFolder else { throw .refused(Self.standardMoved, twin: false) }
        guard trust.trusts(folder) || macSessions.config.accepts.contains(.trustFolder) else { throw .refused(Self.standardUntrusted, twin: false) }
    }

    static func roots(_ r: CommandResult) -> Set<String>? {
        guard r.succeeded else { return nil }
        let shas = r.stdout.split(whereSeparator: \.isNewline).map { $0.trimmingCharacters(in: .whitespaces) }.filter(MacCrossingSide.isSHA)
        return shas.isEmpty ? nil : Set(shas)
    }

    func sameRepoProblem(_ a: CrossingAgent, folder: String, destination: String) async -> String? {
        async let macShallow = macSide.git(a, ["rev-parse", "--is-shallow-repository"])
        async let windowsShallow = windows.git(["rev-parse", "--is-shallow-repository"], in: folder)
        async let macRoots = macSide.git(a, ["rev-list", "--max-parents=0", "--all"])
        async let windowsRoots = windows.git(["rev-list", "--max-parents=0", "--all"], in: folder)
        let (m, w) = await (macShallow, windowsShallow)
        for (r, side) in [(m, Words.Crossing.onMac), (w, Words.Crossing.onWindows)] {
            guard r.succeeded else { return Words.Crossing.repoUnread(side: side, why: MacCrossingSide.why(r)) }
            if r.stdout.trimmingCharacters(in: .whitespacesAndNewlines) == "true" {
                return
                    Words.Crossing.repoShallow(side: side)
            }
        }
        let (mr, wr) = await (macRoots, windowsRoots)
        guard let mine = Self.roots(mr) else { return Words.Crossing.rootsMac(why: MacCrossingSide.why(mr)) }
        guard let theirs = Self.roots(wr) else { return Words.Crossing.rootsWindows(why: MacCrossingSide.why(wr)) }
        guard mine.isDisjoint(with: theirs) else { return nil }
        return
            Words.Crossing.otherRepo(side: destination)
    }

    func branchProblem(_ a: CrossingAgent, folder: String, branch: String) async -> String? {
        let mine = await macSide.git(a, ["rev-parse", "-q", "--verify", "refs/heads/\(branch)"])
        guard mine.succeeded else { return nil }
        let sha = mine.stdout.trimmingCharacters(in: .whitespacesAndNewlines)
        guard MacCrossingSide.isSHA(sha) else { return Words.Crossing.branchUnreadMac(branch: branch) }
        let behind = await windows.git(["merge-base", "--is-ancestor", sha, "refs/heads/\(branch)"], in: folder)
        switch behind.exitCode {
        case 0: return nil
        case 1, 128: return MacCrossingSide.losesCommits(branch)
        default: return Words.Crossing.compareMac(branch: branch, why: MacCrossingSide.why(behind))
        }
    }

    public func keptOptions(_ a: CrossingAgent, on device: SessionDevice) async -> [String]? {
        let listed = device == .windows ? await windows.sessions() : await macSessions.list()
        guard let found = listed.sessions.first(where: { $0.sessionID == a.sessionID }) else { return nil }
        return device == .windows ? await windows.keptOptions(found) : await macSessions.keptOptions(of: [found])[a.sessionID]
    }

    public func giveOldSeatBack(_ seat: ParkedSeat, _ a: CrossingAgent, on device: SessionDevice) async -> SessionError? {
        if device == .mac { return await macSessions.bindSeat(seat, sessionID: a.sessionID, in: a.macFolder) }
        guard let folder = a.windowsFolder else { return .invalid(Words.Crossing.folderUnknown) }
        return await windows.giveOldSeatBack(seat, sessionID: a.sessionID, in: folder)
    }

    public func stopAgent(_ a: CrossingAgent, takesOff: Bool) async throws(CrossingError) -> Bool {
        try await stopped(a)
        guard takesOff else { return true }
        for _ in 0..<2 {
            guard case .listed(let found) = await session(a) else { return true }
            guard let found else { return false }
            if found.isAlive { try await stopped(a) }
            _ = await windows.takeOff(found)
        }
        if case .listed(nil) = await session(a) { return false }
        return true
    }

    public func aliveOnWindows(_ a: CrossingAgent) async -> Bool? {
        guard case .listed(let found) = await session(a) else { return nil }
        return found?.isAlive == true
    }

    func stopped(_ a: CrossingAgent) async throws(CrossingError) {
        let found: BackgroundSession?
        switch await session(a) {
        case .failed(let why): throw .failed(.stopAgent, why)
        case .listed(let s): found = s
        }
        guard let found, let pid = found.pid else { return }
        guard let shortID = found.shortID else { throw .failed(.stopAgent, Words.Crossing.noIdWindows) }
        if let problem = await windows.stop(shortID) { throw .failed(.stopAgent, problem.description) }
        for _ in 0..<stopTries {
            if case .listed(let now) = await session(a), now?.isAlive != true, await windows.isRunning(pid: pid) == false { return }
            if Task.isCancelled { throw .cancelled }
            try? await Task.sleep(for: stopStep)
        }
        throw .failed(.stopAgent, Words.Crossing.stillOpenWindows(pid: "\(pid)"))
    }

    public func restartAgent(_ a: CrossingAgent, options: [String]?) async throws(CrossingError) {
        let request = SessionResume(
            sessionID: a.sessionID, folder: try folder(a, .stopAgent), message: Self.stayedMessage(a), options: options ?? [], name: a.sessionName)
        switch await windows.resume(request) {
        case .success(let started) where started.isCopy:
            if let error = await windows.stop(started.shortID) { throw .failed(.stopAgent, started.copyNotStopped(error)) }
        case .success, .failure(.stillRunning):
            return
        case .failure(let problem):
            throw .failed(.stopAgent, Words.Crossing.notResumed(why: "\(problem)"))
        }
    }

    public func commitWork(_ a: CrossingAgent) async throws(CrossingError) -> CodeSnapshot {
        let folder = try folder(a, .commitWork)
        async let head = windows.git(Self.askBranch, in: folder)
        async let commit = windows.git(["rev-parse", "HEAD"], in: folder)
        async let changes = windows.git(["status", "--porcelain"], in: folder)
        let (on, at, status) = await (head, commit, changes)
        let branch = on.stdout.trimmingCharacters(in: .whitespacesAndNewlines)
        guard on.succeeded, MacCrossingSide.isBranch(branch) else { throw .failed(.commitWork, Words.Crossing.noBranch) }
        let base = try Self.sha(at, .commitWork)
        guard status.succeeded else { throw .failed(.commitWork, MacCrossingSide.why(status)) }
        guard !status.stdout.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return CodeSnapshot(branch: branch, base: base) }
        let added = await windows.git(["add", "-A"], in: folder)
        let committed =
            added.succeeded
            ? await windows.git(
                [
                    "-c", "core.hooksPath=.git/kb-no-hooks", "-c", "commit.gpgsign=false", "-c", "user.name=Bridge",
                    "-c", "user.email=bridge@kiwi.invalid", "commit", "-q", "--no-verify", "-m", UnnotedCommit.mark(a),
                ], in: folder) : added
        guard committed.succeeded else {
            _ = await windows.git(["reset", "-q"], in: folder)
            throw .failed(.commitWork, Words.OwnFailures.workNotKept(why: MacCrossingSide.why(committed)))
        }
        let wip = try await sha(["rev-parse", "HEAD"], in: folder, .commitWork)
        return CodeSnapshot(branch: branch, base: base, wip: wip)
    }

    func sha(_ arguments: [String], in folder: String, _ step: CrossingStep) async throws(CrossingError) -> String {
        try Self.sha(await windows.git(arguments, in: folder), step)
    }

    static func sha(_ r: CommandResult, _ step: CrossingStep) throws(CrossingError) -> String {
        let out = r.stdout.trimmingCharacters(in: .whitespacesAndNewlines)
        guard r.succeeded, MacCrossingSide.isSHA(out) else { throw .failed(step, Words.Crossing.oddGit) }
        return out
    }

    public func undoCommit(_ a: CrossingAgent, _ code: CodeSnapshot) async throws(CrossingError) -> String? {
        guard let wip = code.wip else { return nil }
        let folder = try folder(a, .commitWork)
        let now = try? await sha(["rev-parse", "HEAD"], in: folder, .commitWork)
        guard now == wip else {
            return Words.Crossing.branchMoved(branch: code.branch)
                + Words.Crossing.wipInHistory(commit: "\(wip.prefix(10))")
        }
        let r = await windows.git(["reset", "-q", "--mixed", code.base], in: folder)
        guard r.succeeded else { throw .failed(.commitWork, Words.Crossing.wipNotUndoneWindows(why: MacCrossingSide.why(r))) }
        return nil
    }

    public func undoUnnotedCommit(_ a: CrossingAgent) async throws(CrossingError) -> String? {
        let (folder, windows) = (try folder(a, .commitWork), windows)
        return try await UnnotedCommit(mark: UnnotedCommit.mark(a), place: "Windows", step: { .failed(.commitWork, $0) }) {
            await windows.git($0, in: folder)
        }.undo()
    }

    public func bringCode(_ a: CrossingAgent, _ code: CodeSnapshot) async throws(CrossingError) -> MacCheckout {
        let folder = try folder(a, .bringCode)
        return try await macSide.placeCode(a, code) { () async throws(CrossingError) -> CommandResult in
            try await fetchBundle(a, code, folder: folder)
        } orHas: {
            await hasNothingToCarry(a, folder: folder, branch: code.branch, from: .windows)
        }
    }

    func fetchBundle(_ a: CrossingAgent, _ code: CodeSnapshot, folder: String) async throws(CrossingError) -> CommandResult {
        let incoming = macSide.incomingRef(a)
        let here = await BridgeLog.probe(BridgeLog.noSuchObject) { await macSide.git(a, ["cat-file", "-e", "\(code.tip)^{commit}"]) }
        if here.succeeded {
            return await macSide.git(a, ["update-ref", incoming, code.tip])
        }
        let refs = await macSide.git(a, ["for-each-ref", "--format=%(objectname)", "refs/heads", "refs/remotes", "refs/tags"])
        var haves: [String] = []
        for line in refs.stdout.split(whereSeparator: \.isNewline).map(String.init) where MacCrossingSide.isSHA(line) && !haves.contains(line) {
            haves.append(line)
        }
        let remote = ".kiwibridge/\(a.sessionID).bundle"
        let made = await windows.bundle(folder: folder, branch: code.branch, haves: haves, to: remote)
        guard made.succeeded, MacCrossingSide.fields(made.stdout)["tip"] == [code.tip] else {
            _ = await windows.remove(remote)
            throw .failed(
                .bringCode,
                made.succeeded
                    ? Words.Crossing.wrongCommit(commit: "\(code.tip.prefix(10))")
                    : Words.Crossing.notPackedWindows(why: MacCrossingSide.why(made)))
        }
        let local = "\(scratch)/kb-\(a.sessionID).bundle"
        let got = await windows.download(remote, to: local, replace: true)
        _ = await windows.remove(remote)
        switch got {
        case .failure(let problem): throw .failed(.bringCode, Words.Crossing.codeNotCome(why: "\(problem)"))
        case .success(nil): throw .failed(.bringCode, Words.Crossing.packGone)
        case .success: break
        }
        defer { try? FileManager.default.removeItem(atPath: local) }
        let checked = await CodeBundle.check(local) { await macSide.git(a, $0, reading: $1) }
        guard checked.succeeded else { return checked }
        return await macSide.git(
            a, ["-c", "transfer.fsckObjects=true", "fetch", "--quiet", "--no-tags", local, "+refs/heads/\(code.branch):\(incoming)"])
    }

    public func undoBringCode(_ a: CrossingAgent, _ code: CodeSnapshot, _ was: MacCheckout) async throws(CrossingError) -> String? {
        try await macSide.undoBringCode(a, code, was)
    }

    public func moveToMac(_ file: CrossingFile) async throws(CrossingError) -> Bool {
        let step = CrossingStep.moveConversation
        if FileManager.default.fileExists(atPath: file.macPath), case .success(let there?) = await windows.info(file.windowsPath),
            there.sha256 == WindowsFiles.sha256(ofFile: file.macPath)
        {
            if file.kind == .conversation { _ = try await carryResults(file, .toMac) }
            if let problem = await windows.remove(file.windowsPath) { throw .failed(step, Words.Crossing.notErasedWindows(why: "\(problem)")) }
            return true
        }
        var replace = file.kind == .cursor || file.kind == .seen
        if file.kind == .conversation, FileManager.default.fileExists(atPath: file.macPath), try await conversationRelation(file) == .windowsAhead {
            replace = true
        }
        var added: [SideFile] = []
        if file.kind == .conversation, replace || !FileManager.default.fileExists(atPath: file.macPath) {
            added = try await carryResults(file, .toMac)
        }
        let got = await windows.download(file.windowsPath, to: file.macPath, replace: replace)
        if case .success(.some) = got {} else { await dropResults(file, added, after: .toMac) }
        switch got {
        case .failure(.exists): throw .failed(step, Words.Crossing.existsMac(path: file.macPath))
        case .failure(let problem): throw .failed(step, problem.description)
        case .success(nil):
            if file.optional { return false }
            throw .failed(step, Words.Crossing.fileGone)
        case .success: break
        }
        if file.kind == .conversation { return true }
        if let problem = await windows.remove(file.windowsPath) {
            try? FileManager.default.removeItem(atPath: file.macPath)
            throw .failed(step, Words.Crossing.undoneMac(why: "\(problem)"))
        }
        return true
    }

    public func moveToWindows(_ file: CrossingFile) async throws(CrossingError) -> Bool {
        let step = CrossingStep.moveConversation
        let fm = FileManager.default
        let there: WindowsFiles.RemoteFile?
        switch await windows.info(file.windowsPath) {
        case .failure(let problem): throw .failed(step, Words.Crossing.windowsUnseen(why: "\(problem)"))
        case .success(let remote): there = remote
        }
        guard fm.fileExists(atPath: file.macPath) else {
            if file.optional || there != nil { return false }
            throw .failed(step, Words.Crossing.missingMac(path: file.macPath))
        }
        if file.kind == .conversation {
            let relation = there == nil ? nil : try await conversationRelation(file)
            guard relation != .diverged else { throw .failed(step, Self.divergedWhy) }
            _ = try await carryResults(file, .toWindows, replacing: relation != .windowsAhead)
        }
        var uploaded = false
        if let there, there.sha256 != WindowsFiles.sha256(ofFile: file.macPath) {
            guard file.kind == .conversation else { throw .failed(step, Words.Crossing.otherOnWindows(path: file.windowsPath)) }
            switch try await conversationRelation(file) {
            case .macAhead?:
                if let problem = await windows.upload(file.macPath, to: file.windowsPath, replace: true) {
                    throw .failed(step, Words.Crossing.newerNotSent(why: "\(problem)"))
                }
            case .windowsAhead?, .same?:
                break
            case .diverged?:
                throw .failed(step, Self.divergedWhy)
            case nil:
                throw .failed(step, Words.Crossing.talkVanished)
            }
        } else if there == nil {
            if let problem = await windows.upload(file.macPath, to: file.windowsPath, replace: false) {
                throw .failed(step, Words.Crossing.notSent(why: "\(problem)"))
            }
            uploaded = true
        }
        try? fm.removeItem(atPath: file.macPath)
        if fm.fileExists(atPath: file.macPath) {
            if uploaded { _ = await windows.remove(file.windowsPath) }
            throw .failed(step, Words.Crossing.notErasedMac(path: file.macPath))
        }
        return true
    }

    public func startOnMac(_ a: CrossingAgent, prompt: String, options kept: [String]?) async throws(CrossingError) -> String {
        let tools = macSide.onMac(".claude/ccd-mcp.json")
        let mcpConfig = FileManager.default.fileExists(atPath: tools) ? tools : nil
        let options = kept ?? a.preset.map { SessionLaunch.options(for: $0, mcpConfig: mcpConfig, models: ClaudeModels.shared.list, on: .mac) } ?? []
        switch await macSessions.resume(SessionResume(sessionID: a.sessionID, folder: a.macFolder, message: prompt, options: options, name: a.sessionName)) {
        case .failure(let problem):
            throw .failed(.startOnMac, problem.description)
        case .success(let started) where started.isCopy:
            _ = await macSessions.stop(started.shortID)
            throw .failed(.startOnMac, Words.Crossing.copyOpened)
        case .success(let started):
            if started.tookOptions, let preset = a.preset {
                opened.remember(started, preset: preset)
            }
            return started.shortID
        }
    }

    public func aliveOnMac(_ a: CrossingAgent) async -> Bool? {
        let listed = await macSessions.list()
        if listed.problem != nil { return nil }
        return listed.sessions.contains { $0.sessionID == a.sessionID && $0.isAlive }
    }

    static var divergedWhy: String { Words.Crossing.diverged }

    public func conversationRelation(_ file: CrossingFile) async throws(CrossingError) -> ConversationRelation? {
        let step = CrossingStep.moveConversation
        let fm = FileManager.default
        guard let mac = fm.contents(atPath: file.macPath) else { return nil }
        let copy = fm.temporaryDirectory.appending(path: "kb-conversa-\(UUID().uuidString).jsonl").path
        defer { try? fm.removeItem(atPath: copy) }
        switch await windows.download(file.windowsPath, to: copy, replace: true) {
        case .failure(let problem): throw .failed(step, Words.Crossing.notComparedWhy(why: "\(problem)"))
        case .success(nil): return nil
        case .success: break
        }
        guard let there = fm.contents(atPath: copy) else { throw .failed(step, Words.Crossing.notCompared) }
        return ConversationRelation(mac: mac, windows: there)
    }

    static func twoAwake(on device: SessionDevice) -> String {
        Words.Crossing.stillRunsThere(computer: Words.place(device.label))
    }

    static func wokenAtTheEnd(on device: SessionDevice) -> String {
        Words.Crossing.wokenThere(computer: Words.place(device.label))
    }

    static func leftAsItWas(on device: SessionDevice, _ why: String) -> String {
        Words.Crossing.unseenThere(computer: Words.place(device.label), why: why)
    }

    static func keptInList(on device: SessionDevice) -> String {
        Words.Crossing.staysListed(computer: Words.place(device.label))
    }

    public func releaseWindows(_ a: CrossingAgent, _ code: CodeSnapshot) async -> [String] {
        guard let folder = a.windowsFolder else { return [Words.Crossing.talkStayedUnknown] }
        let listed = await session(a)
        if case .listed(let found?) = listed, found.isAlive {
            do { _ = try await stopAgent(a, takesOff: false) } catch { return [Self.twoAwake(on: .windows)] }
            return [Self.wokenAtTheEnd(on: .windows)]
        }
        if case .failed(let why) = listed { return [Self.leftAsItWas(on: .windows, why)] }
        async let talk = releaseConversation(a, folder: folder, listed)
        async let project = releaseProject(a, folder: folder, code)
        return await talk + project
    }

    private func releaseConversation(_ a: CrossingAgent, folder: String, _ listed: Lookup) async -> [String] {
        var warnings: [String] = []
        let conversation = Self.conversationPath(a, folder: folder)
        if let problem = await windows.remove(conversation) {
            warnings.append(Words.Crossing.talkStayedWindows(why: "\(problem)", path: conversation))
        }
        let talk = CrossingFile(kind: .conversation, windowsPath: conversation, macPath: macConversation(a))
        if let left = await leaveResults(talk, onWindows: true) { warnings.append(left) }
        switch listed {
        case .failed:
            break
        case .listed(let found?) where await windows.worksInWorktree(found):
            warnings.append(Self.keptInList(on: .windows))
        case .listed(let found?):
            if let shortID = found.shortID, let problem = await windows.removeJob(shortID) {
                warnings.append(Words.Crossing.listedWindows(why: "\(problem)"))
            }
        case .listed(nil):
            break
        }
        return warnings
    }

    private func releaseProject(_ a: CrossingAgent, folder: String, _ code: CodeSnapshot) async -> [String] {
        guard let wip = code.wip else { return [] }
        let now = try? await sha(["rev-parse", "HEAD"], in: folder, .releaseWindows)
        let parked = now == wip ? await windows.git(["update-ref", macSide.parkedRef(a), wip], in: folder) : CommandResult(exitCode: 1)
        let project = ProjectFolder(place: "Windows") { await windows.git($0, in: folder) }
        switch parked.succeeded ? await project.leave(code.base) : .notDone {
        case .asBefore: return []
        case .kept: return [project.stayed(a.handle)]
        case .notDone where now != nil && now != wip: return [project.committed(over: wip)]
        case .notDone: return [Words.Crossing.wipLeftWindows(commit: "\(wip.prefix(10))")]
        }
    }
}
