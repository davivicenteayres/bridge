import Foundation

extension BackgroundSession {
    public enum Shown: Sendable, Equatable {
        case ready, working, waiting, needsYou, leftWaiting, asleep, stopped, failed, unknown

        public var title: String {
            switch self {
            case .ready: Words.AgentStates.ready
            case .working: Words.AgentStates.working
            case .waiting: Words.AgentStates.waiting
            case .needsYou: Words.AgentStates.needsYou
            case .leftWaiting: Words.AgentStates.leftWaiting
            case .asleep: Words.AgentStates.asleep
            case .stopped: Words.AgentStates.stopped
            case .failed: Words.AgentStates.failed
            case .unknown: Words.AgentStates.unknown
            }
        }
    }

    public var shown: Shown {
        switch state {
        case .failed: .failed
        case .stopped: .stopped
        case .fresh: isAlive ? .ready : .asleep
        case .working: isAlive ? .working : .asleep
        case .blocked: isAlive ? .needsYou : .leftWaiting
        case .done: isAlive ? .waiting : .asleep
        case .other, nil: .unknown
        }
    }

    public var label: String {
        if let name, !name.isEmpty { return name }
        return shortID ?? Words.OpeningRefused.nameless
    }

    public var folderName: String {
        let parts = cwd.split(whereSeparator: { $0 == "/" || $0 == "\\" })
        return parts.last.map(String.init) ?? cwd
    }

    public var rowID: String {
        sessionID ?? shortID ?? "\(label)\n\(cwd)\n\(startedAt?.timeIntervalSince1970 ?? 0)"
    }

    public var attachID: String? {
        guard kind == .background, let shortID, SessionAttach.isShortID(shortID) else { return nil }
        return shortID
    }
}

public enum SessionAttach {
    public enum Failure: Error, Sendable, Equatable, CustomStringConvertible {
        case notASession
        case notWritten(String)

        public var description: String {
            switch self {
            case .notASession: Words.ToTerminalOnMac.notASession
            case .notWritten(let why): Words.ToTerminalOnMac.notWritten(why: why)
            }
        }
    }

    public static var defaultFolder: URL {
        URL.applicationSupportDirectory.appending(path: "KiwiBridge/abrir")
    }

    public static func isShortID(_ text: String) -> Bool {
        text.wholeMatch(of: /[0-9a-f]{8}/) != nil
    }

    public static func command(id: String) -> String? {
        isShortID(id) ? "claude attach \(id)" : nil
    }

    public static func macScript(claudePath: String, id: String) -> String? {
        guard isShortID(id) else { return nil }
        return "#!/bin/zsh\nexec \(Preset.singleQuoted(claudePath)) attach \(id)\n"
    }

    public static func write(claudePath: String, id: String, in folder: URL = defaultFolder, now: Date = Date()) -> Result<URL, Failure> {
        guard let script = macScript(claudePath: claudePath, id: id) else { return .failure(.notASession) }
        return save(script, as: "\(id).command", in: folder, now: now)
    }

    static func save(_ script: String, as name: String, in folder: URL, now: Date = Date()) -> Result<URL, Failure> {
        let files = FileManager.default
        let file = folder.appending(path: name)
        do {
            try files.createDirectory(at: folder, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
            try files.setAttributes([.posixPermissions: 0o700], ofItemAtPath: folder.path)
            forgetOld(in: folder, before: now.addingTimeInterval(-keep))
            try Data(script.utf8).write(to: file, options: .atomic)
            try files.setAttributes([.posixPermissions: 0o700], ofItemAtPath: file.path)
            return .success(file)
        } catch {
            return .failure(.notWritten(error.localizedDescription))
        }
    }

    static let keep: TimeInterval = 24 * 60 * 60

    static func forgetOld(in folder: URL, before limit: Date) {
        let files = FileManager.default
        let found = (try? files.contentsOfDirectory(at: folder, includingPropertiesForKeys: [.contentModificationDateKey])) ?? []
        for file in found where file.pathExtension == "command" {
            let changed = (try? file.resourceValues(forKeys: [.contentModificationDateKey]))?.contentModificationDate
            if let changed, changed < limit { try? files.removeItem(at: file) }
        }
    }
}
