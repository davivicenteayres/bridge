import Foundation
import Synchronization
import Testing
@testable import BridgeCore

@Suite struct StillWorkingTests {
    private let busy = SimSession.alive("aa11bb22", "b1", busy: true)
    private let idle = SimSession.alive("cc33dd44", "rev")
    private let other = SimSession.alive("ee55ff66", "b2", busy: true)

    private struct Shared: Decodable {
        struct Case: Decodable {
            var on: String
            var why: StillWorking.Why
            var names: [String]
            var waited: String
            var text: String
        }
        var wait: String
        var stop: String
        var keep: String
        var cost: String
        var cases: [Case]
    }

    @Test func bothAppsAskWithTheSameWords() throws {
        let repo = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let shared = try JSONDecoder().decode(Shared.self, from: Data(contentsOf: repo.appending(path: "Tests/shared/still-working.json")))
        #expect([StillWorking.wait, StillWorking.stop, StillWorking.keep, StillWorking.cost] == [shared.wait, shared.stop, shared.keep, shared.cost])
        #expect(Set(shared.cases.map(\.why)).count == 3)
        for one in shared.cases {
            let who = StillWorking(why: one.why, names: one.names, sessionIDs: [], waited: one.waited)
            #expect(who.words(on: one.on == "mac" ? .mac : .windows) == one.text)
        }
    }

    private func free(_ sim: WindowsSim, _ target: ModeTarget, _ store: ParkedSessionsStore) async -> (asked: StillWorking?, ok: Bool, text: String) {
        let bridge = sim.bridge(store: store) {
            $0.turnWaitTimeout = .seconds(180)
            $0.turnPollInterval = .seconds(5)
        }
        var (asked, ok, text) = (StillWorking?.none, false, "")
        for event in await collect(bridge.switchMode(to: target)) {
            if case .stillWorking(let who) = event { asked = who }
            if case .finished(let done, let said) = event { (ok, text) = (done, said) }
        }
        return (asked, ok, text)
    }

    private func stopsSomeone(_ log: [String]) -> Bool {
        log.contains { $0.hasPrefix("claude stop") || $0.hasPrefix("claude rm") || $0.hasPrefix("claude daemon") }
    }

    @Test func theWindowsStopsNobodyWhileSomeoneWorks() async throws {
        let sim = WindowsSim(sessions: [idle, busy])
        let store = try tempParkedStore()

        let said = await free(sim, .game(now: false), store)

        #expect(said.asked == StillWorking(why: .slow, names: ["b1"], sessionIDs: [busy.sessionID], waited: "3 min"))
        #expect(!said.ok && said.text == said.asked?.words(on: .windows))
        #expect(!stopsSomeone(sim.log))
        #expect(!store.exists, "um Windows com todos ligados não pode ficar dado como livre")
    }

    @Test func theJournalIsOnlyWrittenAfterTheWait() async throws {
        let store = try tempParkedStore()
        let sim = WindowsSim(sessions: [busy])
        let run = ModeRun(bridge: sim.bridge(store: store) { $0.waitClock = .stopped }, emit: { _ in })
        let task = Task { await run.toGame(.wait) }
        while !sim.log.contains("claude agents --json --all") { await Task.yield() }
        for _ in 0..<50 { await Task.yield() }
        #expect(!store.exists, "fechar a Bridge aqui não pode deixar o Windows dado como livre")
        task.cancel()
        _ = await task.value
    }

    @Test func aListThatFailsOnceIsNotEveryoneDone() async throws {
        let sim = WindowsSim(sessions: [busy])
        sim.set { $0.failedLists = 2..<4 }
        let said = await free(sim, .game(now: false), try tempParkedStore())
        #expect(said.asked?.why == .slow)
        #expect(!stopsSomeone(sim.log))
    }

    @Test func aListThatNeverComesBackAsksAndSaysSo() async throws {
        let sim = WindowsSim(sessions: [busy])
        sim.set { $0.failedLists = 2..<1000 }
        let said = await free(sim, .game(now: false), try tempParkedStore())
        #expect(said.asked?.why == .unread)
        #expect(said.text.contains("não consegui ver se os agentes terminaram"))
        #expect(!stopsSomeone(sim.log))
    }

