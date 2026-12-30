import Foundation
import Testing

@testable import BridgeCore

@Suite struct HostGuardTests {
    private struct Shared: Decodable {
        struct Asked: Decodable {
            struct Line: Decodable {
                struct Asks: Decodable {
                    let what: What
                }
                let asks: Asks
            }
            let line: Line
            let text: String
        }
        let asks: [Asked]
    }

    private struct Wants: Decodable {
        struct Line: Decodable {
            struct Wanted: Decodable {
                let what: JSON
            }
            let wants: Wanted
        }
        let wants: [Line]
    }

    private indirect enum JSON: Decodable, Equatable {
        case text(String)
        case object([String: JSON])

        init(from decoder: any Decoder) throws {
            let container = try decoder.singleValueContainer()
            if let text = try? container.decode(String.self) {
                self = .text(text)
            } else {
                self = .object(try container.decode([String: JSON].self))
            }
        }
    }

    private struct What: Decodable {
        struct Confirm: Decodable {
            let bridge: String
            let what: HostToConfirm
        }
        let signOrder: HostOrder?
        let confirm: Confirm?
    }

    private static let file = URL(filePath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().appending(path: "shared/host-link.json")
    private static let agent = "4c86d518-b982-4015-a022-6f47f914e501"
    private static let landing = HostLanding(name: "docs-1", preset: "docs", project: "side-project")
    private static let opening = HostOpening(preset: "docs", name: "b1", message: "olá, \"mundo\"\n/ fim")

    private let there: HostMachine
    private let bridge: BridgeName
    private let orders: [HostOrder]
    private let toConfirm: [HostToConfirm]

    init() throws {
        there = try #require(HostMachine(String(repeating: "02", count: 32)))
        bridge = try #require(BridgeName(String(repeating: "ab", count: 16)))
        let asks = try JSONDecoder().decode(Shared.self, from: Data(contentsOf: Self.file)).asks
        orders = asks.compactMap(\.line.asks.what.signOrder)
        toConfirm = asks.compactMap(\.line.asks.what.confirm?.what)
    }

    private var requests: [HostRequest] {
        [
            .agents(on: there), .stop(on: there, agent: Self.agent), .open(on: there, Self.opening),
            .say(on: there, agent: Self.agent, text: "duas linhas\ne um é"),
            .sendAway(to: there, agent: Self.agent, Self.landing), .bringHere(from: there, agent: Self.agent, Self.landing),
        ]
    }

    private func keeping(_ request: HostRequest) -> HostGuard {
        var kept = HostGuard()
        kept.keep(request, as: 7)
        return kept
    }

    @Test func bothSidesReadAndSignTheSameWords() throws {
        let asks = try JSONDecoder().decode(Shared.self, from: Data(contentsOf: Self.file)).asks
        #expect(asks.count == 12)
        for ask in asks {
            let what = ask.line.asks.what
            #expect((what.signOrder?.orderText ?? what.confirm?.what.text) == ask.text)
        }
    }

    @Test func whatThePersonAsksGoesInTheWordsTheHostReads() throws {
        let wants = try JSONDecoder().decode(Wants.self, from: Data(contentsOf: Self.file)).wants
        let all =
            requests + [
                .turnOnHere(agent: Self.agent), .cancelComing(crossing: String(repeating: "a", count: 32)), .crossings, .setUnreadableAside,
            ]
        #expect(wants.count == all.count)
        for (shared, request) in zip(wants, all) {
            #expect(try JSONDecoder().decode(JSON.self, from: JSONEncoder().encode(request)) == shared.wants.what)
        }
    }

    @Test func onlyTheOrderOfTheRequestIsSignedAndOnlyOnce() {
        for (at, request) in requests.enumerated() {
            for (other, order) in orders.enumerated() {
                var kept = keeping(request)
                let isFree = order.action == .agents
                let first = kept.judge(signing: order, for: 7)
                #expect(first == (at == other || isFree ? .sign(order.orderText) : .refuse), "\(at) \(other)")
                #expect(kept.judge(signing: order, for: 7) == (isFree ? .sign(order.orderText) : .refuse))
                #expect(isFree || kept.judge(signing: order, for: 8) == .refuse)
                #expect(isFree || kept.judge(signing: order, for: nil) == .refuse)
            }
        }
    }

    @Test func aRequestThatWasDroppedSignsAndAsksNothing() {
        for (request, order) in zip(requests, orders).dropFirst() {
            var kept = keeping(request)
            kept.drop(7)
            #expect(kept.judge(signing: order, for: 7) == .refuse)
            for what in toConfirm { #expect(kept.judge(confirming: what, with: bridge, for: 7) == .refuse) }
        }
    }

    @Test func theBoxShowsTheRequestAndOnlyTheConfirmedOrderIsSigned() throws {
        for (request, order) in zip(requests, orders).dropFirst(2) {
            var kept = keeping(request)
            let what = HostToConfirm.order(order)
            let box = HostBox(errand: 7, request: request, shows: .request, bridge: bridge, text: order.confirmText)
            #expect(kept.judge(confirming: what, with: bridge, for: 7) == .ask(box))
            #expect(kept.judge(confirming: what, with: bridge, for: 7) == .refuse)
            #expect(kept.judge(signing: try again(order), for: 7) == .refuse)
            #expect(kept.judge(signing: order, for: 7) == .sign(order.orderText))
        }
    }

    @Test func thePassIsAskedOnceAndOnlyForTheComputerOfTheRequest() throws {
        for case .pass(let pass) in toConfirm {
            var kept = keeping(requests[1])
            let box = HostBox(errand: 7, request: requests[1], shows: .pass(pass.allows), bridge: bridge, text: pass.text)
            #expect(kept.judge(confirming: .pass(pass), with: bridge, for: 7) == .ask(box))
            #expect(kept.judge(confirming: .pass(pass), with: bridge, for: 7) == .refuse)
            let elsewhere = try #require(HostMachine(String(repeating: "09", count: 32)))
            var other = keeping(.stop(on: elsewhere, agent: Self.agent))
            #expect(other.judge(confirming: .pass(pass), with: bridge, for: 7) == .refuse)
            #expect(other.judge(signing: orders[1], for: 7) == .refuse)
        }
    }

    @Test func theSameLetterWrittenAnotherWayIsAnotherText() {
        var kept = keeping(.say(on: there, agent: Self.agent, text: "duas linhas\ne um e\u{301}"))
        #expect(kept.judge(signing: orders[3], for: 7) == .refuse)
    }

    @Test func aMachineOrANonceThatIsNotOneIsNeverRead() {
        for machine in ["", String(repeating: "0", count: 63), String(repeating: "A", count: 64), String(repeating: "0", count: 63) + "\n"] {
            #expect(HostMachine(machine) == nil)
        }
        #expect(HostNonce(Data(repeating: 1, count: 31)) == nil)
    }

    private func again(_ order: HostOrder) throws -> HostOrder {
        let nonce = try #require(HostNonce(Data(repeating: 4, count: 32)))
        return HostOrder(from: order.from, to: order.to, action: order.action, data: order.data, nonce: nonce)
    }
}
