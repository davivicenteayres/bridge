import Foundation
import Synchronization
import os

public enum LogArea: String, Sendable, CaseIterable {
    case sessoes, ponte, windows, assentos, pedidos, app, elo
}

public enum LogLevel: String, Sendable {
    case debug, info, error
}

public struct LogContext: Sendable {
    public var area: LogArea
    public var text: String
    public var arguments: [String]

    public init(_ area: LogArea, _ text: String, arguments: [String] = []) {
        self.area = area
        self.text = text
        self.arguments = arguments
    }
}

public struct BridgeLog: Sendable {
    public static let subsystem = "com.kiwiinit.kiwibridge"

    @TaskLocal public static var context: LogContext?

    @TaskLocal public static var routine = false

    @TaskLocal public static var expected: Set<Int32> = []
    @TaskLocal static var hidesOutput = false

    public static let notFound: Set<Int32> = [1]
    public static let noSuchObject: Set<Int32> = [1, 128]

    public static func probe<T: Sendable>(_ codes: Set<Int32>, _ body: () async -> T) async -> T {
        await $expected.withValue(codes) { await body() }
    }

    public static func doing<T: Sendable>(_ area: LogArea, _ text: String, arguments: [String] = [], _ body: () async -> T) async -> T {
        await $context.withValue(LogContext(area, text, arguments: arguments)) { await body() }
    }

    private static let active = Mutex<BridgeLog?>(nil)

    public static var current: BridgeLog? { active.withLock { $0 } }

    public static func start(_ log: BridgeLog) {
        active.withLock { $0 = log }
    }

    public static func startForTool(_ name: String) {
        guard ProcessInfo.processInfo.environment["KIWIBRIDGE_NO_LOG"] == nil else { return }
        start(BridgeLog(file: LogFile()))
        let arguments = CommandLine.arguments.dropFirst().joined(separator: " ")
        write(.info, .app, arguments.isEmpty ? "\(name) começou" : "\(name) começou: \(arguments)")
    }

    public static func write(_ level: LogLevel, _ area: LogArea, _ text: String) {
        current?.write(level, area, text)
    }

    public let file: LogFile?
    public let toSystem: Bool
    public let home: String

    public init(file: LogFile?, toSystem: Bool = true, home: String = NSHomeDirectory()) {
        self.file = file
        self.toSystem = toSystem
        self.home = home
    }

    public func write(_ level: LogLevel, _ area: LogArea, _ text: String) {
        let clean = LogText.scrub(text, home: home)
        if toSystem {
            let logger = Logger(subsystem: Self.subsystem, category: area.rawValue)
            switch level {
            case .debug: logger.debug("\(clean, privacy: .public)")
            case .info: logger.info("\(clean, privacy: .public)")
            case .error: logger.error("\(clean, privacy: .public)")
            }
        }
        guard level != .debug || !Self.routine else { return }
        file?.append("\(LogFile.stamp(Date())) \(level.rawValue) \(area.rawValue): \(clean)")
    }

    public func command(
        _ executable: String, _ arguments: [String], hadInput: Bool, result: CommandResult, elapsed: Duration
    ) {
        let context = Self.context
        let area = context?.area ?? LogArea.forCommand(executable)
        let line = context?.text ?? LogText.command(executable, arguments, home: home)
        let input = hadInput ? " (com entrada)" : ""
        let time = LogText.duration(elapsed)
        if result.succeeded {
            write(.debug, area, "\(line)\(input) → 0 em \(time)")
            return
        }
        let reason = Self.hidesOutput ? nil : LogText.reason(result.stderr, arguments: arguments + (context?.arguments ?? []))
        let why = reason.map { ": \($0)" } ?? ""
        if !result.timedOut, Self.expected.contains(result.exitCode) {
            write(.debug, area, "\(line)\(input) → \(result.exitCode) em \(time) (esperado)\(why)")
            return
        }
        let end = result.timedOut ? "passou do tempo" : "saiu com \(result.exitCode)"
        write(.error, area, "\(line)\(input) → \(end) em \(time)\(why)")
    }
}

extension LogArea {
    public static func forCommand(_ executable: String) -> LogArea {
        switch (executable as NSString).lastPathComponent {
        case "ssh", "scp": .windows
        case "kiwi", "kiwi.exe": .assentos
        case "claude", "claude.exe": .sessoes
        case "git": .ponte
        default: .app
        }
    }
}

