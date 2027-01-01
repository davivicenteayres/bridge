import Foundation
import Synchronization
import Testing

@testable import BridgeCore

final class CutWire: Sendable {
    enum Cut: Sendable, CaseIterable { case beforeItArrives, answerLost }
    private struct State {
        var count = 0
        var isDown = false
        var hitOn: String?
        var waiting: [String] = []
        var together: [[String]] = []
    }

    private let state = Mutex(State())
    let at: Int
    let cut: Cut
    let isBlip: Bool
    let groups: [Int]?

    init(at: Int = .max, _ cut: Cut = .beforeItArrives, isBlip: Bool = false, groups: [Int]? = nil) {
        self.groups = groups
        self.at = at
        self.cut = cut
        self.isBlip = isBlip
    }

    var hitOn: String? { state.withLock { $0.hitOn } }
    func comesBack() { state.withLock { $0.isDown = false } }

    var together: [[String]] { state.withLock { $0.together } }

    private func meets(_ what: String) async {
        guard let groups, let size = state.withLock({ groups.count > $0.together.count ? groups[$0.together.count] : nil }) else { return }
        let group = state.withLock { s in
            s.waiting.append(what)
            defer { if s.waiting.count == size { (s.together, s.waiting) = (s.together + [s.waiting], []) } }
            return s.waiting.count == size ? s.together.count : s.together.count + 1
        }
        for _ in 0..<5000 where state.withLock({ $0.together.count }) < group { try? await Task.sleep(for: .milliseconds(1)) }
    }

    func carry<T>(_ what: String, lost: T, _ run: () async -> T) async -> T {
        await meets(what)
        let (isDown, isNow) = state.withLock { s in
            if s.isDown { return (true, false) }
            s.count += 1
            guard s.hitOn == nil, s.count == at else { return (false, false) }
            s.hitOn = what
            s.isDown = !isBlip
            return (false, true)
        }
        if isDown { return lost }
        guard isNow else { return await run() }
        if cut == .answerLost { _ = await run() }
        return lost
    }
}

struct WindowsOverWire: NativeWindows {
    static let why = "o Windows não respondeu"
    static let command = CommandResult(exitCode: 255, stderr: "ssh: connect to host windows port 22: Operation timed out")
    static let file = WindowsFiles.Problem.failed(why)
    static let session = SessionError.failed(why)

    let windows: FakeNativeWindows
    let wire: CutWire

