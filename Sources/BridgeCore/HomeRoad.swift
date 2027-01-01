import Foundation

public struct HomeRoad: Sendable {
    public enum By: String, Codable, Sendable, CaseIterable { case us, them, elsewhere }

    public struct Kept: Codable, Equatable, Sendable {
        public var isClosed: Bool
        public var machine: String?
        public var name: String?
        public var by: By
        public var tells: Bool
        public var isBack = false
        public var isWaiting = false

        public init(isClosed: Bool, machine: String? = nil, name: String? = nil, by: By, tells: Bool) {
            (self.isClosed, self.machine, self.name, self.by, self.tells) = (isClosed, machine, name, by, tells)
        }
    }

    public static var closedLine: String { Words.WindowsFiles.homeClosed }
    static let ssh = "/usr/bin/ssh"
    static let scp = "/usr/bin/scp"
    static let nowhere = "/usr/bin/false"

    public let url: URL
    public var leads: @Sendable () -> Bool = { true }

    public init(url: URL = URL.applicationSupportDirectory.appending(path: "KiwiBridge/home-road.json")) { self.url = url }

    public var isOpen: Bool {
        var about = stat()
        if lstat(url.path, &about) != 0 { return errno == ENOENT }
        return kept?.isClosed == false
    }

    public var isUsable: Bool { isOpen && leads() }

    public var kept: Kept? {
        (try? Data(contentsOf: url)).flatMap { try? JSONDecoder().decode(Kept.self, from: $0) }
    }

    public func ends(_ gone: HostMachine, home: HostMachine?, name: String?, by: By, waits: Bool = false) throws {
        let same = kept.flatMap { $0.machine == gone.text ? $0 : nil }
        guard gone == home || same != nil else { return }
        let isNew = by == .us && same.map { $0.by != .us } == true
        var next: Kept
        if let same, !same.isBack, !isNew {
            guard same.isClosed || same.isWaiting else { return }
            next = same
        } else {
            next = Kept(isClosed: false, machine: gone.text, name: name ?? same?.name, by: by, tells: by != .us)
        }
        next.isClosed = !waits || !isOpen
        next.isWaiting = !next.isClosed
        try keep(next)
    }

    public func finish() throws {
        guard var kept, kept.isWaiting else { return }
        (kept.isClosed, kept.isWaiting) = (true, false)
        try keep(kept)
    }

    public func joined(_ machines: [HostMachine]) throws {
        guard var kept, !kept.isBack, machines.contains(where: { $0.text == kept.machine }) else { return }
        (kept.isBack, kept.tells) = (true, false)
        try keep(kept)
    }

    public func reopen() throws {
        var next = kept ?? Kept(isClosed: false, by: .them, tells: false)
        (next.isClosed, next.isWaiting, next.tells) = (false, false, false)
        try keep(next)
    }

    public func stopTelling() throws {
        guard var kept, kept.tells else { return }
        kept.tells = false
        try keep(kept)
    }

    private func keep(_ kept: Kept) throws {
        let folder = url.deletingLastPathComponent()
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        try JSONEncoder().encode(kept).write(to: url, options: .atomic)
        try FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: url.path)
    }

    public static func whatSshWouldUse(_ host: String) -> String? {
        let (process, out) = (Process(), Pipe())
        process.executableURL = URL(filePath: ssh)
        process.arguments = ["-G", host]
        (process.standardInput, process.standardOutput, process.standardError) = (FileHandle.nullDevice, out, FileHandle.nullDevice)
        guard (try? process.run()) != nil else { return nil }
        let pid = process.processIdentifier
        let late = DispatchWorkItem { kill(pid, SIGTERM) }
        DispatchQueue.global().asyncAfter(deadline: .now() + 3, execute: late)
        let told = try? out.fileHandleForReading.readToEnd()
        late.cancel()
        process.waitUntilExit()
        return process.terminationStatus == 0 ? told.flatMap { String(data: $0, encoding: .utf8) } : nil
    }

    var refusal: CommandResult { CommandResult(exitCode: WindowsBridge.sshConnectionFailed, stderr: Self.closedLine) }
}
