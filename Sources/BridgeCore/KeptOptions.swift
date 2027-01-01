import Foundation

enum KeptOptions {
    static let prefix = "kb-kept:"
    private static let alone: Set<String> = ["--dangerously-skip-permissions", "--strict-mcp-config"]
    private static let longestWord = 80

    static func read(_ data: Data, cwd: String, instructions: [String], on device: SessionDevice) -> [String]? {
        guard let job = try? JSONSerialization.jsonObject(with: data) as? [String: Any], let flags = job["respawnFlags"] as? [String] else { return nil }
        let hasWorktree = job.contains { $0.key.lowercased().contains("worktree") && !($0.value is NSNull) }
        guard !hasWorktree, !inClaudeWorktree(cwd) else { return nil }
        return known(flags, instructions: instructions, on: device)
    }

    static func inClaudeWorktree(_ cwd: String) -> Bool {
        cwd.replacing("\\", with: "/").contains("/.claude/worktrees/")
    }

    static func known(_ flags: [String], instructions: [String], on device: SessionDevice) -> [String]? {
        var kept: [String] = []
        var words = flags.makeIterator()
        while let flag = words.next() {
            if alone.contains(flag) {
                kept.append(flag)
                continue
            }
            guard let value = words.next() else { return nil }
            let isKnown: Bool
            switch flag {
            case "--name": continue
            case "--model", "--effort", "--permission-mode": isKnown = isWord(value)
            case "--tools": isKnown = value == PresetTools.leanList.joined(separator: ",")
            case "--mcp-config": isKnown = isBridgeMCP(value)
            case "--settings": isKnown = isBridgeSettings(value, on: device)
            case "--append-system-prompt": isKnown = instructions.contains { $0.trimmingCharacters(in: .whitespacesAndNewlines) == value }
            default: return nil
            }
            guard isKnown else { return nil }
            kept += [flag, value]
        }
        return kept
    }

    private static func isWord(_ value: String) -> Bool {
        !value.isEmpty && value.utf8.count <= longestWord && !value.hasPrefix("-")
            && value.allSatisfy { $0.isASCII && ($0.isLetter || $0.isNumber || "._-[]:/@".contains($0)) }
    }

    private static func isBridgeMCP(_ value: String) -> Bool {
        value.replacing("\\", with: "/").hasSuffix("/.claude/ccd-mcp.json") && !value.contains { "{\"\n".contains($0) }
    }

    private static func isBridgeSettings(_ text: String, on device: SessionDevice) -> Bool {
        guard let settings = object(text) else { return false }
        return settings.allSatisfy { key, value in
            switch key {
            case "autoCompactWindow": return value is Int
            case "modelSettings":
                guard let models = value as? [String: [String: Any]] else { return false }
                return models.allSatisfy { model, inside in isWord(model) && inside.allSatisfy { $0.key == "autoCompactWindow" && $0.value is Int } }
            case "hooks":
                guard let hook = object(Preset.readHook(on: device)) else { return false }
                return (value as? NSDictionary) == (hook as NSDictionary)
            default: return false
            }
        }
    }

    private static func object(_ text: String) -> [String: Any]? {
        (try? JSONSerialization.jsonObject(with: Data(text.utf8))) as? [String: Any]
    }
}

public struct Stopped: Sendable {
    public var problems: [String: SessionError] = [:]
    public var awake: [BackgroundSession] = []
    public var mayWake: [BackgroundSession] = []
    public var unread: String?
}

extension BackgroundSessions {
    func keptOptions(of sessions: [BackgroundSession]) async -> [String: [String]] {
        let sessions = sessions.filter { $0.sessionID != nil && $0.shortID.map(SessionAttach.isShortID) == true }
        guard !sessions.isEmpty else { return [:] }
        let instructions = config.instructions().filter { !$0.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
        let states = await states(of: sessions.compactMap(\.shortID))
        var kept: [String: [String]] = [:]
        for session in sessions {
            guard let id = session.sessionID, let state = session.shortID.flatMap({ states[$0] }) else { continue }
            kept[id] = KeptOptions.read(state, cwd: session.cwd, instructions: instructions, on: device)
        }
        return kept
    }

    private func states(of ids: [String]) async -> [String: Data] {
        switch device {
        case .mac:
            return Dictionary(
                ids.compactMap { id in (try? Data(contentsOf: config.macJobs.appending(path: "\(id)/state.json"))).map { (id, $0) } },
                uniquingKeysWith: { first, _ in first })
        case .windows:
            guard let job = Self.windowsJob(commandLine: "kept", folder: nil, kept: ids) else { return [:] }
            let result = await BridgeLog.$hidesOutput.withValue(true) {
                await bridge.ssh(bridge.config.windowsHost, Self.windowsCommand, stdin: job, timeout: config.listTimeout)
            }
            guard result.succeeded else { return [:] }
            let lines = result.stdout.split(whereSeparator: \.isNewline).filter { $0.hasPrefix(KeptOptions.prefix) }
            return Dictionary(
                lines.compactMap { line in
                    let words = line.dropFirst(KeptOptions.prefix.count).split(separator: " ")
                    guard words.count == 2, let state = Data(base64Encoded: String(words[1])) else { return nil }
                    return (String(words[0]), state)
                }, uniquingKeysWith: { first, _ in first })
        }
    }

    func stopAndTakeOff(_ open: [BackgroundSession], comesBackWhole: Set<String>) async -> Stopped {
        var stopped = Stopped()
        stopped.problems = await stopOnce(open, comesBackWhole: comesBackWhole)
        let ids = Set(open.compactMap(\.sessionID))
        var now = await list()
        let woken = now.sessions.filter { $0.isAlive && $0.sessionID.map(ids.contains) == true }
        if now.problem == nil, !woken.isEmpty {
            stopped.problems = await stopOnce(woken, comesBackWhole: comesBackWhole)
            now = await list()
        }
        stopped.unread = now.problem
        let listed = now.sessions.filter { $0.sessionID.map(ids.contains) == true }
        stopped.awake = listed.filter(\.isAlive)
        stopped.mayWake = listed.filter { !$0.isAlive }
        return stopped
    }

    private func stopOnce(_ open: [BackgroundSession], comesBackWhole: Set<String>) async -> [String: SessionError] {
        var problems: [String: SessionError] = [:]
        for session in open {
            guard let id = session.sessionID, let shortID = session.shortID else { continue }
            if session.isAlive, let error = await stop(shortID) {
                problems[id] = error
                continue
            }
            if comesBackWhole.contains(id) { _ = await remove(shortID) }
        }
        return problems
    }
}
