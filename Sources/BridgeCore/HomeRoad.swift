import Foundation

public struct HomeRoad: Sendable {
    public struct Kept: Codable, Equatable, Sendable {
        public let isClosed: Bool
        public let machine: String?
        public let name: String?
        public var tells: Bool

        public init(isClosed: Bool, machine: HostMachine?, name: String?, tells: Bool) {
            self.isClosed = isClosed
            self.machine = machine?.text
            self.name = name
            self.tells = tells
        }
    }

    public static let closedLine = "A Bridge não usa o acesso de casa ao Windows."
    static let ssh = "/usr/bin/ssh"
    static let scp = "/usr/bin/scp"
    static let nowhere = "/usr/bin/false"

    public let url: URL

    public init(url: URL = URL.applicationSupportDirectory.appending(path: "KiwiBridge/home-road.json")) { self.url = url }

    public var isOpen: Bool {
        var about = stat()
        if lstat(url.path, &about) != 0 { return errno == ENOENT }
        return kept?.isClosed == false
    }

    public var kept: Kept? {
        (try? Data(contentsOf: url)).flatMap { try? JSONDecoder().decode(Kept.self, from: $0) }
    }

    public func close(_ machine: HostMachine?, name: String?, tells: Bool = false) throws {
        try keep(Kept(isClosed: true, machine: machine, name: name, tells: tells))
    }

    public func reopen() throws {
        try keep(Kept(isClosed: false, machine: kept?.machine.flatMap { HostMachine($0) }, name: nil, tells: false))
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

    var refusal: CommandResult { CommandResult(exitCode: WindowsBridge.sshConnectionFailed, stderr: Self.closedLine) }
}
