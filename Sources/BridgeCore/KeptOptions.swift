import Foundation

enum KeptOptions {
    enum State: Equatable {
        case missing
        case unread
        case saved(Data)
    }

    static let prefix = "kb-kept:"
    private static let alone: Set<String> = ["--dangerously-skip-permissions", "--strict-mcp-config"]
    private static let longestWord = 80
    static let windowsCommand = PowerShell.commandLine(windowsScript)
    private static let windowsScript = """
        $ErrorActionPreference = 'Stop'
        $ids = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String([Console]::In.ReadToEnd().Trim())) -split ','
        foreach ($id in $ids) {
          if ($id -cnotmatch '^[0-9a-f]{8}$') { continue }
          if (-not (Test-Path -LiteralPath (Join-Path $env:USERPROFILE ".claude\\jobs\\$id\\state.json"))) { [Console]::Out.Write('\(prefix)' + $id + " none`n"); continue }
          try { $j = Get-Content -LiteralPath (Join-Path $env:USERPROFILE ".claude\\jobs\\$id\\state.json") -Raw -Encoding UTF8 | ConvertFrom-Json } catch { continue }
          $o = [ordered]@{ respawnFlags = $j.respawnFlags }
          foreach ($n in $j.PSObject.Properties) { if ($n.Name -like '*worktree*' -or $n.Name -cin 'state', 'tempo', 'needs', 'detail', 'updatedAt') { $o[$n.Name] = $n.Value } }
          $t = ConvertTo-Json -InputObject $o -Compress -Depth 4
          [Console]::Out.Write('\(prefix)' + $id + ' ' + [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($t)) + "`n")
        }
        exit 0
        """

    static func read(_ data: Data, cwd: String, instructions: [String], on device: SessionDevice) -> [String]? {
        guard case .object(let job)? = JSONPiece(data), case .list(let pieces)? = job["respawnFlags"] else { return nil }
        let flags = pieces.compactMap(\.text)
        guard flags.count == pieces.count else { return nil }
        guard !hasWorktree(job), !inClaudeWorktree(cwd) else { return nil }
        return known(flags, instructions: instructions, on: device)
    }

    static func hasWorktree(_ state: State, cwd: String) -> Bool {
        if inClaudeWorktree(cwd) { return true }
        switch state {
        case .missing: return false
        case .unread: return true
        case .saved(let data):
            guard case .object(let job)? = JSONPiece(data) else { return true }
            return hasWorktree(job)
        }
    }

    private static func hasWorktree(_ job: [String: JSONPiece]) -> Bool {
        job.contains { $0.key.lowercased().contains("worktree") && $0.value != .null }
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
        guard case .object(let settings)? = JSONPiece(Data(text.utf8)) else { return false }
        return settings.allSatisfy { key, value in
            switch key {
            case "autoCompactWindow": return value.isWhole
            case "modelSettings":
                guard case .object(let models) = value else { return false }
                return models.allSatisfy { model, inside in
                    guard isWord(model), case .object(let inside) = inside else { return false }
                    return inside.allSatisfy { $0.key == "autoCompactWindow" && $0.value.isWhole }
                }
            case "hooks": return value == JSONPiece(Data(Preset.readHook(on: device).utf8))
            default: return false
            }
        }
    }
}

enum JSONPiece: Decodable, Equatable {
    case null
    case bool(Bool)
    case whole(Int)
    case number(Double)
    case text(String)
    case list([JSONPiece])
    case object([String: JSONPiece])

    init?(_ data: Data) {
        guard let piece = try? JSONDecoder().decode(JSONPiece.self, from: data) else { return nil }
        self = piece
    }

    init(from decoder: any Decoder) throws {
        let value = try decoder.singleValueContainer()
        if value.decodeNil() {
            self = .null
        } else if let bool = try? value.decode(Bool.self) {
            self = .bool(bool)
        } else if let whole = try? value.decode(Int.self) {
            self = .whole(whole)
        } else if let number = try? value.decode(Double.self) {
            self = .number(number)
        } else if let text = try? value.decode(String.self) {
            self = .text(text)
        } else if let list = try? value.decode([JSONPiece].self) {
            self = .list(list)
        } else {
            self = .object(try value.decode([String: JSONPiece].self))
        }
    }

    var text: String? { if case .text(let text) = self { text } else { nil } }
    var isWhole: Bool { if case .whole = self { true } else { false } }
}

public struct Stopped: Sendable {
    public var problems: [String: SessionError] = [:]
    public var awake: [BackgroundSession] = []
    public var mayWake: [BackgroundSession] = []
    public var unread: String?
}

extension BackgroundSessions {
    struct Kept: Sendable {
        var options: [String]?
        var left: LeftAt
    }

    func keptOptions(of sessions: [BackgroundSession]) async -> [String: [String]] {
        await kept(of: sessions).compactMapValues(\.options)
    }

    func kept(of sessions: [BackgroundSession]) async -> [String: Kept] {
        let known = sessions.filter { $0.sessionID != nil }
        let shortIDs = known.compactMap(\.shortID).filter(SessionAttach.isShortID)
        let instructions = config.instructions().filter { !$0.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
        let states = shortIDs.isEmpty ? [:] : await states(of: shortIDs)
        var kept: [String: Kept] = [:]
        for session in known {
            guard let id = session.sessionID else { continue }
            let state = session.shortID.flatMap { states[$0] }
            kept[id] = Kept(left: leftWhenParked(session, Self.lastMoment(state)))
            guard case .saved(let saved)? = state else { continue }
            kept[id]?.options = KeptOptions.read(saved, cwd: session.cwd, instructions: instructions, on: device)
        }
        return kept
    }

    func worksInWorktree(_ session: BackgroundSession) async -> Bool {
        guard let id = session.shortID, SessionAttach.isShortID(id) else { return true }
        return KeptOptions.hasWorktree(await states(of: [id])[id] ?? .unread, cwd: session.cwd)
    }

    func states(of ids: [String]) async -> [String: KeptOptions.State] {
        switch device {
        case .mac: return Dictionary(ids.map { ($0, savedHere($0)) }, uniquingKeysWith: { first, _ in first })
        case .windows:
            let job = Data((Data(ids.joined(separator: ",").utf8).base64EncodedString() + "\n").utf8)
            let result = await BridgeLog.$hidesOutput.withValue(true) {
                await bridge.ssh(bridge.config.windowsHost, KeptOptions.windowsCommand, stdin: job, timeout: config.listTimeout)
            }
            guard result.succeeded else { return [:] }
            let lines = result.stdout.split(whereSeparator: \.isNewline).filter { $0.hasPrefix(KeptOptions.prefix) }
            return Dictionary(
                lines.compactMap { line in
                    let words = line.dropFirst(KeptOptions.prefix.count).split(separator: " ")
                    guard words.count == 2 else { return nil }
                    if words[1] == "none" { return (String(words[0]), .missing) }
                    return (String(words[0]), Data(base64Encoded: String(words[1])).map(KeptOptions.State.saved) ?? .unread)
                }, uniquingKeysWith: { first, _ in first })
        }
    }

    private func savedHere(_ id: String) -> KeptOptions.State {
        do {
            return .saved(try Data(contentsOf: config.macJobs.appending(path: "\(id)/state.json")))
        } catch CocoaError.fileReadNoSuchFile {
            return .missing
        } catch {
            return .unread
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
            if comesBackWhole.contains(id) { _ = await remove(session) }
        }
        return problems
    }
}
