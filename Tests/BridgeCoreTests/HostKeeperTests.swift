import Foundation
import Synchronization
import Testing

@testable import BridgeCore

private struct NoKeys: HostKeys {
    func orderPoint() throws -> Data? { nil }
    func makeOrderKey() throws -> Data { Data() }
    func signOrder(_ text: String) throws -> Data? { nil }
    func confirmPoint(of bridge: BridgeName) throws -> Data? { nil }
    func deleteConfirmKey(of bridge: BridgeName) throws {}
    func confirm(_ box: HostBox) async -> Data? { nil }
}

@Suite struct HostKeeperTests {
    private final class Computer: Sendable {
        let pipes = Mutex<[FakeEloPipe]>([])
        let pauses = Mutex<[Duration]>([])
        let hasComputers = Mutex(true)
        let most: Int

        init(closingAfter most: Int) { self.most = most }

        func keeper(starts: Bool = true) -> HostKeeper {
            HostKeeper(
                hasComputers: { self.hasComputers.withLock { $0 } },
                open: {
                    guard starts else { return nil }
                    let pipe = FakeEloPipe()
                    let count = self.pipes.withLock { pipes in
                        pipes.append(pipe)
                        return pipes.count
                    }
                    pipe.say(#"{"ready":{"version":1}}"#)
                    if count <= self.most { pipe.windows.finish() }
                    return HostTalk(pipe: pipe, keys: NoKeys())
                },
                pause: { delay in
                    let count = self.pauses.withLock { pauses in
                        pauses.append(delay)
                        return pauses.count
                    }
                    if !starts, count == 10 { self.hasComputers.withLock { $0 = false } }
                })
        }
    }

    @Test func withoutComputersNothingOpens() async {
        let computer = Computer(closingAfter: 0)
        computer.hasComputers.withLock { $0 = false }
        let keeper = computer.keeper()
        await keeper.start()
        await #expect(throws: HostUnasked.notOpen) { try await keeper.ask(.crossings) }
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

    @Test func aProgramThatNeverStartsIsTriedLessAndLess() async {
        let computer = Computer(closingAfter: 0)
        let keeper = computer.keeper(starts: false)
        await keeper.start()
        for _ in 0..<500 where computer.pauses.withLock({ $0.count < 10 }) { try? await Task.sleep(for: .milliseconds(5)) }
        let expected = [2, 4, 8, 16, 32, 64, 128, 256, 300, 300].map { Duration.seconds($0) }
        #expect(computer.pauses.withLock { $0 } == expected)
        await keeper.stop()
    }

    @Test func aListThatCannotBeReadStillCountsAsOne() throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: "host-keeper-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        #expect(!HostKeeper.hasComputers(in: folder))
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        #expect(!HostKeeper.hasComputers(in: folder))
        let list = folder.appending(path: "computers.json")
        try FileManager.default.createSymbolicLink(at: list, withDestinationURL: folder.appending(path: "nowhere"))
        #expect(HostKeeper.hasComputers(in: folder))
    }
}