    func git(_ arguments: [String], in folder: String) async -> CommandResult {
        await wire.carry("git \(arguments.joined(separator: " "))", lost: Self.command) { await windows.git(arguments, in: folder) }
    }
    func bundle(folder: String, branch: String, haves: [String], to path: String) async -> CommandResult {
        await wire.carry("bundle", lost: Self.command) { await windows.bundle(folder: folder, branch: branch, haves: haves, to: path) }
    }
    func fetchBundle(folder: String, bundle path: String, branch: String, into ref: String) async -> CommandResult {
        await wire.carry("fetch", lost: Self.command) { await windows.fetchBundle(folder: folder, bundle: path, branch: branch, into: ref) }
    }
    func info(_ path: String) async -> Result<WindowsFiles.RemoteFile?, WindowsFiles.Problem> {
        await wire.carry("info", lost: .failure(Self.file)) { await windows.info(path) }
    }
    func download(_ path: String, to local: String, replace: Bool) async -> Result<WindowsFiles.RemoteFile?, WindowsFiles.Problem> {
        await wire.carry("download", lost: .failure(Self.file)) { await windows.download(path, to: local, replace: replace) }
    }
    func upload(_ local: String, to path: String, replace: Bool) async -> WindowsFiles.Problem? {
        await wire.carry("upload", lost: Self.file) { await windows.upload(local, to: path, replace: replace) }
    }
    func remove(_ path: String) async -> WindowsFiles.Problem? { await wire.carry("remove", lost: Self.file) { await windows.remove(path) } }
    func removeJob(_ shortID: String) async -> WindowsFiles.Problem? {
        await wire.carry("removeJob", lost: Self.file) { await windows.removeJob(shortID) }
    }
    func sideTree(_ folder: String) async -> Result<SideTree, WindowsFiles.Problem> {
        await wire.carry("sideTree", lost: .failure(Self.file)) { await windows.sideTree(folder) }
    }
    func sidePack(_ folder: String, _ list: [SideFile], to archive: String) async -> WindowsFiles.Problem? {
        await wire.carry("sidePack", lost: Self.file) { await windows.sidePack(folder, list, to: archive) }
    }
    func sideUnpack(_ archive: String, _ list: [SideFile], into folder: String) async -> WindowsFiles.Problem? {
        await wire.carry("sideUnpack", lost: Self.file) { await windows.sideUnpack(archive, list, into: folder) }
    }
    func sideClear(_ folder: String, _ list: [SideFile]) async -> WindowsFiles.Problem? {
        await wire.carry("sideClear", lost: Self.file) { await windows.sideClear(folder, list) }
    }
    func isRunning(pid: Int) async -> Bool? { await wire.carry("isRunning", lost: nil) { await windows.isRunning(pid: pid) } }
    func sessions() async -> BackgroundSessionList {
        await wire.carry("list", lost: BackgroundSessionList(device: .windows, sessions: [], problem: Self.why)) { await windows.sessions() }
    }
    func stop(_ shortID: String) async -> SessionError? { await wire.carry("stop", lost: Self.session) { await windows.stop(shortID) } }
    func keptOptions(_ session: BackgroundSession) async -> [String]? {
        await wire.carry("options", lost: nil) { await windows.keptOptions(session) }
    }
    func worksInWorktree(_ session: BackgroundSession) async -> Bool {
        await wire.carry("worktree", lost: true) { await windows.worksInWorktree(session) }
    }
    func takeOff(_ session: BackgroundSession) async -> SessionError? {
        await wire.carry("rm", lost: Self.session) { await windows.takeOff(session) }
    }
    func giveOldSeatBack(_ seat: ParkedSeat, sessionID: String, in folder: String) async -> SessionError? {
        await wire.carry("seat", lost: Self.session) { await windows.giveOldSeatBack(seat, sessionID: sessionID, in: folder) }
    }
    func resume(_ request: SessionResume) async -> Result<StartedSession, SessionError> {
        await wire.carry("resume", lost: .failure(Self.session)) { await windows.resume(request) }
    }
}

@Suite struct CrossingCutNetworkTests {
    static let whole = "one\ntwo\nthree"

    struct Ended {
        let name: String
        let wrongs: [String]
    }

    static func cutting(at: Int, _ cut: CutWire.Cut, isBlip: Bool, goesBack: Bool) async throws -> Ended? {
        let wire = CutWire(at: goesBack ? .max : at, cut, isBlip: isBlip)
        let later = CutWire(at: at, cut, isBlip: isBlip)
        let world = try await NativeWorld { WindowsOverWire(windows: $0, wire: wire) }
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        let (store, dir) = try tempCrossingStore()
        defer { try? FileManager.default.removeItem(at: dir) }
        func engine(_ ops: NativeCrossingOps) -> CrossingEngine {
            CrossingEngine(ops: ops, store: store, awakeTimeout: .seconds(2), awakePoll: .milliseconds(1), clock: .stepped, stayHere: { StayHereList() })
        }
        let used = goesBack ? later : wire
        let mover = engine(goesBack ? world.ops(through: WindowsOverWire(windows: world.windows, wire: later)) : world.ops)
        let id = world.agent.sessionID
        if goesBack {
            _ = try await engine(world.ops).cross(world.agent).get()
            _ = await mover.sendBack(id)
        } else {
            _ = await mover.cross(world.agent)
        }
        guard let step = used.hitOn else { return nil }
        var wrongs: [String] = []
        func awake() -> (mac: Bool, windows: Bool) { (world.mac.state.withLock { $0.alive }, world.windows.isAwake) }
        if awake() == (true, true) { wrongs.append("dois ligados antes de a rede voltar") }
        used.comesBack()
        let problems = await mover.recover()
        let now = awake()
        if now == (true, true) { wrongs.append("dois ligados") }
        if now == (false, false) { wrongs.append("nenhum ligado") }
        let talk = now.mac ? world.macConversation : world.windows.path(nativeConversation)
        if FileManager.default.contents(atPath: talk) != NativeWorld.conversationBytes { wrongs.append("a conversa não está inteira") }
        let text = try await now.mac ? world.git("cat a.txt b.txt") : world.windowsGit("cat a.txt b.txt")
        if text != "\(Self.whole)\nnew" { wrongs.append("o trabalho não está inteiro: \(text)") }
        let phase = store.load(id)?.phase
        if phase != (now.mac ? .arrived : nil) { wrongs.append("diário em \(phase.map { "\($0)" } ?? "nada")") }
        if !wrongs.isEmpty { wrongs.append("problemas: \(problems)") }
        return Ended(name: "\(goesBack ? "volta" : "ida") \(at) \(cut) \(isBlip ? "só essa" : "até voltar") em \(step)", wrongs: wrongs)
    }