    @Test func stoppingAnywayStopsWhoWasInTheQuestion() async throws {
        let sim = WindowsSim(sessions: [idle, busy])
        let store = try tempParkedStore()
        let said = await free(sim, .stopAnyway(knowing: [busy.sessionID]), store)
        #expect(said.ok && said.asked == nil)
        #expect(sim.log.contains("claude stop aa11bb22") && sim.log.contains("claude stop cc33dd44"))
        #expect(Set(try store.load()?.sessions.map(\.sessionID) ?? []) == [busy.sessionID, idle.sessionID])
    }

    @Test func stoppingAnywayAsksAgainAboutSomeoneNew() async throws {
        let sim = WindowsSim(sessions: [busy, other])
        let store = try tempParkedStore()
        let said = await free(sim, .stopAnyway(knowing: [busy.sessionID]), store)
        #expect(said.asked == StillWorking(why: .changed, names: ["b2"], sessionIDs: [busy.sessionID, other.sessionID], waited: "3 min"))
        #expect(!stopsSomeone(sim.log) && !store.exists)
    }

    @Test func whoeverStartsDuringTheWaitIsWaitedForAndWrittenDown() async throws {
        let sim = WindowsSim(sessions: [SimSession.alive("aa11bb22", "b1", busyPolls: 2)])
        let late = SimSession.alive("ee55ff66", "b2", busyPolls: 3)
        sim.set { $0.onList = [2: late] }
        let store = try tempParkedStore()
        let said = await free(sim, .game(now: false), store)
        #expect(said.ok)
        #expect(Set(try store.load()?.sessions.compactMap(\.name) ?? []) == ["b1", "b2"])
        #expect(sim.log.contains("claude stop ee55ff66"))
    }

    private func park(_ mac: MacSim, _ rule: TurnsRule, _ store: ParkedSessionsStore) async -> (asked: StillWorking?, outcomes: [String: ParkOutcome]) {
        let asked = Mutex<StillWorking?>(nil)
        let outcomes = await mac.parker(store: store, wait: .seconds(1)).park(await mac.agents(), rule) { event in
            if case .stillWorking(let who) = event { asked.withLock { $0 = who } }
        }
        return (asked.withLock { $0 }, outcomes)
    }

    @Test func theMacStopsNobodyEitherWhileSomeoneWorks() async throws {
        let mac = MacSim(sessions: [idle, busy])
        let store = try tempParkedStore()
        let said = await park(mac, .wait, store)
        #expect(said.asked == StillWorking(why: .slow, names: ["b1"], sessionIDs: [busy.sessionID], waited: "1 s"))
        #expect(said.outcomes == ["mac-bg:aa11bb22": .leftRunning(MacParker.stillWorking), "mac-bg:cc33dd44": .leftRunning(MacParker.waitedForOthers)])
        #expect(!stopsSomeone(mac.log) && !store.exists)
    }

    @Test func theMacAlsoAsksAgainAboutSomeoneNewAndKeepsAnUnreadListApart() async throws {
        let mac = MacSim(sessions: [busy, other])
        let store = try tempParkedStore()
        #expect(await park(mac, .stopAnyway(knowing: [busy.sessionID]), store).asked?.why == .changed)
        #expect(!stopsSomeone(mac.log) && !store.exists)
        #expect(await park(mac, .stopAnyway(knowing: [busy.sessionID, other.sessionID]), store).outcomes.values.allSatisfy { $0 == .parked })

        let blind = MacSim(sessions: [busy])
        blind.sim.set { $0.failedLists = 3..<1000 }
        #expect(await park(blind, .wait, try tempParkedStore()).asked?.why == .unread)
        #expect(!stopsSomeone(blind.log))
    }

