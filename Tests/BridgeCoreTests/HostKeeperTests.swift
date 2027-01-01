import Foundation
import Synchronization
import TestSupport
import Testing

@testable import BridgeCore

private struct NoKeys: HostKeys {
    func orderPoint(of machine: HostMachine) throws -> Data? { nil }
    func makeOrderKey(of machine: HostMachine) throws -> Data { Data() }
    func signOrder(_ text: String, by machine: HostMachine) throws -> Data? { nil }
    func confirmPoint(of bridge: BridgeName) throws -> Data? { nil }
    func makeConfirmKey(for bridge: BridgeName) throws -> Data { Data() }
    func keepConfirmKey(of bridge: BridgeName) throws {}
    func deleteOrderKey(of machine: HostMachine) throws {}
    func deleteConfirmKey(of bridge: BridgeName) throws {}
    func confirm(_ box: HostBox) async -> HostConfirmed { .refused }
}

extension HostKeeper {
    func ask(_ request: HostRequest) async throws(HostUnasked) -> UInt64 {
        let errand = number()
        try await ask(request, as: errand)
        return errand
    }
}

@Suite struct HostKeeperTests {
    private final class Computer: Sendable {
        let pipes = Mutex<[FakeEloPipe]>([])
        let pauses = Mutex<[Duration]>([])
        let joinings = Mutex<[Bool]>([])
        let joiningStarts = Mutex(true)
        let list = Mutex(HostKeeperTests.list(1))
        let hasNothingToDo: Bool
        let most: Int
        let clock = Mutex(Duration.zero)
        let lasts = Mutex(Duration.zero)
        let holds = Mutex(false)
        let changesOnTheWayOut = Mutex(0)
        let saysReady = Mutex(true)
        let onNap = Mutex<(@Sendable () async -> Void)?>(nil)

        init(closingAfter most: Int, hasNothingToDo: Bool = false) {
            self.most = most
            self.hasNothingToDo = hasNothingToDo
        }

        func keeper(starts: Bool = true) -> HostKeeper {
            HostKeeper(
                list: { self.list.withLock { $0 } },
                open: { joining in
                    self.joinings.withLock { $0.append(joining) }
                    guard starts, !joining || self.joiningStarts.withLock({ $0 }) else { return nil }
                    let pipe = FakeEloPipe()
                    let count = self.pipes.withLock { pipes in
                        pipes.append(pipe)
                        return pipes.count
                    }
                    if joining || self.saysReady.withLock({ $0 }) { pipe.say(HostKeeperTests.ready) }
                    if count <= self.most, !joining { pipe.windows.finish() }
                    return HostTalk(pipe: pipe, keys: NoKeys()) {
                        let changes = self.changesOnTheWayOut.withLock { left in
                            defer { left = max(0, left - 1) }
                            return left > 0
                        }
                        if changes { self.list.withLock { $0 = HostKeeperTests.list(count + 1) } }
                        return self.hasNothingToDo
                    }
                },
                pause: { delay in
                    if self.holds.withLock({ $0 }) { try? await Task.sleep(for: WallClock.slowRunner * 10) }
                    let count = self.pauses.withLock { pauses in
                        pauses.append(delay)
                        return pauses.count
                    }
                    if !starts, count == 10 { self.list.withLock { $0 = nil } }
                    if self.hasNothingToDo { try? await Task.sleep(for: count < 5 ? .milliseconds(1) : .seconds(60)) }
                },
                awake: {
                    let lasted = self.lasts.withLock { $0 }
                    return self.clock.withLock { clock in
                        clock += lasted
                        return clock
                    }
                },
                nap: {
                    let once = self.onNap.withLock { nap in
                        defer { nap = nil }
                        return nap
                    }
                    if let once { return await once() }
                    try? await Task.sleep(for: .milliseconds(5))
                })
        }
    }

    private static let ready = #"{"ready":{"version":1}}"#