    @Test(arguments: [(CutWire.Cut.beforeItArrives, false), (.answerLost, false), (.answerLost, true)], [false, true])
    func whereverTheNetworkFallsOneAgentIsLeftAndNothingIsLost(how: (cut: CutWire.Cut, isBlip: Bool), goesBack: Bool) async throws {
        var hits = 0
        for at in 1...120 {
            guard let ended = try await Self.cutting(at: at, how.cut, isBlip: how.isBlip, goesBack: goesBack) else { break }
            hits += 1
            #expect(ended.wrongs.isEmpty, "\(ended.name): \(ended.wrongs)")
        }
        #expect(hits > 15 && hits < 120, "\(hits) idas ao Windows")
    }

    static func trips() async throws -> Int {
        var trips = 0
        while try await cutting(at: trips + 1, .beforeItArrives, isBlip: false, goesBack: false) != nil { trips += 1 }
        return trips
    }

    @Test(arguments: [(3, 2), (5, 4)])
    func ofSeveralOnlyTheOneOnTheWayIsUndoneAndTheRestNeverLeave(several: (count: Int, falls: Int)) async throws {
        let trips = try await Self.trips()
        for place in stride(from: 1, through: trips, by: 8) {
            let wire = CutWire(at: trips * (several.falls - 1) + place, .answerLost, isBlip: false)
            var worlds: [(world: NativeWorld, engine: CrossingEngine, store: CrossingStore, dir: URL)] = []
            defer {
                for one in worlds {
                    try? FileManager.default.removeItem(atPath: one.world.root)
                    try? FileManager.default.removeItem(at: one.dir)
                }
            }
            for n in 1...several.count {
                let world = try await NativeWorld(named: "b\(n)") { WindowsOverWire(windows: $0, wire: wire) }
                let (store, dir) = try tempCrossingStore()
                let engine = CrossingEngine(
                    ops: world.ops, store: store, awakeTimeout: .seconds(2), awakePoll: .milliseconds(1), clock: .stepped, stayHere: { StayHereList() })
                worlds.append((world, engine, store, dir))
            }
            var holds = false
            for one in worlds where !holds {
                if case .failure(let error) = await one.engine.cross(one.world.agent) { holds = error.holdsTheOthers }
            }
            #expect(wire.hitOn != nil)
            wire.comesBack()
            for one in worlds { _ = await one.engine.recover() }
            for (n, one) in worlds.enumerated() {
                let name = "b\(n + 1) de \(several.count), corte \(place) em \(wire.hitOn ?? "nada")"
                let onMac = one.world.mac.state.withLock { $0.alive }
                #expect(onMac != one.world.windows.isAwake, "\(name)")
                if n + 1 < several.falls { #expect(onMac, "\(name)") }
                let talk = onMac ? one.world.macConversation : one.world.windows.path(nativeConversation)
                #expect(FileManager.default.contents(atPath: talk) == NativeWorld.conversationBytes, "\(name)")
                let text = try await onMac ? one.world.git("cat a.txt b.txt") : one.world.windowsGit("cat a.txt b.txt")
                #expect(text == "\(Self.whole)\nnew", "\(name)")
                #expect(one.store.load(one.world.agent.sessionID)?.phase == (onMac ? .arrived : nil), "\(name)")
                if holds, n + 1 > several.falls { #expect(one.world.windows.log.isEmpty && !onMac, "\(name): \(one.world.windows.log)") }
            }
        }
    }

    @Test func theReadsThatDoNotNeedEachOtherLeaveTogether() async throws {
        func world(_ groups: [Int]) async throws -> (NativeWorld, CutWire) {
            let wire = CutWire(groups: groups)
            return (try await NativeWorld { WindowsOverWire(windows: $0, wire: wire) }, wire)
        }
        let shallow = "git rev-parse --is-shallow-repository", roots = "git rev-list --max-parents=0 --all"

        let (going, looks) = try await world([5])
        defer { try? FileManager.default.removeItem(atPath: going.root) }
        _ = try await going.ops.preflight(going.agent)
        #expect(looks.together.map { $0.sorted() } == [["git symbolic-ref -q --short HEAD", shallow, roots, "info", "list"].sorted()])

        let (saving, saves) = try await world([3])
        defer { try? FileManager.default.removeItem(atPath: saving.root) }
        let code = try await saving.ops.commitWork(saving.agent)
        #expect(saves.together.map { $0.sorted() } == [["git rev-parse HEAD", "git status --porcelain", "git symbolic-ref -q --short HEAD"]])

        let (leaving, leaves) = try await world([1, 2])
        defer { try? FileManager.default.removeItem(atPath: leaving.root) }
        _ = try await leaving.windowsGit("git add -A && git commit -qm wip")
        let wip = CodeSnapshot(branch: code.branch, base: code.base, wip: try await leaving.windowsGit("git rev-parse HEAD"))
        _ = await leaving.windows.stop("7f3c2a10")
        #expect(await leaving.ops.releaseWindows(leaving.agent, wip).isEmpty)
        #expect(leaves.together.map { $0.sorted() } == [["list"], ["git rev-parse HEAD", "remove"]])
        #expect(try await leaving.windowsGit("git status --porcelain").isEmpty)
    }

    @Test func goingBackTheReadsLeaveTogetherToo() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        let (engine, dir) = try world.engine()
        defer { try? FileManager.default.removeItem(at: dir) }
        let record = try await engine.cross(world.agent).get()
        let wire = CutWire(groups: [5])
        try await world.ops(through: WindowsOverWire(windows: world.windows, wire: wire)).returnPreflight(record)
        #expect(
            wire.together.first.map { Set($0.map { $0.split(separator: " ").prefix(2).joined(separator: " ") }) } == [
                "info", "git status", "git rev-parse", "git rev-list",
            ])
    }

