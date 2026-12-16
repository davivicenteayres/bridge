import Foundation

public struct AppRun: Sendable, Codable, Equatable {
    public var pid: Int32
    public var startedAt: Date
    public var closedBy: String?

    public init(pid: Int32, startedAt: Date, closedBy: String? = nil) {
        self.pid = pid
        self.startedAt = startedAt
        self.closedBy = closedBy
    }
}

public struct AppRunMarker: Sendable {
    public let url: URL

    public init(folder: URL = LogFile.standardFolder) {
        url = folder.appending(path: "aberta.json")
    }

    public func opened(pid: Int32, now: Date = Date()) -> String? {
        let previous = read()
        write(AppRun(pid: pid, startedAt: now))
        return previous.map(Self.previousLine)
    }

    public func closing(_ reason: String) {
        guard var run = read() else { return }
        run.closedBy = reason
        write(run)
    }

    public func closed() {
        try? FileManager.default.removeItem(at: url)
    }

    public static func previousLine(_ run: AppRun) -> String {
        let since = LogFile.stamp(run.startedAt)
        if let by = run.closedBy {
            return "A abertura anterior (pid \(run.pid), desde \(since)) foi fechada por \(by)."
        }
        return "A abertura anterior (pid \(run.pid), desde \(since)) não fechou direito: nenhum fechamento registrado. "
            + "Ela travou, foi morta com kill -9, ou o Mac desligou sem avisar."
    }

    func read() -> AppRun? {
        guard let data = try? Data(contentsOf: url) else { return nil }
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        return try? decoder.decode(AppRun.self, from: data)
    }

    private func write(_ run: AppRun) {
        let encoder = JSONEncoder()
        encoder.dateEncodingStrategy = .iso8601
        guard let data = try? encoder.encode(run) else { return }
        try? FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        try? data.write(to: url, options: .atomic)
    }
}