    @Test func aBridgeThatRestartedStillKnowsWhomThePersonSaw() async throws {
        let suite = "kb-asked-\(UUID().uuidString)"
        defer { UserDefaults.standard.removePersistentDomain(forName: suite) }
        AskedNames(suite: suite).remember([busy.sessionID])
        let afterRestart = AskedNames(suite: suite).rule(now: true)
        #expect(afterRestart == .stopAnyway(knowing: [busy.sessionID]))

        let mac = MacSim(sessions: [busy, other])
        let store = try tempParkedStore()
        #expect(await park(mac, afterRestart, store).asked?.why == .changed)
        #expect(!stopsSomeone(mac.log) && !store.exists)

        #expect(AskedNames(suite: suite).rule(now: true) == .now)
        AskedNames(suite: suite).remember([busy.sessionID])
        #expect(AskedNames(suite: suite).rule(now: false) == .wait)
        #expect(AskedNames(suite: suite).rule(now: true) == .now)
    }

    @Test func whoOpensOnTheMacWhileOthersStopIsNamed() async throws {
        let mac = MacSim(sessions: [idle])
        let before = await mac.agents()
        mac.sim.set { $0.sessions.append(self.other) }
        let opened = Mutex<[String]?>(nil)
        var over = EloParkProgress(of: 1)
        let events = Mutex<[ParkEvent]>([])
        let outcomes = await mac.parker(store: try tempParkedStore(), wait: .seconds(1)).park(before, .wait) { event in
            events.withLock { $0.append(event) }
            if case .openedMeanwhile(let names) = event { opened.withLock { $0 = names } }
        }
        #expect(outcomes.count == 1 && outcomes.values.allSatisfy { $0 == .parked })
        #expect(opened.withLock { $0 }?.count == 1)
        for event in events.withLock({ $0 }) { _ = over.apply(event) }
        #expect(over.moved.problems.count == 1 && over.moved.problems[0].hasSuffix("continua rodando no Mac."))
        #expect(MacParker.openedNote(["b5"]) == "b5 abriu enquanto isso e continua ligado.")
        #expect(MacParker.openedNote(["b5", "b6"]) == "b5 e b6 abriram enquanto isso e continuam ligados." && MacParker.openedNote([]) == nil)
    }

    @Test func halfOffBringsBackOnlyWhoStopped() async throws {
        let windows = WindowsSim(sessions: [idle])
        let windowsStore = try tempParkedStore()
        let mac = MacSim(sessions: [busy])
        let macStore = try tempParkedStore()

        async let there = free(windows, .game(now: false), windowsStore)
        async let here = park(mac, .wait, macStore)
        #expect(await there.ok)
        #expect(await here.asked != nil)

        let reopened = ParkedSessionsStore(url: macStore.url)
        #expect(try reopened.load() == nil, "o Mac não desligou ninguém, nem depois de reabrir")
        #expect(await mac.parker(store: reopened).resume() == MacReturn())
        #expect(!mac.log.contains { $0.hasPrefix("claude --resume") })

        let back = await free(windows, .code, ParkedSessionsStore(url: windowsStore.url))
        #expect(back.ok)
        #expect(windows.sessions.filter(\.alive).map(\.shortID) == ["cc33dd44"])
    }

    @Test func overTheLinkTheAnswerCarriesTheQuestion() throws {
        let session = BackgroundSession(shortID: "aa11bb22", sessionID: busy.sessionID, name: "b1", cwd: "/x", kind: .background, startedAt: Date())
        let agent = try #require(Agent(session: session, on: .mac))
        let who = StillWorking(why: .slow, names: ["b1"], sessionIDs: [busy.sessionID], waited: "3 min")
        var park = EloParkProgress(of: 1)
        #expect(park.apply(.stillWorking(who)) == nil)
        #expect(park.apply(.done(agent, .leftRunning(MacParker.stillWorking))) == nil)
        #expect(park.moved == EloMoved(problems: [who.words(on: .mac)], stillWorking: who.words(on: .mac)))
        let plain = try JSONEncoder().encode(EloMoved(done: ["b1"]))
        #expect(!String(decoding: plain, as: UTF8.self).contains("stillWorking"))
    }
}
