import Foundation

extension NativeCrossingOps {
    func macConversation(_ a: CrossingAgent) -> String {
        "\(macSide.onMac(".claude/projects"))/\(MacCrossingSide.claudeProjectFolder(a.macFolder))/\(a.sessionID).jsonl"
    }

    func macAlive(_ pid: Int) async -> Bool {
        await BridgeLog.probe(BridgeLog.notFound) {
            await macSide.local("/bin/ps", ["-p", String(pid), "-o", "comm="], timeout: .seconds(5))
        }.succeeded
    }

    static func trimmed(_ r: CommandResult) -> String { r.stdout.trimmingCharacters(in: .whitespacesAndNewlines) }

    public func returnPreflight(_ r: CrossingRecord) async throws(CrossingError) {
        let a = r.agent
        guard let folder = a.windowsFolder else { throw .refused("Não sei a pasta do agente no Windows.", twin: false) }
        let fm = FileManager.default
        for file in r.files where file.kind == .conversation && !fm.fileExists(atPath: file.macPath) {
            throw .refused("Não achei no Mac \(MacCrossingSide.what(file.kind)) do \(a.handle) (\(file.macPath)).", twin: false)
        }
        let branch = a.filesStay ? nil : try await macBranch(a)
        let talk = r.files.first { $0.kind == .conversation }
        async let there: Result<WindowsFiles.RemoteFile?, WindowsFiles.Problem> = if let talk { windows.info(talk.windowsPath) } else { .success(nil) }
        async let changes = windows.git(branch == nil ? ["--version"] : ["status", "--porcelain"], in: folder)
        async let otherRepo = branch == nil ? nil : sameRepoProblem(a, folder: folder, destination: "do Windows")
        async let tip: CommandResult? = if let branch { windows.git(["rev-parse", "-q", "--verify", "refs/heads/\(branch)"], in: folder) } else { nil }
        if let file = talk {
            switch await there {
            case .failure(let problem): throw .refused("Não consegui olhar o Windows: \(problem)", twin: false)
            case .success(.some): throw .refused("O Windows já tem \(MacCrossingSide.what(file.kind)) do \(a.handle): nunca duas cópias.", twin: false)
            case .success(nil): break
            }
        }
        let status = await changes
        if status.exitCode == WindowsCommands.folderMissing { throw .refused("A pasta \(folder) não existe mais no Windows.", twin: false) }
        guard let branch else { return }
        guard status.succeeded else { throw .refused("Não consegui olhar o Windows: \(MacCrossingSide.why(status))", twin: false) }
        let isReady = if Self.trimmed(status).isEmpty { true } else { await hasNothingToCarry(a, folder: folder, branch: branch, from: .mac) }
        guard isReady else {
            throw .refused("O repo no Windows (\(folder)) tem mudanças sem commit: o código que volta do Mac precisa de um checkout limpo.", twin: false)
        }
        if let why = await otherRepo { throw .refused(why, twin: false) }
        guard let theirs = await tip, theirs.succeeded else { return }
        let sha = Self.trimmed(theirs)
        guard MacCrossingSide.isSHA(sha) else { throw .refused("Não consegui ler o branch \(branch) no Windows.", twin: false) }
        let behind = await macSide.git(a, ["merge-base", "--is-ancestor", sha, "refs/heads/\(branch)"])
        switch behind.exitCode {
        case 0: return
        case 1, 128: throw .refused(MacCrossingSide.windowsAhead(branch), twin: false)
        default: throw .refused("Não consegui comparar o branch \(branch) do Windows com o do Mac: \(MacCrossingSide.why(behind))", twin: false)
        }
    }

    func macBranch(_ a: CrossingAgent) async throws(CrossingError) -> String {
        let head = await macSide.git(a, ["symbolic-ref", "-q", "--short", "HEAD"])
        let branch = Self.trimmed(head)
        guard head.succeeded, MacCrossingSide.isBranch(branch) else {
            throw .refused("O projeto no Mac não está num branch (HEAD solto): ponha num branch antes de mandar.", twin: false)
        }
        return branch
    }

    public func pauseOnMac(_ r: CrossingRecord, takesOff: Bool) async throws(CrossingError) -> Bool {
        try await paused(r.agent)
        guard takesOff else { return true }
        for _ in 0..<2 {
            let listed = await macSessions.list()
            guard listed.problem == nil else { return true }
            guard let found = listed.sessions.first(where: { $0.sessionID == r.agent.sessionID }) else { return false }
            if found.isAlive { try await paused(r.agent) }
            _ = await macSessions.remove(found)
        }
        let listed = await macSessions.list()
        return listed.problem != nil || listed.sessions.contains { $0.sessionID == r.agent.sessionID }
    }

