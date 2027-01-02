import CryptoKit
import Foundation
import Synchronization
import TestSupport
import Testing

@testable import BridgeCore

private struct TestKeys: HostKeys, Decodable {
    let machine: String
    let orders: Data
    let confirms: [String: Data]

    private enum CodingKeys: String, CodingKey { case machine, orders, confirms }

    init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        machine = try container.decode(String.self, forKey: .machine)
        orders = Data(try container.decode([UInt8].self, forKey: .orders))
        confirms = try container.decode([String: [UInt8]].self, forKey: .confirms).mapValues { Data($0) }
    }

    private func key(of asked: HostMachine) throws -> P256.Signing.PrivateKey? {
        asked.text == machine ? try P256.Signing.PrivateKey(derRepresentation: orders) : nil
    }

    func orderPoint(of machine: HostMachine) throws -> Data? { try key(of: machine)?.publicKey.x963Representation }
    func makeOrderKey(of machine: HostMachine) throws -> Data { throw CocoaError(.featureUnsupported) }
    func deleteOrderKey(of machine: HostMachine) throws {}
    func signOrder(_ text: String, by machine: HostMachine) throws -> Data? {
        try key(of: machine)?.signature(for: Data(text.utf8)).rawRepresentation
    }
    func confirmPoint(of bridge: BridgeName) throws -> Data? { confirms[bridge.text] }
    func makeConfirmKey(for bridge: BridgeName) throws -> Data { throw CocoaError(.featureUnsupported) }
    func keepConfirmKey(of bridge: BridgeName) throws {}
    func deleteConfirmKey(of bridge: BridgeName) throws {}
    func confirm(_ box: HostBox) async -> HostConfirmed { .refused }
}

@Suite(
    "O bridge-host verdadeiro, aberto pelo HostKeeper: só no CI, porque abre a rede", .serialized, .timeLimit(.minutes(2)),
    .enabled(if: ProcessInfo.processInfo.environment["KB_REAL_HOST"] != nil)
) struct RealHostTests {
    private let program: URL
    private let homes: URL
    private let keys: TestKeys

    init() throws {
        let set = ProcessInfo.processInfo.environment
        program = URL(filePath: try #require(set["KB_REAL_HOST"]))
        homes = URL(filePath: try #require(set["KB_REAL_HOMES"]))
        keys = try JSONDecoder().decode(TestKeys.self, from: Data(contentsOf: homes.appending(path: "keys.json")))
    }

    private func keeper(at home: String, said: @escaping @Sendable (String) -> Void) -> HostKeeper {
        let home = homes.appending(path: home)
        setenv("HOME", home.path, 1)
        let folder = home.appending(path: "Library/Application Support/KiwiBridge/computers")
        return HostKeeper(
            list: { HostList.read(in: folder) },
            open: { [program, keys] joining in HostTalk.open(program, joining: joining, keys: keys, says: said) })
    }

    private func running() async throws -> Int {
        let look = try await TestProcess.run("/usr/bin/pgrep", ["-f", "^\(program.path)"])
        return look.out.split(separator: "\n").count
    }

    private func closes(_ keeper: HostKeeper) async throws {
        #expect(try await running() == 1)
        let took = await WallClock.time { await keeper.stop() }
        for _ in 0..<40 where try await running() > 0 { try await Task.sleep(for: .milliseconds(100)) }
        #expect(try await running() == 0, "stop levou \(took.took)")
    }

    @Test func withoutAListItOnlyOpensToJoin() async throws {
        let said = Mutex<[String]>([])
        let keeper = keeper(at: "empty") { line in said.withLock { $0.append(line) } }
        var events = keeper.events.makeAsyncIterator()
        await keeper.start()
        await #expect(throws: HostUnasked.nothingKept) { try await keeper.ask(.account) }
        try await Task.sleep(for: .seconds(3))
        #expect(try await running() == 0)
        let errand = try await keeper.ask(.login(with: .github))
        #expect(await events.next() == .ready)
        let look = try await keeper.ask(.account)
        var left = [errand, look]
        while !left.isEmpty, let event = await events.next() {
            if case .computers(let all) = event {
                #expect(all.isEmpty)
                continue
            }
            if case .you(let you) = event {
                #expect(you.name == nil && you.photo == nil)
                continue
            }
            if case .standing(let standing) = event {
                #expect(standing == .fine)
                continue
            }
            if case .vouchAsked(let all) = event {
                #expect(all.isEmpty)
                continue
            }
            if case .guests(let count) = event {
                #expect(count == 0)
                continue
            }
            if case .closed = event {
                Issue.record("fechou: \(said.withLock { $0 })")
                break
            }
            #expect(event == .news(errand: left.removeFirst(), .ended(.notDone(.noServer))))
        }
        #expect(said.withLock { $0.contains { $0.contains("aberto.") } })
        try await closes(keeper)
    }

    @Test func whoEnteredAndJoinedNothingIsStillThereWhenItOpensAgain() async throws {
        for _ in 0..<2 {
            let said = Mutex<[String]>([])
            let keeper = keeper(at: "entered") { line in said.withLock { $0.append(line) } }
            var events = keeper.events.makeAsyncIterator()
            await keeper.start()
            #expect(await events.next() == .ready, "\(said.withLock { $0 })")
            var (computers, you): ([HostComputer]?, HostYou?) = (nil, nil)
            while computers == nil || you == nil, let event = await events.next() {
                switch event {
                case .computers(let all): computers = all
                case .you(let one): you = one
                case .closed:
                    Issue.record("fechou: \(said.withLock { $0 })")
                    return await keeper.stop()
                default: break
                }
            }
            #expect(computers?.isEmpty == true && you?.name == "Pessoa de Teste" && you?.provider == .github)
            try await closes(keeper)
        }
    }

    @Test func withAListItOpensByItselfAndLeavesWithTheBridge() async throws {
        let said = Mutex<[String]>([])
        let keeper = keeper(at: "home") { line in said.withLock { $0.append(line) } }
        var events = keeper.events.makeAsyncIterator()
        await keeper.start()
        #expect(await events.next() == .ready, "\(said.withLock { $0 })")
        var (computers, you): ([HostComputer]?, HostYou?) = (nil, nil)
        while computers == nil || you == nil, let event = await events.next() {
            switch event {
            case .computers(let all): computers = all
            case .you(let one): you = one
            case .closed:
                Issue.record("fechou: \(said.withLock { $0 })")
                return await keeper.stop()
            default: break
            }
        }
        #expect(computers?.count == 1 && you?.name == nil && you?.photo == nil)
        try await closes(keeper)
    }
}
