import Foundation
import Synchronization
import Testing

@testable import BridgeCore
@testable import KiwiBridge

private actor NumberedDesk: HostDesk {
    nonisolated let events: AsyncStream<HostEvent>
    private(set) var asked: [UInt64: HostRequest] = [:]
    private var last: UInt64 = 0

    init() { (events, _) = AsyncStream.makeStream() }

    func start() {}
    func stop() {}
    func resume() {}
    func number() -> UInt64 {
        last += 1
        return last
    }
    func ask(_ request: HostRequest, as errand: UInt64) { asked[errand] = request }
    func cancel(_ errand: UInt64) {}
    func typed(_ number: String, for errand: UInt64) -> Bool { true }
    func goesOn(_ errand: UInt64) {}
    func watch(_ isWatched: Bool) {}
}

@MainActor @Suite("Do pedido até a frase que a caixa do Touch ID recebe")
struct HostBoxTests {
    private struct Opened: Equatable {
        let shows: HostBox.Shows
        let typed: String?
        let phrase: String

        init(_ phrase: String, _ shows: HostBox.Shows = .request, typed: String? = nil) {
            (self.shows, self.typed, self.phrase) = (shows, typed, phrase)
        }
    }

    private static let watches = Opened(
        "deixar este computador ver e parar os agentes do computador “Servidor” durante 24 horas", .pass(.lookAndStop))

    private let phrases: HostPhrases
    private let server: HostComputer
    private let bridge: BridgeName

    init() throws {
        let resources = URL(filePath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent().appending(path: "Resources")
        phrases = try #require(HostPhrases.load(resources.appending(path: "\(HostPhrases.folder)/\(HostPhrases.fileName).json")))
        server = try #require(HostComputer.demo)
        bridge = try #require(BridgeName(String(repeating: "ab", count: 16)))
    }

    private func opened(by request: HostRequest) -> Opened? {
        switch request {
        case .agents, .stop, .code, .stays(.here, _, _, _): Self.watches
        case .open: Opened("abrir o agente “docs” no computador “Servidor”")
        case .say: Opened("mandar a sua mensagem ao agente “docs” no computador “Servidor”")
        case .sendAway: Opened("levar o agente “docs” para o computador “Servidor”")
        case .bringHere: Opened("trazer o agente “docs” do computador “Servidor” para cá")
        case .join: Opened("juntar este computador ao que mostra o número 042 917", typed: "042917")
        case .vouch(_, let typed):
            typed.map { Opened("autorizar em “Servidor” o computador que mostra o número 042 917", typed: $0) }
        case .stays(.there, _, _, _), .turnOnHere, .cancelComing, .crossings, .sawKeptAside, .setUnreadableAside, .login, .logout, .account, .wasNotMe,
            .deleteAccount,
            .cancelDeletion, .forget, .startAgain, .switchAccount, .renameMe, .choosePhoto, .useAccountPhoto, .removePhoto, .nameComputer:
            nil
        }
    }

    private func box(_ request: HostRequest, askedBy ask: (HostModel) -> Void) async throws -> (HostModel, HostBox) {
        let desk = NumberedDesk()
        let model = HostModel(desk: desk, phrases: phrases)
        model.hasAccounts()
        model.hear(.computers([server]))
        ask(model)
        for _ in 0..<1000 where await !desk.asked.values.contains(request) { try await Task.sleep(for: .milliseconds(5)) }
        let errand = try #require(await desk.asked.first { $0.value == request }?.key)
        let one = opened(by: request)
        return (model, HostBox(errand: errand, request: request, shows: one?.shows ?? .request, bridge: bridge, text: "", typed: one?.typed))
    }

    private func confirm(_ box: HostBox, with model: HostModel) async -> (HostConfirmed, phrases: [String], log: [String]) {
        let heard = Mutex<[String]>([])
        let log = Mutex<[String]>([])
        let keys = HostChipKeys(
            says: { line in log.withLock { $0.append(line) } },
            touch: { _, phrase in
                heard.withLock { $0.append(phrase) }
                return .signed(Data([1]))
            }, reason: { await model.reason($0) })
        let confirmed = await keys.confirm(box)
        return (confirmed, heard.withLock { $0 }, log.withLock { $0 })
    }

    @Test("cada pedido que abre a caixa chega lá com a sua frase")
    func eachRequestHasItsPhrase() async throws {
        let there = server.machine
        let landing = HostLanding(name: "docs", preset: "builder")
        let opening = HostOpening(preset: "builder", name: "docs")
        let asked: [HostRequest] = [
            .agents(on: there), .stop(on: there, agent: "a"), .open(on: there, opening), .say(on: there, agent: "a", text: "oi"),
            .sendAway(to: there, agent: "a", landing), .bringHere(from: there, agent: "a", landing), .join,
            .vouch(request: 4, typed: "042917"),
        ]
        for request in asked {
            let (model, box) = try await box(request) { model in
                switch request {
                case .join: model.account?.join()
                case .vouch(_, let typed):
                    model.hear(.vouchAsked([HostVouchAsked(request: 4, on: there, secondsLeft: 240, joins: nil, answered: false)]))
                    model.account?.vouch(typed)
                default: model.ask(request, HostShown(agent: "docs", there: "Servidor"))
                }
            }
            let (confirmed, phrases, log) = await confirm(box, with: model)
            #expect(confirmed == .signed(Data([1])) && phrases == [opened(by: request)?.phrase] && log.isEmpty, "\(request)")
        }
    }

    @Test("sem frase, a caixa não abre, e isso é erro nosso, com linha no log")
    func noPhraseIsOurFailure() async throws {
        for request in [HostRequest.forget(server.machine), .deleteAccount(with: .github), .logout] {
            #expect(opened(by: request) == nil)
            let (model, box) = try await box(request) { model in
                model.account?.presence = DemoOwnerCheck(holds: false, declines: false)
                model.account?.act(request)
            }
            let (confirmed, phrases, log) = await confirm(box, with: model)
            #expect(confirmed == .failed && phrases.isEmpty && log == ["a caixa do Touch ID falhou: o pedido não tem frase."])
        }
        let (model, join) = try await box(.join) { $0.account?.join() }
        let another = HostBox(errand: join.errand + 1, request: .join, shows: .request, bridge: bridge, text: "", typed: "042917")
        #expect(model.reason(another) == nil && model.reason(join) != nil)
    }
}