    private func paused(_ a: CrossingAgent) async throws(CrossingError) {
        let listed = await macSessions.list()
        if let problem = listed.problem { throw .failedBack(.stopOnMac, problem) }
        if let found = listed.sessions.first(where: { $0.sessionID == a.sessionID }), let pid = found.pid {
            guard let shortID = found.shortID else { throw .failedBack(.stopOnMac, "a lista do Mac não trouxe o id curto do agente") }
            if let problem = await macSessions.stop(shortID) { throw .failedBack(.stopOnMac, problem.description) }
            var gone = false
            for _ in 0..<stopTries {
                let now = await macSessions.list().sessions.first { $0.sessionID == a.sessionID }
                if now?.isAlive != true, await !macAlive(pid) {
                    gone = true
                    break
                }
                if Task.isCancelled { throw .cancelled }
                try? await Task.sleep(for: stopStep)
            }
            guard gone else { throw .failedBack(.stopOnMac, "o Claude do \(a.handle) não fechou no Mac (processo \(pid))") }
        }
        try await macSide.pauseOnMac(a)
    }

    public func commitOnMac(_ a: CrossingAgent) async throws(CrossingError) -> CodeSnapshot { try await macSide.commitOnMac(a) }

    public func undoUnnotedCommitOnMac(_ a: CrossingAgent) async throws(CrossingError) -> String? { try await macSide.undoUnnotedCommit(a) }

    public func undoCommitOnMac(_ a: CrossingAgent, _ code: CodeSnapshot) async throws(CrossingError) {
        try await macSide.undoCommitOnMac(a, code)
    }

    func deliver(_ a: CrossingAgent, _ code: CodeSnapshot, folder: String, into ref: String) async throws(CrossingError) {
        let there = await BridgeLog.probe(BridgeLog.noSuchObject) {
            await windows.git(["cat-file", "-e", "\(code.tip)^{commit}"], in: folder)
        }
        if there.succeeded {
            let made = await windows.git(["update-ref", ref, code.tip], in: folder)
            guard made.succeeded else { throw .failedBack(.sendCode, MacCrossingSide.why(made)) }
            return
        }
        guard Self.trimmed(await macSide.git(a, ["rev-parse", "refs/heads/\(code.branch)"])) == code.tip else {
            throw .failedBack(.sendCode, "o branch \(code.branch) do Mac andou depois do commit da volta")
        }
        let refs = await windows.git(["for-each-ref", "--format=%(objectname)", "refs/heads", "refs/remotes", "refs/tags"], in: folder)
        var not: [String] = []
        for sha in Set(refs.stdout.split(whereSeparator: \.isNewline).map(String.init)).sorted()
        where not.count < 50 && MacCrossingSide.isSHA(sha) {
            let known = await BridgeLog.probe(BridgeLog.noSuchObject) { await macSide.git(a, ["cat-file", "-e", "\(sha)^{commit}"]) }
            if known.succeeded { not.append("^\(sha)") }
        }
        let local = "\(scratch)/kb-\(a.sessionID)-volta.bundle"
        let fm = FileManager.default
        try? fm.removeItem(atPath: local)
        let made = await macSide.git(a, ["bundle", "create", local, "refs/heads/\(code.branch)"] + not, timeout: .seconds(300))
        guard made.succeeded else {
            try? fm.removeItem(atPath: local)
            throw .failedBack(.sendCode, "não consegui empacotar o código no Mac: \(MacCrossingSide.why(made))")
        }
        let remote = ".kiwibridge/\(a.sessionID)-volta.bundle"
        let sent = await windows.upload(local, to: remote, replace: true)
        try? fm.removeItem(atPath: local)
        if let sent { throw .failedBack(.sendCode, "o código não chegou ao Windows: \(sent)") }
        let fetched = await windows.fetchBundle(folder: folder, bundle: remote, branch: code.branch, into: ref)
        _ = await windows.remove(remote)
        guard fetched.succeeded else { throw .failedBack(.sendCode, "não consegui levar o código pro Windows: \(MacCrossingSide.why(fetched))") }
    }