public enum LogText {
    public static func scrub(_ text: String, home: String) -> String {
        var out = homeRelative(text, home: home)
        out = out.replacing(#/[A-Za-z]:(?:\\\\|\\/|/|\\)(?i:users)(?:\\\\|\\/|/|\\)[^/\\":*?<>|\r\n\t]*[^/\\":*?<>|\r\n\t ]/#) { _ in
            "%USERPROFILE%"
        }
        out = out.replacing(
            #/((?:^|[^A-Za-z0-9_.\-\\/])(?:\\/|/)(?:(?:mnt|cygdrive)(?:\\/|/))?[A-Za-z])((?:\\/|/)(?i:users)(?:\\\\|\\/|/|\\))[^/\\":*?<>|\r\n\t]*[^/\\":*?<>|\r\n\t ]/#
        ) { "\($0.output.1)\($0.output.2)‹pessoa›" }
        out = out.replacing(
            #/((?:^|[^A-Za-z0-9_.\-\\/])/*)((?:\\/|/)(?:(?i:users)(?:\\\\|\\/|/|\\)(?!(?i:shared)(?:[/\\"':*?<>|\s]|$))|(?i:home)(?:\\\\|\\/|/|\\)))[^/\\":*?<>|'\s]+/#
        ) { "\($0.output.1)\($0.output.2)‹pessoa›" }
        out = out.replacing(
            #/(^|[^A-Za-z0-9_.\-\\/])((?:\\\\|\\)(?i:users|home)(?:\\\\|\\/|/|\\))[^/\\":*?<>|\r\n\t]*[^/\\":*?<>|\r\n\t ]/#
        ) { "\($0.output.1)\($0.output.2)‹pessoa›" }
        out = out.replacing(/[A-Za-z0-9_\-+\/=.]{20,}/) { match in
            let text = String(match.output)
            if looksLikeSecret(text) { return "‹\(text.count) caracteres›" }
            return text.replacing(/[A-Za-z0-9_\-+=]{20,}/) { piece in
                let part = String(piece.output)
                return looksLikeSecret(part) ? "‹\(part.count) caracteres›" : part
            }
        }
        return out
    }

    static func looksLikeSecret(_ text: String) -> Bool {
        if isSessionID(text) { return false }
        if text.wholeMatch(of: /[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}=*\.?/) != nil { return true }
        let digits = text.count(where: \.isNumber)
        let upper = text.count(where: \.isUppercase)
        let lower = text.count(where: \.isLowercase)
        if !text.contains("/"), !text.contains(".") { return digits > 0 && upper + lower > 0 }
        return digits >= 2 && upper >= 3 && lower >= 3 && Double(upper) >= Double(upper + lower) * 0.2
    }

    public static func homeRelative(_ text: String, home: String) -> String {
        guard home.count > 1 else { return text }
        let base = home.hasSuffix("/") || home.hasSuffix("\\") ? String(home.dropLast()) : home
        let forms = [base.replacing("/", with: "\\/"), base.replacing("\\", with: "\\\\"), base]
        return forms.reduce(text) { out, form in
            let pattern = NSRegularExpression.escapedPattern(for: form) + #"(?=$|[/\\"':*?<>|\s])"#
            guard let regex = try? NSRegularExpression(pattern: pattern, options: [.caseInsensitive]) else {
                return out.replacingOccurrences(of: form, with: "~", options: .caseInsensitive)
            }
            return regex.stringByReplacingMatches(in: out, range: NSRange(out.startIndex..., in: out), withTemplate: "~")
        }
    }

    public static func command(_ executable: String, _ arguments: [String], home: String) -> String {
        var parts = [(executable as NSString).lastPathComponent]
        var words = 0
        var sawFlag = false
        let opens = arguments.contains("--bg")
        for (at, argument) in arguments.enumerated() {
            if opens, at == arguments.count - 1, !isFlag(argument) {
                parts.append("‹\(argument.count)›")
            } else if isFlag(argument) {
                parts.append(argument.contains("=") ? "\(argument.prefix { $0 != "=" })=‹…›" : argument)
                sawFlag = true
            } else if !sawFlag, words < 3, isWord(argument) {
                parts.append(argument)
                words += 1
            } else if isSessionID(argument) {
                parts.append(argument)
            } else if isPath(argument) {
                parts.append(homeRelative(argument, home: home))
            } else {
                parts.append("‹\(argument.count)›")
            }
        }
        return parts.joined(separator: " ")
    }

    public static func duration(_ elapsed: Duration) -> String {
        let seconds = elapsed.seconds
        if seconds < 1 { return "\(Int((seconds * 1000).rounded())) ms" }
        return String(format: "%.1f s", seconds)
    }

    public static func firstLine(_ text: String) -> String? {
        let line = text.split(whereSeparator: \.isNewline).first.map { String($0.prefix(200)) }
        return line.flatMap { $0.trimmingCharacters(in: .whitespaces).isEmpty ? nil : $0 }
    }

