import Foundation

public actor HostKeeper {
    public static let firstDelay: Duration = .seconds(2)
    public static let maxDelay: Duration = .seconds(300)
    public static let longEnough: Duration = .seconds(60)

    public nonisolated let events: AsyncStream<HostEvent>
    private let told: AsyncStream<HostEvent>.Continuation
    private let hasComputers: @Sendable () -> Bool
    private let open: @Sendable () -> HostTalk?
    private let pause: @Sendable (Duration) async -> Void
    private var talk: HostTalk?
    private var keeping: Task<Void, Never>?

    public init(
        hasComputers: @escaping @Sendable () -> Bool, open: @escaping @Sendable () -> HostTalk?,
        pause: @escaping @Sendable (Duration) async -> Void = { try? await Task.sleep(for: $0) }
    ) {
        self.hasComputers = hasComputers
        self.open = open
        self.pause = pause
        (events, told) = AsyncStream.makeStream()
    }

    public static func hasComputers(in folder: URL) -> Bool {
        var info = stat()
        return lstat(folder.appending(path: "computers.json").path, &info) == 0 || errno != ENOENT
    }

    public func start() {
        guard keeping == nil, hasComputers() else { return }
        keeping = Task { await self.keep() }
    }

    public func stop() async {
        keeping?.cancel()
        await talk?.stop()
        await keeping?.value
    }

    public func ask(_ request: HostRequest) async throws(HostUnasked) -> UInt64 {
        guard let talk else { throw .notOpen }
        return try await talk.ask(request)
    }

    public func cancel(_ errand: UInt64) async {
        await talk?.cancel(errand)
    }

    private func keep() async {
        var delay = Self.firstDelay
        while !Task.isCancelled, hasComputers() {
            let opened = ContinuousClock.now
            await listen()
            if ContinuousClock.now - opened >= Self.longEnough { delay = Self.firstDelay }
            guard !Task.isCancelled else { break }
            await pause(delay)
            delay = min(delay * 2, Self.maxDelay)
        }
        keeping = nil
    }

    private func listen() async {
        guard let talk = open() else { return }
        self.talk = talk
        let running = Task { await talk.run() }
        for await event in talk.events { told.yield(event) }
        self.talk = nil
        running.cancel()
    }
}