    public func sendCode(_ a: CrossingAgent, _ code: CodeSnapshot) async throws(CrossingError) -> MacCheckout {
        guard let folder = a.windowsFolder else { throw .failedBack(.sendCode, "não sei a pasta do agente no Windows") }
        let inRef = macSide.incomingRef(a)
        func g(_ arguments: [String]) async -> CommandResult { await windows.git(arguments, in: folder) }
        func drop(_ why: String) async -> CrossingError {
            _ = await g(["update-ref", "-d", inRef])
            return .failedBack(.sendCode, why)
        }

        try await deliver(a, code, folder: folder, into: inRef)
        guard Self.trimmed(await g(["rev-parse", "-q", "--verify", inRef])) == code.tip else { throw await drop("o código não chegou inteiro no Windows") }
        let symbolic = await g(["symbolic-ref", "-q", "HEAD"])
        let head = Self.trimmed(symbolic.succeeded ? symbolic : await g(["rev-parse", "HEAD"]))
        let before = await g(["rev-parse", "-q", "--verify", "refs/heads/\(code.branch)"])
        let was = MacCheckout(head: head, branchWas: before.succeeded ? Self.trimmed(before) : nil)
        guard MacCrossingSide.isCheckout(was) else { throw await drop("saída inesperada do git no Windows") }
        if let earlier = was.branchWas, await g(["merge-base", "--is-ancestor", earlier, code.tip]).exitCode != 0 {
            throw await drop(MacCrossingSide.windowsAhead(code.branch))
        }
        let status = await g(["status", "--porcelain"])
        guard status.succeeded, Self.trimmed(status).isEmpty else {
            let why = await drop("o repo no Windows ganhou mudanças sem commit no meio da volta")
            guard status.succeeded, let untouched = was.untouched(by: code),
                await hasNothingToCarry(a, folder: folder, branch: code.branch, from: .mac)
            else { throw why }
            return untouched
        }

        var steps: [[String]] = [["checkout", "-q", "-B", code.branch, code.tip]]
        if code.wip != nil { steps.append(["reset", "-q", "--mixed", code.base]) }
        steps.append(["update-ref", "-d", inRef])
        for args in steps {
            let r = await g(args)
            if !r.succeeded {
                let undone = await ProjectFolder.saying { () async throws(CrossingError) in try await undoSendCode(a, code, was) }
                throw .failedBack(.sendCode, "git \(args[0]) falhou no Windows: \(MacCrossingSide.why(r))\(undone)")
            }
        }
        return was
    }

    public func undoSendCode(_ a: CrossingAgent, _ code: CodeSnapshot, _ was: MacCheckout) async throws(CrossingError) -> String? {
        guard let folder = a.windowsFolder, MacCrossingSide.isCheckout(was) else {
            throw .failedBack(.sendCode, "não sei como o repo do Windows estava")
        }
        guard was.isUntouched != true else { return nil }
        let kept: String?
        do { kept = try await ProjectFolder(place: "Windows") { await windows.git($0, in: folder) }.keepBeforeUndoing(a, code, was) } catch {
            throw .failedBack(.sendCode, "não desfiz o código no Windows, pra não apagar nada: \(error.why)")
        }
        let branchRef = "refs/heads/\(code.branch)"
        var steps: [[String]] = [["reset", "-q", "--hard"]]
        if was.head == branchRef {
            if let before = was.branchWas { steps.append(["reset", "-q", "--hard", before]) }
        } else {
            steps.append(
                was.head.hasPrefix("refs/heads/")
                    ? ["checkout", "-q", "-f", String(was.head.dropFirst("refs/heads/".count))] : ["checkout", "-q", "-f", "--detach", was.head])
            steps.append(was.branchWas.map { ["update-ref", branchRef, $0] } ?? ["update-ref", "-d", branchRef])
        }
        var problems: [String] = []
        for args in steps {
            let r = await windows.git(args, in: folder)
            if !r.succeeded { problems.append("git \(args[0]): \(MacCrossingSide.why(r))") }
        }
        _ = await windows.git(["update-ref", "-d", macSide.incomingRef(a)], in: folder)
        if !problems.isEmpty {
            throw .failedBack(
                .sendCode, ProjectFolder.joined("não consegui pôr o repo do Windows como estava: \(problems.joined(separator: "; "))", kept))
        }
        return kept
    }

    public func sendToWindows(_ file: CrossingFile) async throws(CrossingError) -> Bool {
        guard file.kind == .conversation else { return try await moveToWindows(file) }
        let step = CrossingStep.moveConversation
        guard FileManager.default.fileExists(atPath: file.macPath) else { throw .failed(step, "não achei no Mac pra levar: \(file.macPath)") }
        switch await windows.info(file.windowsPath) {
        case .failure(let problem): throw .failed(step, "não consegui olhar o Windows: \(problem)")
        case .success(nil): break
        case .success(.some):
            switch try await conversationRelation(file) {
            case .same?, .macAhead?, nil: break
            case .windowsAhead?, .diverged?: throw .failed(step, "já existe no Windows: \(file.windowsPath)")
            }
        }
        let added = try await carryResults(file, .toWindows)
        do throws(CrossingError) {
            return try await sendConversation(file, step)
        } catch {
            await dropResults(file, added, after: .toWindows)
            throw error
        }
    }

