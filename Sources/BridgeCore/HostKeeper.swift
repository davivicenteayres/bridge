import Foundation

public struct HostList: Sendable, Equatable {
    private struct Facts: Equatable {
        let inode: UInt64
        let bytes: Int64
        let seconds: Int
        let nanoseconds: Int

        init?(_ file: URL) {
            var info = stat()
            if lstat(file.path, &info) != 0 {
                guard errno != ENOENT else { return nil }
                info = stat()
            }
            (inode, bytes) = (info.st_ino, info.st_size)
            (seconds, nanoseconds) = (info.st_mtimespec.tv_sec, info.st_mtimespec.tv_nsec)
        }
    }

    private let list: Facts?
    private let aboutYou: Facts?

    public static func read(in folder: URL) -> HostList? {
        let (list, aboutYou) = (Facts(folder.appending(path: "computers.json")), Facts(folder.appending(path: "you.json")))
        return list == nil && aboutYou == nil ? nil : HostList(list: list, aboutYou: aboutYou)
    }
}

public actor HostKeeper {
    public static let firstDelay: Duration = .seconds(2)
    public static let maxDelay: Duration = .seconds(300)
    public static let longEnough: Duration = .seconds(60)
    public static let restingLook: Duration = .seconds(30)
    public static let openingPatience: Duration = .seconds(10)

    public nonisolated let events: AsyncStream<HostEvent>
    private let told: AsyncStream<HostEvent>.Continuation
    private let list: @Sendable () -> HostList?
    private let open: @Sendable (_ joining: Bool) -> HostTalk?
    private let pause: @Sendable (Duration) async -> Void
    private let awake: @Sendable () -> Duration
    private let nap: @Sendable () async -> Void
    private var last: UInt64 = 0
    private var talk: HostTalk?
    private var keeping: Task<Void, Never>?
    private var resting: Task<Void, Never>?
    private var timesIdle = 0
    private var isWanted = false
    private var joinsNext = false
    private var timesJoined = 0
    private var isLeaving = false
    private var isStopped = false
    private var isWatched = false
    private var isInSight = false

    public init(
        list: @escaping @Sendable () -> HostList?, open: @escaping @Sendable (_ joining: Bool) -> HostTalk?,
        pause: @escaping @Sendable (Duration) async -> Void = { try? await Task.sleep(for: $0) },
        awake: @escaping @Sendable () -> Duration = sinceNow(),
        nap: @escaping @Sendable () async -> Void = { try? await Task.sleep(for: .milliseconds(20)) }
    ) {
        self.list = list
        self.open = open
        self.pause = pause
        self.awake = awake
        self.nap = nap
        (events, told) = AsyncStream.makeStream()
    }

    public static func sinceNow() -> @Sendable () -> Duration {
        let start = ContinuousClock.now
        return { ContinuousClock.now - start }
    }

    public func start() {
        guard !isStopped else { return }
        isWanted = talk == nil
        resting?.cancel()
        guard keeping == nil, list() != nil || joinsNext else { return }
        keeping = Task { await self.keep() }
    }

    private func joins(_ request: HostRequest) -> Bool {
        switch request.opens {
        case .always: true
        case .withAList: list() != nil
        case .onlyWithABridge: false
        }
    }

    public func stop() async {
        isStopped = true
        keeping?.cancel()
        resting?.cancel()
        await talk?.stop()
        await keeping?.value
    }

    public func resume() {
        isStopped = false
        start()
    }

    public func number() -> UInt64 {
        last += 1
        return last
    }

    public func ask(_ request: HostRequest, as errand: UInt64) async throws(HostUnasked) {
        do throws(HostUnasked) {
            try await send(request, as: errand)
        } catch {
            throw error == .notOpen && !joins(request) && list() == nil ? .nothingKept : error
        }
    }

    private func send(_ request: HostRequest, as errand: UInt64) async throws(HostUnasked) {
        let joins = joins(request)
        let joinedBefore = timesJoined
        var idleBefore: Int?
        defer { if joins { joinsNext = false } }
        let asked = awake()
        while true {
            let isLastTry = awake() - asked >= Self.openingPatience
            if let talk, !isLeaving {
                do throws(HostUnasked) {
                    try await talk.ask(request, as: errand)
                    return
                } catch  where error != .notOpen {
                    throw error
                } catch {}
            }
            if joins {
                if timesJoined == joinedBefore {
                    joinsNext = true
                    start()
                } else if talk == nil {
                    throw .notOpen
                }
            } else if talk == nil || isLeaving {
                if let idleBefore {
                    guard timesIdle == idleBefore else { throw .notOpen }
                } else {
                    idleBefore = timesIdle
                    start()
                }
            }
            guard keeping != nil, !isLastTry else { throw .notOpen }
            await nap()
            guard !Task.isCancelled else { throw .notOpen }
        }
    }

    public func typed(_ number: String, for errand: UInt64) async -> Bool {
        await talk?.typed(number, for: errand) ?? false
    }

    public func goesOn(_ errand: UInt64) async {
        await talk?.goesOn(errand)
    }

    public func openedPhoto(_ number: UInt64, _ pixels: HostPhoto?) async { await talk?.openedPhoto(number, pixels) }

    public func toldOfUse(_ machine: HostMachine) async { await talk?.toldOfUse(machine) }

    public func watch(_ isWatched: Bool) async {
        guard isWatched != self.isWatched else { return }
        self.isWatched = isWatched
        await talk?.watch(isWatched)
    }

    public func inSight(_ isInSight: Bool) async {
        guard isInSight != self.isInSight else { return }
        self.isInSight = isInSight
        await talk?.inSight(isInSight)
    }

    public func cancel(_ errand: UInt64) async {
        await talk?.cancel(errand)
    }

    private func keep() async {
        var delay = Self.firstDelay
        while !Task.isCancelled, list() != nil || joinsNext {
            let opened = awake()
            let seen = list()
            let how = await listen()
            if awake() - opened >= Self.longEnough { delay = Self.firstDelay }
            guard !Task.isCancelled else { break }
            if how == .nothingToDo, list() == seen {
                await wait { [list, pause, seen] in
                    while !Task.isCancelled, list() == seen { await pause(Self.restingLook) }
                }
                delay = Self.firstDelay
                continue
            }
            let wait = delay
            delay = min(delay * 2, Self.maxDelay)
            await self.wait { [pause] in await pause(wait) }
        }
        keeping = nil
    }

    private func wait(_ until: @escaping @Sendable () async -> Void) async {
        guard !isWanted, !isStopped else { return }
        let resting = Task { await until() }
        self.resting = resting
        await resting.value
        self.resting = nil
    }

    private func listen() async -> HostClosing? {
        isWanted = false
        isLeaving = false
        let joining = joinsNext
        joinsNext = false
        if joining { timesJoined += 1 }
        guard let talk = open(joining) else { return nil }
        var how: HostClosing?
        self.talk = talk
        let running = Task { await talk.run() }
        for await event in talk.events {
            if case .closed(let closing, _) = event {
                how = closing
                if closing == .nothingToDo { timesIdle += 1 }
                self.talk = nil
            }
            switch event {
            case .news(_, .ended(.startAgain)), .news(_, .ended(.switchedAccount)): isLeaving = true
            default: break
            }
            if event == .ready, isWatched { await talk.watch(true) }
            if event == .ready, isInSight { await talk.inSight(true) }
            told.yield(event)
        }
        self.talk = nil
        running.cancel()
        return how
    }
}