    private static func list(_ number: Int) -> HostList? {
        let folder = FileManager.default.temporaryDirectory.appending(path: "host-list-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try? Data(repeating: 1, count: number).write(to: folder.appending(path: "computers.json"))
        return HostList.read(in: folder)
    }

    @Test func withNothingToDoItWaitsForTheListToChangeOrForThePerson() async throws {
        let computer = Computer(closingAfter: 9, hasNothingToDo: true)
        let keeper = computer.keeper()
        var events = keeper.events.makeAsyncIterator()
        await keeper.start()
        #expect(await events.next() == .ready)
        #expect(await events.next() == .closed(.nothingToDo))
        for _ in 0..<500 where computer.pauses.withLock({ $0.count < 5 }) { try await Task.sleep(for: .milliseconds(5)) }
        #expect(computer.pauses.withLock { $0 } == Array(repeating: HostKeeper.restingLook, count: 5))
        #expect(computer.pipes.withLock { $0.count } == 1)
        await keeper.start()
        #expect(await events.next() == .ready)
        #expect(await events.next() == .closed(.nothingToDo))
        await keeper.stop()
    }

    @Test func stoppedForSomethingThatWasRefusedItOpensAgain() async throws {
        let computer = Computer(closingAfter: 0)
        let keeper = computer.keeper()
        var events = keeper.events.makeAsyncIterator()
        await keeper.start()
        #expect(await events.next() == .ready)
        await keeper.stop()
        await keeper.start()
        #expect(computer.pipes.withLock { $0.count } == 1)
        await keeper.resume()
        for _ in 0..<500 where computer.pipes.withLock({ $0.count }) < 2 { try await Task.sleep(for: .milliseconds(5)) }
        #expect(computer.pipes.withLock { $0.count } == 2)
        await keeper.stop()
    }

    @Test func readyJustAsTheTimeRunsOutStillTakesTheRequest() async throws {
        let computer = Computer(closingAfter: 0)
        computer.saysReady.withLock { $0 = false }
        let keeper = computer.keeper()
        computer.onNap.withLock {
            $0 = {
                for _ in 0..<500 where computer.pipes.withLock({ $0.isEmpty }) { try? await Task.sleep(for: .milliseconds(5)) }
                computer.pipes.withLock { $0.first }?.say(Self.ready)
                var events = keeper.events.makeAsyncIterator()
                #expect(await events.next() == .ready)
                computer.clock.withLock { $0 += HostKeeper.openingPatience }
            }
        }
        #expect(try await keeper.ask(.crossings) == 1)
        #expect(computer.pipes.withLock { $0.map(\.lines.count) } == [1])
        await keeper.stop()
    }

    @Test func aRequestGivenUpWhileItWaitsIsNeverSent() async throws {
        let computer = Computer(closingAfter: 0)
        computer.saysReady.withLock { $0 = false }
        let keeper = computer.keeper()
        computer.onNap.withLock {
            $0 = {
                for _ in 0..<500 where computer.pipes.withLock({ $0.isEmpty }) { try? await Task.sleep(for: .milliseconds(5)) }
                computer.pipes.withLock { $0.first }?.say(Self.ready)
                var events = keeper.events.makeAsyncIterator()
                #expect(await events.next() == .ready)
                withUnsafeCurrentTask { $0?.cancel() }
            }
        }
        let asking = Task { try await keeper.ask(.crossings) }
        await #expect(throws: HostUnasked.notOpen) { try await asking.value }
        #expect(computer.pipes.withLock { $0.map(\.lines.count) } == [0])
        await keeper.stop()
    }

    @Test func aProgramThatNeverSaysReadyIsGivenUpInTime() async {
        let computer = Computer(closingAfter: 0)
        computer.saysReady.withLock { $0 = false }
        let keeper = computer.keeper()
        computer.onNap.withLock { $0 = { computer.clock.withLock { $0 += HostKeeper.openingPatience } } }
        await #expect(throws: HostUnasked.notOpen) { try await keeper.ask(.crossings) }
        await keeper.stop()
    }

    @Test func aNumberIsNeverUsedAgainWhenTheProgramOpensAgain() async throws {
        let computer = Computer(closingAfter: 0)
        let keeper = computer.keeper()
        await keeper.start()
        let old = try await keeper.ask(.crossings)
        computer.pipes.withLock { $0.last }?.windows.finish()
        for _ in 0..<500 where computer.pipes.withLock({ $0.count < 2 }) { try await Task.sleep(for: .milliseconds(5)) }
        let new = try await keeper.ask(.setUnreadableAside)
        #expect(new != old)
        let pipe = try #require(computer.pipes.withLock { $0.last })
        await keeper.cancel(old)
        #expect(pipe.lines.count == 1)
        await keeper.cancel(new)
        #expect(pipe.lines.last?.contains(#""givesUp":{"errand":\#(new)}"#) == true)
        await keeper.stop()
    }

    @Test(arguments: [false, true]) func aRequestEndsTheWait(hasNothingToDo: Bool) async throws {
        let computer = Computer(closingAfter: 1, hasNothingToDo: hasNothingToDo)
        computer.holds.withLock { $0 = true }
        let keeper = computer.keeper()
        var events = keeper.events.makeAsyncIterator()
        await keeper.start()
        #expect(await events.next() == .ready)
        #expect(await events.next() == .closed(hasNothingToDo ? .nothingToDo : .hostGone))
        try await Task.sleep(for: .milliseconds(50))
        let asked = try await WallClock.time { try await keeper.ask(.crossings) }
        #expect(asked.value == 1 && asked.took < WallClock.slowRunner)
        #expect(computer.pipes.withLock { $0.count } == 2)
        await keeper.stop()
    }

    @Test func aProgramThatLastedIsOpenedSoonAgain() async {
        for (lasts, expected) in [(59, [2, 4, 8]), (60, [2, 2, 2])] {
            let computer = Computer(closingAfter: 3)
            computer.lasts.withLock { $0 = .seconds(lasts) }
            let keeper = computer.keeper()
            await keeper.start()
            for _ in 0..<500 where computer.pipes.withLock({ $0.count < 4 }) { try? await Task.sleep(for: .milliseconds(5)) }
            #expect(computer.pauses.withLock { $0 } == expected.map { Duration.seconds($0) })
            await keeper.stop()
        }
    }

    @Test func aChangeWhileTheProgramLeavesIsNotLost() async {
        let computer = Computer(closingAfter: 9, hasNothingToDo: true)
        computer.changesOnTheWayOut.withLock { $0 = 3 }
        let keeper = computer.keeper()
        await keeper.start()
        for _ in 0..<500 where computer.pauses.withLock({ $0.count < 5 }) { try? await Task.sleep(for: .milliseconds(5)) }
        #expect(computer.pipes.withLock { $0.count } == 4)
        #expect(computer.pauses.withLock { $0 } == [.seconds(2), .seconds(4), .seconds(8), HostKeeper.restingLook, HostKeeper.restingLook])
        await keeper.stop()
    }

    @Test func aRequestWithNothingToDoIsAnsweredWithoutWaiting() async {
        let computer = Computer(closingAfter: 99, hasNothingToDo: true)
        computer.saysReady.withLock { $0 = false }
        let keeper = computer.keeper()
        let refused = await WallClock.time {
            for _ in 0..<10 { await #expect(throws: HostUnasked.notOpen) { try await keeper.ask(.crossings) } }
        }
        #expect(refused.took < WallClock.slowRunner)
        let opened = computer.pipes.withLock { $0.count }
        #expect((1...10).contains(opened))
        await keeper.stop()
    }

    @Test func aChangeInTheListOpensItAgain() async throws {
        let computer = Computer(closingAfter: 1, hasNothingToDo: true)
        let keeper = computer.keeper()
        var events = keeper.events.makeAsyncIterator()
        await keeper.start()
        #expect(await events.next() == .ready)
        #expect(await events.next() == .closed(.nothingToDo))
        computer.list.withLock { $0 = Self.list(2) }
        #expect(await events.next() == .ready)
        await keeper.stop()
    }

    @Test func withoutComputersNothingOpens() async {
        let computer = Computer(closingAfter: 0)
        computer.list.withLock { $0 = nil }
        let keeper = computer.keeper()
        await keeper.start()
        await #expect(throws: HostUnasked.nothingKept) { try await keeper.ask(.crossings) }
        await keeper.stop()
        #expect(computer.pipes.withLock { $0.isEmpty })
    }

    @Test func theProgramThatFallsIsOpenedAgainAndTakesRequests() async throws {
        let computer = Computer(closingAfter: 2)
        let keeper = computer.keeper()
        await keeper.start()
        await keeper.start()
        var heard: [HostEvent] = []
        for await event in keeper.events {
            heard.append(event)
            if heard.count == 5 { break }
        }
        #expect(heard == [.ready, .closed(.hostGone), .ready, .closed(.hostGone), .ready])
        #expect(computer.pauses.withLock { $0 } == [.seconds(2), .seconds(4)])
        #expect(try await keeper.ask(.crossings) == 1)
        await keeper.stop()
        #expect(computer.pipes.withLock { $0.count } == 3)
        #expect(computer.pipes.withLock { $0.last?.closed } == true)
        await #expect(throws: HostUnasked.notOpen) { try await keeper.ask(.crossings) }
    }

    @Test func aProgramThatOpensAgainStillKnowsTheScreenIsSeen() async {
        let computer = Computer(closingAfter: 1)
        let keeper = computer.keeper()
        await keeper.watch(true)
        await keeper.inSight(true)
        await keeper.start()
        var ready = 0
        for await event in keeper.events where event == .ready {
            ready += 1
            if ready == 2 { break }
        }
        await keeper.watch(true)
        await keeper.watch(false)
        await keeper.inSight(true)
        await keeper.inSight(false)
        let said = computer.pipes.withLock { $0.map(\.lines) }
        #expect(said.last == [#"{"watch":true}"#, #"{"inSight":true}"#, #"{"watch":false}"#, #"{"inSight":false}"#])
        await keeper.stop()
    }

    @Test func aProgramThatNeverStartsIsTriedLessAndLess() async {
        let computer = Computer(closingAfter: 0)
        let keeper = computer.keeper(starts: false)
        await keeper.start()
        for _ in 0..<500 where computer.pauses.withLock({ $0.count < 10 }) { try? await Task.sleep(for: .milliseconds(5)) }
        let expected = [2, 4, 8, 16, 32, 64, 128, 256, 300, 300].map { Duration.seconds($0) }
        #expect(computer.pauses.withLock { $0 } == expected)
        await keeper.stop()
    }

    @Test(arguments: [HostRequest.login(with: .github), .join]) func theFirstEntryOpensItWithoutAList(_ request: HostRequest) async throws {
        let computer = Computer(closingAfter: 0)
        computer.list.withLock { $0 = nil }
        let keeper = computer.keeper()
        await keeper.start()
        #expect(computer.joinings.withLock { $0.isEmpty })
        #expect(try await keeper.ask(request) == 1)
        #expect(computer.joinings.withLock { $0 } == [true])
        #expect(try await keeper.ask(.account) == 2)
        #expect(computer.pipes.withLock { $0.map(\.lines.count) } == [2])
        await keeper.stop()
    }

    @Test func withAListButNoBridgeTheAccountStillAnswers() async throws {
        let computer = Computer(closingAfter: 99, hasNothingToDo: true)
        computer.saysReady.withLock { $0 = false }
        let keeper = computer.keeper()
        await #expect(throws: HostUnasked.notOpen) { try await keeper.ask(.crossings) }
        _ = try await keeper.ask(.account)
        #expect(computer.joinings.withLock { $0.last } == true)
        #expect(computer.joinings.withLock { $0.filter { $0 }.count } == 1)
        await keeper.stop()
    }

    @Test func whatIsKeptAndDoesNotOpenIsNotTheSameAsNothingKept() async {
        let computer = Computer(closingAfter: 0)
        computer.joiningStarts.withLock { $0 = false }
        computer.holds.withLock { $0 = true }
        let keeper = computer.keeper(starts: false)
        await #expect(throws: HostUnasked.notOpen) { try await keeper.ask(.account) }
        computer.list.withLock { $0 = nil }
        await #expect(throws: HostUnasked.nothingKept) { try await keeper.ask(.account) }
        await keeper.stop()
    }

    @Test func lookingAtTheAccountNeverOpensItWithoutAList() async {
        let computer = Computer(closingAfter: 0)
        computer.list.withLock { $0 = nil }
        let keeper = computer.keeper()
        await #expect(throws: HostUnasked.nothingKept) { try await keeper.ask(.account) }
        #expect(computer.joinings.withLock { $0.isEmpty })
        await keeper.stop()
    }

    @Test(arguments: [
        (HostRequest.startAgain, HostEnded.startAgain, #""startAgain""#),
        (.switchAccount, .switchedAccount(hasLeft: true), #"{"switchedAccount":{"hasLeft":true}}"#),
    ])
    func startingAgainLetsTheNextLoginReachTheNewProgram(asked: HostRequest, ended: HostEnded, said: String) async throws {
        let computer = Computer(closingAfter: 0, hasNothingToDo: true)
        let keeper = computer.keeper()
        var events = keeper.events.makeAsyncIterator()
        await keeper.start()
        #expect(await events.next() == .ready)
        let errand = try await keeper.ask(asked)
        let old = try #require(computer.pipes.withLock { $0.first })
        old.say(#"{"news":{"errand":\#(errand),"what":{"ended":\#(said)}}}"#)
        #expect(await events.next() == .news(errand: errand, .ended(ended)))
        async let login = keeper.ask(.login(with: .github))
        try await Task.sleep(for: .milliseconds(60))
        #expect(old.lines.count == 1)
        old.windows.finish()
        _ = try await login
        #expect(computer.joinings.withLock { $0 } == [false, true])
        #expect(computer.pipes.withLock { $0.last?.lines.last?.contains("login") } == true)
        await keeper.stop()
    }

    @Test(arguments: [false, true]) func aProgramThatWillNotOpenToJoinIsTriedOnce(hasList: Bool) async {
        let computer = Computer(closingAfter: 0)
        if !hasList { computer.list.withLock { $0 = nil } }
        computer.joiningStarts.withLock { $0 = false }
        computer.holds.withLock { $0 = true }
        let keeper = computer.keeper()
        await #expect(throws: HostUnasked.notOpen) { try await keeper.ask(.join) }
        #expect(computer.joinings.withLock { $0.filter { $0 }.count } == 1)
        await keeper.stop()
    }

    @Test func whoIsInAnAccountCountsWithoutAnyComputer() throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: "host-keeper-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try Data("{}".utf8).write(to: folder.appending(path: "you.json"))
        let entered = try #require(HostList.read(in: folder))
        try Data("{}".utf8).write(to: folder.appending(path: "computers.json"))
        #expect(HostList.read(in: folder) != entered)
    }

    @Test func aListThatCannotBeReadStillCountsAsOne() throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: "host-keeper-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        #expect(!(HostList.read(in: folder) != nil))
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        #expect(!(HostList.read(in: folder) != nil))
        let list = folder.appending(path: "computers.json")
        try FileManager.default.createSymbolicLink(at: list, withDestinationURL: folder.appending(path: "nowhere"))
        #expect((HostList.read(in: folder) != nil))
    }
}