    private func sendConversation(_ file: CrossingFile, _ step: CrossingStep) async throws(CrossingError) -> Bool {
        switch await windows.upload(file.macPath, to: file.windowsPath, replace: false) {
        case nil: return true
        case .exists?:
            switch try await conversationRelation(file) {
            case .same?: return true
            case .macAhead?:
                if let problem = await windows.upload(file.macPath, to: file.windowsPath, replace: true) {
                    throw .failed(step, "não consegui levar ao Windows: \(problem)")
                }
                return true
            default: throw .failed(step, "já existe no Windows: \(file.windowsPath)")
            }
        case let problem?: throw .failed(step, "não consegui levar ao Windows: \(problem)")
        }
    }

    public func startOnWindows(_ a: CrossingAgent) async throws(CrossingError) {
        guard let preset = a.preset else { throw .failedBack(.startOnWindows, "não sei o preset do \(a.handle)") }
        guard let folder = a.windowsFolder else { throw .failedBack(.startOnWindows, "não sei a pasta do agente no Windows") }
        let options = SessionLaunch.options(for: preset, mcpConfig: nil, models: .namedByFamily, on: .windows)
        switch await windows.resume(SessionResume(sessionID: a.sessionID, folder: folder, message: a.returnPrompt, options: options, name: a.sessionName)) {
        case .failure(let problem):
            throw .failedBack(.startOnWindows, problem.description)
        case .success(let started) where started.isCopy:
            _ = await windows.stop(started.shortID)
            throw .failedBack(.startOnWindows, "o Claude abriu uma cópia da conversa no Windows em vez de retomar a mesma")
        case .success:
            return
        }
    }

    public func stopOnWindows(_ a: CrossingAgent) async throws(CrossingError) {
        do { _ = try await stopAgent(a, takesOff: true) } catch { throw .failedBack(.startOnWindows, error.description) }
    }

    public func finishReturn(_ a: CrossingAgent, _ code: CodeSnapshot) async -> [String] {
        let listed = await macSessions.list()
        if let problem = listed.problem { return [Self.leftAsItWas(on: .mac, problem)] }
        let found = listed.sessions.first { $0.sessionID == a.sessionID }
        if found?.isAlive == true {
            do { try await paused(a) } catch { return [Self.twoAwake(on: .mac)] }
            return [Self.wokenAtTheEnd(on: .mac)]
        }
        var warnings: [String] = []
        let fm = FileManager.default
        let conversation = macConversation(a)
        try? fm.removeItem(atPath: conversation)
        if fm.fileExists(atPath: conversation) { warnings.append("A conversa ficou também no Mac: apague \(conversation).") }
        if let folder = a.windowsFolder {
            let talk = CrossingFile(kind: .conversation, windowsPath: Self.conversationPath(a, folder: folder), macPath: conversation)
            if let left = await leaveResults(talk, onWindows: false) { warnings.append(left) }
        }

        if let found, await macSessions.worksInWorktree(found) {
            warnings.append(Self.keptInList(on: .mac))
        } else if let shortID = found?.shortID, BackgroundSessions.isValidShortID(shortID) {
            let job = macSide.onMac(".claude/jobs/\(shortID)")
            try? fm.removeItem(atPath: job)
            if fm.fileExists(atPath: job) { warnings.append("O agente continua na lista do Mac: apague \(job).") }
        }

        if let wip = code.wip {
            let head = Self.trimmed(await macSide.git(a, ["rev-parse", "HEAD"]))
            let park = head == wip ? await macSide.git(a, ["update-ref", macSide.parkedRef(a), wip]) : CommandResult(exitCode: 1)
            let project = ProjectFolder(place: "Mac") { await macSide.git(a, $0) }
            switch park.succeeded ? await project.leave(code.base) : .notDone {
            case .asBefore: break
            case .kept: warnings.append(project.stayed(a.handle))
            case .notDone where MacCrossingSide.isSHA(head) && head != wip: warnings.append(project.committed(over: wip))
            case .notDone: warnings.append("O commit WIP da volta ficou no branch \(code.branch) do Mac (\(wip.prefix(10))).")
            }
        }
        if !a.filesStay, let folder = a.windowsFolder,
            await windows.git(["rev-parse", "-q", "--verify", macSide.parkedRef(a)], in: folder).succeeded,
            !(await windows.git(["update-ref", "-d", macSide.parkedRef(a)], in: folder).succeeded)
        {
            warnings.append("Não apaguei a \(macSide.parkedRef(a)) no Windows.")
        }
        return warnings
    }
}
