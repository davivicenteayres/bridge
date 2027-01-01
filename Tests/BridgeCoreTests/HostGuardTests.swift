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
        case number(UInt64)
        case object([String: JSON])
        case flag(Bool)
        case nothing

        init(from decoder: any Decoder) throws {
            let container = try decoder.singleValueContainer()
            if container.decodeNil() {
                self = .nothing
            } else if let text = try? container.decode(String.self) {
                self = .text(text)
            } else if let flag = try? container.decode(Bool.self) {
                self = .flag(flag)
            } else if let number = try? container.decode(UInt64.self) {
                self = .number(number)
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
    private let tree: HostTree
    private let bridge: BridgeName
    private let orders: [HostOrder]
    private let looking: HostOrder
    private let toConfirm: [HostToConfirm]

    init() throws {
        there = try #require(HostMachine(String(repeating: "02", count: 32)))
        tree = try #require(HostTree(String(repeating: "ab", count: 20)))
        bridge = try #require(BridgeName(String(repeating: "ab", count: 16)))
        let asks = try JSONDecoder().decode(Shared.self, from: Data(contentsOf: Self.file)).asks
        let signs = asks.compactMap(\.line.asks.what.signOrder)
        orders = signs.filter { $0.action != .code }
        looking = try #require(signs.first { $0.action == .code })
        toConfirm = asks.compactMap(\.line.asks.what.confirm?.what)
    }

    private var requests: [HostRequest] {
        [
            .agents(on: there), .stop(on: there, agent: Self.agent), .open(on: there, Self.opening),
            .say(on: there, agent: Self.agent, text: "duas linhas\ne um é"),
            .sendAway(to: there, agent: Self.agent, Self.landing), .bringHere(from: there, agent: Self.agent, Self.landing),
            .bringHere(from: there, agent: Self.agent, Self.landing, code: tree),
        ]
    }

    private func keeping(_ request: HostRequest) -> HostGuard {
        var kept = HostGuard()
        kept.keep(request, as: 7)
        return kept
    }

    @Test func bothSidesReadAndSignTheSameWords() throws {
        let asks = try JSONDecoder().decode(Shared.self, from: Data(contentsOf: Self.file)).asks
        #expect(asks.count == 16)
        for ask in asks {
            let what = ask.line.asks.what
            #expect((what.signOrder?.orderText ?? what.confirm?.what.text) == ask.text)
        }
    }

    @Test func whatThePersonAsksGoesInTheWordsTheHostReads() throws {
        let text = try String(contentsOf: Self.file, encoding: .utf8)
        let pixels = Data(repeating: 7, count: 49_152)
        let photo = try #require(HostPhoto(pixels: pixels))
        let shared = Data(text.replacing("PHOTO", with: pixels.base64EncodedString()).utf8)
        let wants = try JSONDecoder().decode(Wants.self, from: shared).wants
        let (a, b) = (String(repeating: "a", count: 32), String(repeating: "b", count: 32))
        let first: [HostRequest] = [
            .sendAway(to: there, agent: Self.agent, Self.landing, code: tree), .bringHere(from: there, agent: Self.agent, Self.landing, code: tree),
            .code(on: nil, agent: Self.agent), .code(on: there, agent: Self.agent),
        ]
        let stuck: [HostRequest] = [
            .turnOnHere(crossing: a, may: .turnOnAnyway),
            .turnOnHere(crossing: a, may: .takeBack),
            .stays(.here, crossing: a, on: there, agent: Self.agent),
            .stays(.there, crossing: a, on: there, agent: Self.agent),
            .cancelComing(crossing: a), .crossings,
            .sawKeptAside(crossing: b, isTalk: false),
            .sawKeptAside(crossing: b, isTalk: true), .setUnreadableAside,
        ]
        let last: [HostRequest] = [
            .login(with: .github), .login(with: .google), .logout, .account, .wasNotMe(number: 3), .deleteAccount(with: .google),
            .cancelDeletion, .join, .forget(there), .startAgain, .switchAccount, .renameMe("Meu"), .choosePhoto(photo), .useAccountPhoto,
            .removePhoto, .nameComputer(there, name: "Sala"), .vouch(request: 4, typed: "042917"), .vouch(request: 4, typed: nil),
        ]
        let all = Array(requests.dropLast()) + first + stuck + last
        #expect(wants.count == all.count)
        for (shared, request) in zip(wants, all) {
            #expect(try JSONDecoder().decode(JSON.self, from: JSONEncoder().encode(request)) == shared.wants.what)
        }
    }

    @Test func choosingWhoStaysOnlySignsTheStopOfTheOneThere() {
        for (side, agent, signs) in [(HostStays.here, Self.agent, true), (.there, Self.agent, false), (.here, "other", false)] {
            let request = HostRequest.stays(side, crossing: String(repeating: "a", count: 32), on: there, agent: agent)
            for (asked, order) in zip(requests, orders) {
                var kept = keeping(request)
                guard order.action != .agents else { continue }
                let isTheStop = if case .stop = asked { true } else { false }
                #expect((kept.judge(signing: order, for: 7) != .refuse) == (signs && isTheStop))
                #expect(kept.judge(signing: order, for: 7) == .refuse)
            }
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

    @Test func aLookAtTheCodeIsSignedOnlyForTheRequestThatNeedsIt() throws {
        let other = try #require(HostMachine(String(repeating: "05", count: 32)))
        let looks: [(HostRequest, Bool)] = [
            (.code(on: there, agent: Self.agent), true), (.bringHere(from: there, agent: Self.agent, Self.landing, code: tree), true),
            (.bringHere(from: there, agent: Self.agent, Self.landing), false), (.agents(on: there), false),
            (.sendAway(to: there, agent: Self.agent, Self.landing, code: tree), false), (.code(on: there, agent: "other"), false),
            (.code(on: other, agent: Self.agent), false), (.code(on: nil, agent: Self.agent), false),
        ]
        for (request, isSigned) in looks {
            var kept = keeping(request)
            #expect(kept.judge(signing: looking, for: 7) == (isSigned ? .sign(looking.orderText) : .refuse))
            #expect(kept.judge(signing: looking, for: nil) == .refuse)
        }
    }

    @Test func theCodeAskedForIsTheCodeThatWasShown() throws {
        let another = try #require(HostTree(String(repeating: "cd", count: 20)))
        let order = try #require(orders.last)
        var kept = keeping(.bringHere(from: there, agent: Self.agent, Self.landing, code: another))
        #expect(kept.judge(signing: order, for: 7) == .refuse)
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

    @Test func forgettingAsksOnceForEachServerAndOnlyAboutTheComputerAskedFor() throws {
        let machines = try (1...6).map { try #require(HostMachine(String(repeating: "0\($0)", count: 32))) }
        let (here, server, gone, second) = (machines[0], machines[1], machines[4], machines[5])
        let other = try #require(BridgeName(String(repeating: "cd", count: 16)))
        let order = { (at: HostMachine, by: HostMachine, out: HostMachine) in
            HostToConfirm.forget(HostStandOrder(at: at, by: by, gone: out, bridge: machines[2]))
        }
        let request = HostRequest.forget(gone)
        var kept = keeping(request)
        for wrong in [order(server, here, second), order(gone, here, gone), order(server, gone, gone), order(here, here, gone)] {
            #expect(kept.judge(confirming: wrong, with: bridge, for: 7) == .refuse)
        }
        let first = order(server, here, gone)
        let box = HostBox(errand: 7, request: request, shows: .leaves(server), bridge: bridge, text: first.text)
        #expect(kept.judge(confirming: first, with: bridge, for: 7) == .ask(box))
        for wrong in [(first, other), (order(second, here, gone), bridge), (order(second, machines[3], gone), other)] {
            #expect(kept.judge(confirming: wrong.0, with: wrong.1, for: 7) == .refuse)
        }
        guard case .ask = kept.judge(confirming: order(second, here, gone), with: other, for: 7) else {
            Issue.record("no box for the second")
            return
        }
        for asked in requests + [.forget(server)] {
            var another = keeping(asked)
            #expect(another.judge(confirming: first, with: bridge, for: 7) == .refuse)
        }
    }

    @Test func theSameLetterWrittenAnotherWayIsAnotherText() {
        var kept = keeping(.say(on: there, agent: Self.agent, text: "duas linhas\ne um e\u{301}"))
        #expect(kept.judge(signing: orders[3], for: 7) == .refuse)
    }

    @Test func aWordTooManyOrTwiceOrOutOfPlaceIsNotTheRequest() throws {
        let crossing = String(repeating: "a", count: 32)
        for (request, order) in zip(requests, orders).dropFirst() {
            #expect(request.isAsked(by: order))
            let data = order.data
            var changed = [
                data.replacing("\"agent\":", with: "\"extra\":1,\"agent\":"), data.replacing("\"agent\":", with: "\"agent\":\"x\",\"agent\":"),
                String(data.dropLast()) + ",\"extra\":1}", " " + data, data + "\n", data.replacing("\":", with: "\": "),
            ]
            if order.action == .move {
                changed += [
                    data.replacing(crossing, with: crossing.uppercased()), data.replacing(crossing, with: String(crossing.dropLast())),
                    data.replacing("\"bytes\":10", with: "\"bytes\":1e1"), data.replacing("\"bytes\":10", with: "\"bytes\":10,\"bytes\":10"),
                    data.replacing("\"through\":\"05", with: "\"through\":\"G5"),
                ]
            }
            for other in changed where other != data {
                #expect(!request.isAsked(by: with(order, data: other)), "\(other)")
            }
        }
    }

    @Test func everyLetterIsWrittenAsTheHostWritesIt() {
        let odd = "\u{0}\u{1F}\u{8}\u{C}\t\r\n\"\\/\u{7F}é\u{2028}😀"
        #expect(HostWords.text(odd) == #""\u0000\u001f\b\f\t\r\n\"\\/"# + "\u{7F}é\u{2028}😀\"")
    }

    @Test("um projeto novo escreve-se como o anfitrião o escreve")
    func aNewProjectIsWrittenAsTheHostWritesIt() throws {
        let through = try #require(HostMachine(String(repeating: "05", count: 32)))
        let made = HostLanding(name: "docs-1", preset: "docs", project: "novo", creates: true)
        let long = String(repeating: "05", count: 32)
        #expect(
            HostWords.landing(made, through: through)
                == #"{"kind":"claude","name":"docs-1","preset":"docs","project":"novo","creates":true,"through":"\#(long)"}"#)
    }

    @Test func theConfirmedOrderIsTheSameLetterByLetterAndANumberIsKeptOnce() throws {
        let landing = HostLanding(name: "é", preset: "docs")
        let request = HostRequest.sendAway(to: there, agent: Self.agent, landing)
        let data = { (name: String) in
            orders[4].data.replacing("docs-1", with: name).replacing("\"project\":\"side-project\",", with: "")
        }
        let (one, other) = (with(orders[4], data: data("é")), with(orders[4], data: data("e\u{301}")))
        #expect(one != other)
        var kept = keeping(request)
        guard case .ask = kept.judge(confirming: .order(one), with: bridge, for: 7) else {
            Issue.record("no box")
            return
        }
        let isKeptAgain = kept.keep(request, as: 7)
        #expect(!isKeptAgain)
        #expect(kept.judge(confirming: .order(one), with: bridge, for: 7) == .refuse)
        #expect(kept.judge(signing: other, for: 7) == .refuse)
        #expect(kept.judge(signing: one, for: 7) == .sign(one.orderText))
        let isKeptAfter = kept.keep(request, as: 7)
        #expect(!isKeptAfter)
        #expect(kept.judge(signing: one, for: 7) == .refuse)
    }

    private func with(_ order: HostOrder, data: String) -> HostOrder {
        HostOrder(from: order.from, to: order.to, action: order.action, data: data, nonce: order.nonce)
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
