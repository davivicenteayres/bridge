import BuildGateCore
import Foundation

/// The last message handled in each channel, so a restart never runs an old request again.
public struct GateCursorStore: Sendable {
    public let url: URL

    public init(url: URL = GateCursorStore.defaultURL) { self.url = url }

    public static var defaultURL: URL {
        URL.applicationSupportDirectory.appending(path: "KiwiBridge/gate-cursors.json")
    }

    public func load() -> [String: Int] {
        guard let data = try? Data(contentsOf: url) else { return [:] }
        return (try? JSONDecoder().decode([String: Int].self, from: data)) ?? [:]
    }

    public func save(_ cursors: [String: Int]) throws {
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        try JSONEncoder().encode(cursors).write(to: url, options: .atomic)
    }
}

/// Reads each channel the gate sits in and hands new messages to the service, one at a time.
public actor GateWatcher {
    let service: BuildGateService
    let transport: any KiwiTransport
    let channels: [GateChannel]
    let cursorStore: GateCursorStore
    let onProblem: (@Sendable (String) -> Void)?
    var cursors: [String: Int]

    public static let listenTimeout: Duration = .seconds(300)
    public static let retryAfterError: Duration = .seconds(30)

    public init(
        service: BuildGateService, transport: any KiwiTransport, channels: [GateChannel],
        cursorStore: GateCursorStore = GateCursorStore(), onProblem: (@Sendable (String) -> Void)? = nil
    ) {
        self.service = service
        self.transport = transport
        self.channels = channels
        self.cursorStore = cursorStore
        self.onProblem = onProblem
        self.cursors = cursorStore.load()
    }

    /// Watches every channel until the task is cancelled.
    public func run() async {
        await withTaskGroup(of: Void.self) { group in
            for channel in channels {
                group.addTask { await self.watch(channel) }
            }
        }
    }

    func watch(_ channel: GateChannel) async {
        while !Task.isCancelled {
            if await poll(channel) {
                await transport.waitForMessages(channel, timeout: Self.listenTimeout)
            } else {
                try? await Task.sleep(for: Self.retryAfterError)
            }
        }
    }

    /// One pass over a channel. Returns false when kiwi couldn't be read.
    @discardableResult
    func poll(_ channel: GateChannel) async -> Bool {
        let messages: [KiwiMessage]
        switch await transport.recent(channel) {
        case .success(let list): messages = list
        case .failure(let error):
            onProblem?(error.description)
            return false
        }

        guard let last = cursors[channel.alias] else {
            // First time in this channel: start from now, never from the backlog.
            mark(channel, messages.map(\.seq).max() ?? 0)
            return true
        }
        for message in messages where message.seq > last {
            // Marked before handling: a crash mid-build won't run it twice.
            mark(channel, message.seq)
            await service.handle(message, in: channel)
        }
        return true
    }

    private func mark(_ channel: GateChannel, _ seq: Int) {
        cursors[channel.alias] = max(cursors[channel.alias] ?? 0, seq)
        do { try cursorStore.save(cursors) } catch {
            onProblem?("Não consegui guardar onde parei no canal \(channel.alias): \(error.localizedDescription)")
        }
    }
}
