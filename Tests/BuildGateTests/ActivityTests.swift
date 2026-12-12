import Foundation
import KiwiBridgeGate
import Synchronization
import Testing
@testable import BuildGate
@testable import BuildGateCore

/// Collects what the service tells the screen.
final class EventLog: Sendable {
    private let events = Mutex<[GateEvent]>([])
    var all: [GateEvent] { events.withLock { $0 } }
    func add(_ e: GateEvent) { events.withLock { $0.append(e) } }
}

func harnessWithEvents(fingers: [AuthResult] = [.approved], allowed: Bool = true) throws -> (Harness, BuildGateService, EventLog) {
    let h = try Harness(fingers: fingers, allowed: allowed)
    let log = EventLog()
    let service = BuildGateService(
        transport: h.transport, fetcher: h.fetcher, executor: h.executor, allowlist: h.allowlist, authenticator: h.auth,
        loadCatalog: { catalog() }, now: { now }, onEvent: { log.add($0) })
    return (h, service, log)
}

@Suite struct GateActivityTests {
    let request = BuildRequest(repo: "kiwinotes", commit: sha, command: "test", task: "T12")

    @Test func serviceTellsEachStepInOrder() async throws {
        let (h, service, log) = try harnessWithEvents()
        defer { h.cleanup() }
        await service.handle(message(), in: channel)

        let names = log.all.map { e -> String in
            switch e {
            case .received: "received"
            case .checked: "checked"
            case .waitingForFinger: "finger"
            case .started: "started"
            case .building: "line"
            case .finished: "finished"
            case .refused: "refused"
            }
        }
        #expect(names == ["received", "checked", "finger", "started", "line", "finished"])
        guard case .checked(_, _, let commit, let argv) = log.all[1] else { Issue.record("no checked"); return }
        #expect(commit.sha == sha)
        #expect(argv == ["swift", "test"])
    }

    @Test func happyPathAsTheScreenSeesIt() async throws {
        let (h, service, log) = try harnessWithEvents()
        defer { h.cleanup() }
        await service.handle(message(), in: channel)

        var activity = GateActivity()
        var phases: [GateRecord.Phase] = []
        for event in log.all {
            activity.apply(event, at: now)
            phases.append(activity.records[0].phase)
        }
        #expect(phases == [.checking, .checking, .waitingForFinger, .building, .building, .passed])
        let record = try #require(activity.records.first)
        #expect(record.id == "kiwinotes#100")
        #expect(record.from == "merry-dolphin")
        #expect(record.request?.task == "T12")
        #expect(record.commit?.subject == "Fix sync evil")  // no bidi tricks on screen
        #expect(record.commandLine == "swift test")
        #expect(record.exitCode == 0)
        #expect(record.durationSeconds == 75)
        // The final log replaces the live lines: the end of the whole log.
        #expect(record.log == ["Test Suite passed"])
        #expect(activity.current == nil)
    }

    @Test func newAgentFingerIsForTheAgent() async throws {
        let (h, service, log) = try harnessWithEvents(fingers: [.denied(.canceledByUser)], allowed: false)
        defer { h.cleanup() }
        await service.handle(message(), in: channel)

        var activity = GateActivity()
        var phases: [GateRecord.Phase] = []
        for event in log.all {
            activity.apply(event, at: now)
            phases.append(activity.records[0].phase)
        }
        #expect(phases == [.checking, .authorizingAgent, .refused("agentDenied")])
    }

    @Test func refusedBeforeReadingStillShowsUpButChatDoesNot() {
        var activity = GateActivity()
        let unverifiedEnds = activity.apply(.refused(channel: "kiwinotes", seq: 7, why: "unverified"), at: now)
        let chatEnds = activity.apply(.refused(channel: "kiwinotes", seq: 8, why: "format"), at: now)
        #expect(unverifiedEnds)
        #expect(!chatEnds)
        #expect(activity.records.map(\.id) == ["kiwinotes#7"])
        #expect(activity.records[0].request == nil)
        #expect(GateRecord.refusalText("unverified") == "assinatura não confere")
    }

    @Test func liveLogKeepsTheEnd() {
        var activity = GateActivity()
        activity.apply(.received(channel: "c", seq: 1, from: "b1", request: request), at: now)
        for i in 0..<(GateActivity.liveLines + 20) {
            activity.apply(.building(channel: "c", seq: 1, line: "line \(i)"), at: now)
        }
        #expect(activity.records[0].log.count == GateActivity.liveLines)
        #expect(activity.records[0].log.last == "line \(GateActivity.liveLines + 19)")
        #expect(activity.current?.phase == .building)
        #expect(activity.activeCount == 1)
    }

    @Test func keepsTheLastThirtyNewestFirst() {
        var activity = GateActivity()
        for seq in 1...40 {
            activity.apply(.received(channel: "c", seq: seq, from: "b1", request: request), at: now)
            activity.apply(.refused(channel: "c", seq: seq, why: "denied"), at: now)
        }
        #expect(activity.records.count == GateActivity.keep)
        #expect(activity.records.first?.seq == 40)
        #expect(activity.records.last?.seq == 11)
    }

    @Test func storeRoundTripsAndCutsWhatWasGoing() throws {
        let dir = try tempDir()
        defer { try? FileManager.default.removeItem(atPath: dir) }
        let store = GateActivityStore(url: URL(fileURLWithPath: "\(dir)/requests.json"))
        #expect(store.load() == GateActivity())

        var activity = GateActivity()
        activity.apply(.received(channel: "c", seq: 1, from: "b1", request: request), at: now)
        activity.apply(.finished(channel: "c", seq: 1, outcome: BuildOutcome(exitCode: 1, duration: .seconds(3), log: "boom")), at: now)
        activity.apply(.received(channel: "c", seq: 2, from: "b1", request: request), at: now)
        activity.apply(.started(channel: "c", seq: 2), at: now)
        try store.save(activity)

        let mode = try FileManager.default.attributesOfItem(atPath: store.url.path)[.posixPermissions] as? Int
        #expect(mode == 0o600)
        let loaded = store.load()
        #expect(loaded.records.map(\.phase) == [.interrupted, .failed])
        #expect(loaded.records[1].log == ["boom"])
        #expect(loaded.records[1].receivedAt == now)
    }
}

@Suite struct GateLockTests {
    @Test func onlyOneGateAtATime() throws {
        let dir = try tempDir()
        defer { try? FileManager.default.removeItem(atPath: dir) }
        let url = URL(fileURLWithPath: "\(dir)/gate.lock")

        var first: GateLock? = try GateLock.acquire(owner: "Kiwi Bridge", url: url).get()
        guard case .failure(.heldBy(let who)) = GateLock.acquire(owner: "kb-gate", url: url) else {
            Issue.record("second gate got the lock")
            return
        }
        #expect(who == "Kiwi Bridge (pid \(getpid()))")
        #expect(first != nil)

        first = nil  // released
        let second = try GateLock.acquire(owner: "kb-gate", url: url).get()
        #expect(second.url == url)
    }

    @Test func configReadsTheSameFileAsKbGate() throws {
        let dir = try tempDir()
        defer { try? FileManager.default.removeItem(atPath: dir) }
        let url = URL(fileURLWithPath: "\(dir)/gate.json")
        try Data(#"{"channels":[{"alias":"kiwinotes","handle":"gate","folder":"/tmp/x"}]}"#.utf8).write(to: url)
        let config = try GateConfig.load(from: url)
        #expect(config.channels == [GateChannel(alias: "kiwinotes", handle: "gate", folder: "/tmp/x")])
        #expect(config.kiwiPath == nil)
    }
}
