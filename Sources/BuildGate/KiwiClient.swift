import BuildGateCore
import Foundation

/// One kiwi channel the `gate` sits in.
public struct GateChannel: Sendable, Equatable, Codable, Hashable {
    /// The channel, as `kiwi -c` takes it.
    public var alias: String
    /// The gate's handle in that channel (`--as`), the one agents write to.
    public var handle: String
    /// The folder the gate's seat was joined from; kiwi finds the seat by it.
    public var folder: String

    public init(alias: String, handle: String, folder: String) {
        self.alias = alias
        self.handle = handle
        self.folder = folder
    }
}

/// A message as `kiwi log --json` prints it. `sigOk` and `trust` are worked out by the kiwi CLI on
/// this Mac: Ed25519 over the whole message, and the key checked against the member's keys.
public struct KiwiMessage: Sendable, Equatable, Decodable {
    public var seq: Int
    public var from: String
    public var to: [String]?
    public var kind: String
    public var body: String?
    public var dm: Bool?
    /// Milliseconds since 1970, from the sender.
    public var ts: Double
    public var pk: String?
    public var sigOk: Bool?
    public var trust: String?

    public init(
        seq: Int, from: String, to: [String]? = nil, kind: String = "msg", body: String? = nil, dm: Bool? = nil,
        ts: Double, pk: String? = nil, sigOk: Bool? = nil, trust: String? = nil
    ) {
        self.seq = seq
        self.from = from
        self.to = to
        self.kind = kind
        self.body = body
        self.dm = dm
        self.ts = ts
        self.pk = pk
        self.sigOk = sigOk
        self.trust = trust
    }

    public var sentAt: Date { Date(timeIntervalSince1970: ts / 1000) }
    /// Signed, and by a key that member really has.
    public var isVerified: Bool { sigOk == true && trust == "verified" && !(pk ?? "").isEmpty }
    /// The first 8 characters of the key, as `kiwi status` shows it.
    public var keyPrefix: String { String((pk ?? "").prefix(8)) }
}

/// What the gate needs from the kiwi CLI.
public protocol KiwiTransport: Sendable {
    /// The latest messages this seat can see, oldest first.
    func recent(_ channel: GateChannel) async -> Result<[KiwiMessage], KiwiError>
    /// Returns when something arrives, or after `timeout`.
    func waitForMessages(_ channel: GateChannel, timeout: Duration) async
    func reply(_ channel: GateChannel, to seq: Int, text: String) async -> Result<Void, KiwiError>
}

public struct KiwiError: Error, Equatable, CustomStringConvertible {
    public var description: String
    public init(_ description: String) { self.description = description }
}

/// The kiwi CLI, run as the owner with the seat's folder as the working directory.
public struct KiwiCLI: KiwiTransport {
    public var kiwiPath: String
    let subprocess: any Subprocess

    public init(kiwiPath: String = KiwiCLI.defaultPath, subprocess: any Subprocess = SpawnSubprocess()) {
        self.kiwiPath = kiwiPath
        self.subprocess = subprocess
    }

    public static var defaultPath: String {
        FileManager.default.homeDirectoryForCurrentUser.appending(path: ".kiwi/bin/kiwi").path
    }

    func spec(_ channel: GateChannel, _ arguments: [String], timeout: Duration) -> ProcessSpec {
        ProcessSpec(
            kiwiPath, arguments + ["-c", channel.alias, "--as", channel.handle],
            currentDirectory: channel.folder, timeout: timeout)
    }

    public func recent(_ channel: GateChannel) async -> Result<[KiwiMessage], KiwiError> {
        let result = await subprocess.run(spec(channel, ["log", "-n", "100", "--json"], timeout: .seconds(30)))
        guard result.succeeded else {
            return .failure(
                KiwiError("kiwi log falhou no canal \(channel.alias): \(firstLine(result.launchError ?? result.stderr) ?? "erro \(result.exitCode)")"))
        }
        return .success(Self.parseLog(result.stdout))
    }

    static func parseLog(_ text: String) -> [KiwiMessage] {
        let decoder = JSONDecoder()
        return text.split(whereSeparator: \.isNewline)
            .compactMap { try? decoder.decode(KiwiMessage.self, from: Data($0.utf8)) }
            .sorted { $0.seq < $1.seq }
    }

    public func waitForMessages(_ channel: GateChannel, timeout: Duration) async {
        let minutes = max(1, Int(timeout.seconds / 60))
        _ = await subprocess.run(spec(channel, ["listen", "--once", "--timeout", "\(minutes)m"], timeout: timeout + .seconds(30)))
    }

    public func reply(_ channel: GateChannel, to seq: Int, text: String) async -> Result<Void, KiwiError> {
        let result = await subprocess.run(spec(channel, ["reply", String(seq), text], timeout: .seconds(60)))
        guard result.succeeded else {
            return .failure(KiwiError("kiwi reply falhou: \(firstLine(result.launchError ?? result.stderr) ?? "erro \(result.exitCode)")"))
        }
        return .success(())
    }
}

func firstLine(_ text: String) -> String? {
    text.split(whereSeparator: \.isNewline).map { $0.trimmingCharacters(in: .whitespaces) }.first { !$0.isEmpty }
}