    @Test(arguments: ["remove", "git update-ref"]) func leavingWindowsOneHalfThatFailsDoesNotStopTheOther(cut: String) async throws {
        var found = false
        for at in 1...12 where !found {
            let wire = CutWire(at: at, .beforeItArrives, isBlip: true)
            let world = try await NativeWorld { WindowsOverWire(windows: $0, wire: wire) }
            defer { try? FileManager.default.removeItem(atPath: world.root) }
            let base = try await world.windowsGit("git rev-parse HEAD")
            _ = try await world.windowsGit("git add -A && git commit -qm wip")
            let wip = CodeSnapshot(branch: "t12-fix", base: base, wip: try await world.windowsGit("git rev-parse HEAD"))
            _ = await world.windows.stop("7f3c2a10")
            let said = await world.ops.releaseWindows(world.agent, wip)
            guard let hit = wire.hitOn, hit == cut || hit.hasPrefix("\(cut) ") else { continue }
            found = true
            let keepsTalk = cut == "remove"
            #expect(world.onWindows(nativeConversation) == keepsTalk)
            #expect((try await world.windowsGit("git rev-parse HEAD") == base) == keepsTalk)
            #expect(said.count == 1 && said[0].contains(keepsTalk ? "A conversa ficou também no Windows" : "ficou com o commit WIP"), "\(said)")
        }
        #expect(found)
    }
}
