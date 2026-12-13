import BuildGateCore
import Foundation

public struct GateChannel: Sendable, Equatable, Codable, Hashable {
    public var alias: String
    public var handle: String
    public var folder: String

    public init(alias: String, handle: String, folder: String) {
        self.alias = alias
        self.handle = handle
        self.folder = folder
    }
}

public struct KiwiMessage: Sendable, Equatable, Decodable {
    public var seq: Int
    public var from: String
    public var to: [String]?
    public var kind: String
    public var body: String?
    public var dm: Bool?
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
    public var isVerified: Bool { sigOk == true && trust == "verified" && !(pk ?? "").isEmpty }
    public var keyPrefix: String { String((pk ?? "").prefix(8)) }
}

public protocol KiwiTransport: Sendable {
    func recent(_ channel: GateChannel) async -> Result<[KiwiMessage], KiwiError>
    func waitForMessages(_ channel: GateChannel, timeout: Duration) async
    func reply(_ channel: GateChannel, to seq: Int, text: String) async -> Result<Void, KiwiError>
}

public struct KiwiError: Error, Equatable, CustomStringConvertible {
    public var description: String
    public init(_ description: String) { self.description = description }
}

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
