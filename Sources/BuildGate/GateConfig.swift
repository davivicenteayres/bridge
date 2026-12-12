import Foundation

/// Which channels the gate sits in, from `~/Library/Application Support/KiwiBridge/gate.json`:
///
///     {"channels": [{"alias": "kiwinotes", "handle": "gate", "folder": "/Users/…/KiwiBridge/gate/kiwinotes"}]}
///
/// The same file for `kb-gate` and the app.
public struct GateConfig: Codable, Sendable, Equatable {
    public var channels: [GateChannel]
    public var kiwiPath: String?

    public init(channels: [GateChannel], kiwiPath: String? = nil) {
        self.channels = channels
        self.kiwiPath = kiwiPath
    }

    public static var url: URL { URL.applicationSupportDirectory.appending(path: "KiwiBridge/gate.json") }

    public static func load(from url: URL = GateConfig.url) throws -> GateConfig {
        try JSONDecoder().decode(GateConfig.self, from: Data(contentsOf: url))
    }
}

/// Only one gate answers at a time: the app or `kb-gate run`, never both (two would build every
/// request twice). An exclusive `flock` on a file next to the config; the system drops it when the
/// process ends, even after a crash.
public final class GateLock: Sendable {
    public let url: URL
    private let fd: Int32

    public static var defaultURL: URL { URL.applicationSupportDirectory.appending(path: "KiwiBridge/gate.lock") }

    private init(url: URL, fd: Int32) {
        self.url = url
        self.fd = fd
    }

    public enum Failure: Error, Equatable, CustomStringConvertible {
        /// Someone else holds it; the text is who (`kb-gate (pid 4242)`), as they wrote it.
        case heldBy(String)
        case cannotOpen(String)

        public var description: String {
            switch self {
            case .heldBy(let who): "o porteiro já está rodando em \(who)"
            case .cannotOpen(let why): "não consegui abrir a trava do porteiro: \(why)"
            }
        }
    }

    /// Takes the lock without waiting. `owner` is what the other side sees (`Kiwi Bridge`, `kb-gate`).
    public static func acquire(owner: String, url: URL = GateLock.defaultURL) -> Result<GateLock, Failure> {
        do {
            try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        } catch {
            return .failure(.cannotOpen(error.localizedDescription))
        }
        let fd = open(url.path, O_RDWR | O_CREAT | O_CLOEXEC, 0o600)
        guard fd >= 0 else { return .failure(.cannotOpen(String(cString: strerror(errno)))) }
        guard flock(fd, LOCK_EX | LOCK_NB) == 0 else {
            let who = (try? String(contentsOf: url, encoding: .utf8))?
                .trimmingCharacters(in: .whitespacesAndNewlines)
            close(fd)
            return .failure(.heldBy(who.flatMap { $0.isEmpty ? nil : $0 } ?? "outro processo"))
        }
        let text = "\(owner) (pid \(getpid()))\n"
        _ = ftruncate(fd, 0)
        _ = text.withCString { pwrite(fd, $0, strlen($0), 0) }
        return .success(GateLock(url: url, fd: fd))
    }

    deinit {
        _ = ftruncate(fd, 0)
        flock(fd, LOCK_UN)
        close(fd)
    }
}