    static let echoWindow = 12

    static func reason(_ stderr: String, arguments: [String]) -> String? {
        guard let line = firstLine(stderr) else { return nil }
        return arguments.contains { echoes($0, in: line) } ? "‹motivo com um argumento, \(line.count) caracteres›" : line
    }

    static func echoes(_ argument: String, in line: String) -> Bool {
        guard !isFlag(argument), !isPath(argument), !isSessionID(argument) else { return false }
        let words = Array(argument)
        guard words.count > echoWindow else { return words.count == echoWindow && line.contains(argument) }
        let said = Array(line)
        guard said.count >= echoWindow else { return false }
        let windows = Set((0...(said.count - echoWindow)).map { String(said[$0..<($0 + echoWindow)]) })
        return (0...(words.count - echoWindow)).contains { windows.contains(String(words[$0..<($0 + echoWindow)])) }
    }

    static func isFlag(_ s: String) -> Bool {
        s.wholeMatch(of: /--?[A-Za-z][A-Za-z0-9-]{0,40}(=.*)?/) != nil
    }

    static func isWord(_ s: String) -> Bool {
        s.wholeMatch(of: /[a-z]{2,16}(-[a-z]{2,16})?/) != nil
    }

    static func isSessionID(_ s: String) -> Bool {
        s.wholeMatch(of: /[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/) != nil
    }

    static func isPath(_ s: String) -> Bool {
        (s.hasPrefix("/") || s.hasPrefix("~/")) && s.count <= 300 && !s.contains(where: \.isWhitespace) && !s.contains("..")
    }
}

public final class LogFile: Sendable {
    public let url: URL
    public let maxBytes: Int
    public let keep: Int
    public let maxAge: TimeInterval
    private let state = Mutex<(handle: FileHandle?, bytes: Int, opened: Date?)>((nil, 0, nil))

    public static var standardFolder: URL {
        FileManager.default.homeDirectoryForCurrentUser.appending(path: "Library/Logs/Bridge", directoryHint: .isDirectory)
    }

    public init(folder: URL = LogFile.standardFolder, maxBytes: Int = 2_000_000, keep: Int = 3, maxAge: TimeInterval = 86_400) {
        self.url = folder.appending(path: "bridge.log")
        self.maxBytes = maxBytes
        self.keep = keep
        self.maxAge = maxAge
    }

    public var folder: URL { url.deletingLastPathComponent() }

    public func append(_ line: String, now: Date = Date()) {
        let data = Data((line + "\n").utf8)
        state.withLock { s in
            if s.handle == nil { open(&s, now: now) }
            if let opened = s.opened, s.bytes + data.count > maxBytes || now.timeIntervalSince(opened) > maxAge {
                try? s.handle?.close()
                s.handle = nil
                rotate()
                open(&s, now: now)
            }
            guard let handle = s.handle else { return }
            do {
                try handle.write(contentsOf: data)
                s.bytes += data.count
            } catch {
                // A full disk or a removed folder must not stop the app: the line is lost, the next one reopens.
                try? handle.close()
                s.handle = nil
            }
        }
    }

    private func open(_ s: inout (handle: FileHandle?, bytes: Int, opened: Date?), now: Date) {
        let fm = FileManager.default
        try? fm.createDirectory(at: folder, withIntermediateDirectories: true)
        let values = try? url.resourceValues(forKeys: [.fileSizeKey, .creationDateKey])
        s.bytes = values?.fileSize ?? 0
        s.opened = values?.creationDate ?? now
        let fd = Darwin.open(url.path, O_WRONLY | O_APPEND | O_CREAT | O_CLOEXEC, 0o600)
        s.handle = fd < 0 ? nil : FileHandle(fileDescriptor: fd, closeOnDealloc: true)
    }

    private func rotate() {
        let fm = FileManager.default
        func old(_ n: Int) -> URL { folder.appending(path: "bridge.\(n).log") }
        try? fm.removeItem(at: old(keep))
        for n in stride(from: keep - 1, through: 1, by: -1) where fm.fileExists(atPath: old(n).path) {
            try? fm.moveItem(at: old(n), to: old(n + 1))
        }
        try? fm.moveItem(at: url, to: old(1))
    }

    public var files: [URL] {
        [url]
            + (1...max(keep, 1)).map { folder.appending(path: "bridge.\($0).log") }
            .filter { FileManager.default.fileExists(atPath: $0.path) }
    }

    static func stamp(_ date: Date) -> String {
        date.formatted(.iso8601.year().month().day().time(includingFractionalSeconds: true).timeZone(separator: .omitted))
    }
}
