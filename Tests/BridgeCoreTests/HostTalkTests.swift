import Foundation
import Synchronization
import Testing

@testable import BridgeCore

private final class FakeHostKeys: HostKeys {
    let signed = Mutex<[String]>([])
    let hasKeys: Bool
    let answersBox: Bool
    let ours: String?

    init(hasKeys: Bool = true, answersBox: Bool = true, ours: String? = nil) {
        self.ours = ours
        self.hasKeys = hasKeys
        self.answersBox = answersBox
    }

    func orderPoint(of machine: HostMachine) throws -> Data? { hasKeys && (ours ?? machine.text) == machine.text ? Data([1]) : nil }
    func makeOrderKey(of machine: HostMachine) throws -> Data { Data([2]) }
    func confirmPoint(of bridge: BridgeName) throws -> Data? { hasKeys ? Data([3]) : nil }
    func makeConfirmKey(for bridge: BridgeName) throws -> Data { Data([7]) }
    func keepConfirmKey(of bridge: BridgeName) throws {}
    func deleteOrderKey(of machine: HostMachine) throws { signed.withLock { $0.append("deleted \(machine.text.prefix(2))") } }
    func deleteConfirmKey(of bridge: BridgeName) throws {}

    func signOrder(_ text: String, by machine: HostMachine) throws -> Data? {
        signed.withLock { $0.append(text) }
        return hasKeys ? Data([4]) : nil
    }

    func confirm(_ box: HostBox) async -> HostConfirmed {
        guard !answersBox else { return .signed(Data([5])) }
        try? await Task.sleep(for: .seconds(60))
        signed.withLock { $0.append("box closed: \(Task.isCancelled)") }
        return .signed(Data([6]))
    }
}

extension HostTalk {
    fileprivate func ask(_ request: HostRequest) throws(HostUnasked) -> UInt64 {
        try ask(request, as: 1)
        return 1
    }
}

@Suite struct HostTalkTests {
    private static let file = URL(filePath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().appending(path: "shared/host-link.json")
    private static let agent = "4c86d518-b982-4015-a022-6f47f914e501"
    private static let old = String(repeating: "01", count: 32)
    private static let ready = #"{"ready":{"version":1}}"#

    private static func shared() throws -> Data {
        let text = try String(contentsOf: Self.file, encoding: .utf8)
        return Data(text.replacing("\"PHOTO\"", with: "\"\(String(repeating: "BwcH", count: 16_384))\"").utf8)
    }

    private struct Shared: Decodable {
        struct News: Decodable {
            let news: HostLine.News
        }
        let news: [News]
        let others: [HostLine]
        let newer: [Newer]
        let toldOfUse: [[String: String]]
    }

    private struct Newer: Decodable {
        let passes: HostOutcome
    }

    private struct Bridge {
        let pipe = FakeEloPipe()
        let talk: HostTalk
        let running: Task<Void, Never>

        init(_ keys: FakeHostKeys = FakeHostKeys(), accounts: String? = nil, isReady: Bool = true) async {
            let talk = HostTalk(pipe: pipe, keys: keys, accounts: HostAccounts(accounts))
            self.talk = talk
            running = Task { await talk.run() }
            guard isReady else { return }
            pipe.say(HostTalkTests.ready)
            _ = await next()
        }

        func next() async -> HostEvent? {
            for await event in talk.events { return event }
            return nil
        }
    }

    private let there: HostMachine
    private var stop: HostRequest { .stop(on: there, agent: Self.agent) }

    init() throws {
        there = try #require(HostMachine(String(repeating: "02", count: 32)))
    }

    private func order(_ errand: UInt64, _ word: String = "signOrder", number: Int = 1) -> String {
        let nonce = Data(repeating: 3, count: 32).base64EncodedString()
        let from = String(repeating: "01", count: 32)
        let parts =
            #"{"from":"\#(from)","to":"\#(there.text)","action":"stop","data":"{\"agent\":\"\#(Self.agent)\"}","nonce":"\#(nonce)"}"#
        let pass = #"{"pass":{"from":"\#(from)","to":"\#(there.text)","allows":"lookAndStop","nonce":"\#(nonce)"}}"#
        let what = word == "signOrder" ? parts : #"{"bridge":"\#(String(repeating: "ab", count: 16))","what":\#(pass)}"#
        return #"{"asks":{"number":\#(number),"errand":\#(errand),"what":{"\#(word)":\#(what)}}}"#
    }

    private static let ours = "https://ours.example"
    private static let ticket = String(repeating: "ab", count: 32)

    private func page(_ url: String) -> String { #"{"news":{"errand":1,"what":{"openPage":{"url":"\#(url)"}}}}"# }

    @Test(arguments: [HostRequest.login(with: .github), .deleteAccount(with: .google)])
    func onlyOurPageOpensAndOnlyOnce(request: HostRequest) async throws {
        let bridge = await Bridge(accounts: Self.ours)
        _ = try await bridge.talk.ask(request)
        let url = "\(Self.ours)/go/\(Self.ticket)"
        bridge.pipe.say(page(url))
        #expect(await bridge.next() == .opens(errand: 1, try #require(URL(string: url))))
        bridge.pipe.say(page(url))
        #expect(await bridge.next() == .pageRefused(errand: 1))
        await bridge.pipe.waitFor(2)
        #expect(bridge.pipe.lines.last?.contains("givesUp") == true)
    }

    private struct Pages: Decodable {
        struct Addresses: Decodable {
            let good: [String]
            let bad: [String]
        }
        let address: String
        let opens: [String]
        let refused: [String]
        let addresses: Addresses
    }

    @Test func theTwoBridgesOpenTheSamePages() throws {
        let file = Self.file.deletingLastPathComponent().appending(path: "host-pages.json")
        let pages = try JSONDecoder().decode(Pages.self, from: Data(contentsOf: file))
        let accounts = try #require(HostAccounts(pages.address))
        #expect(!pages.opens.isEmpty && !pages.refused.isEmpty && !pages.addresses.bad.isEmpty)
        for url in pages.opens { #expect(accounts.page(url)?.absoluteString == url) }
        for url in pages.refused { #expect(accounts.page(url) == nil, "\(url)") }
        for address in pages.addresses.good { #expect(HostAccounts(address) != nil, "\(address)") }
        for address in pages.addresses.bad { #expect(HostAccounts(address) == nil, "\(address)") }
    }

    @Test(arguments: ["https://evil.example/go/\(ticket)", "http://ours.example/go/\(ticket)", ""])
    func anotherPageIsRefusedAndTheErrandGivenUp(url: String) async throws {
        let bridge = await Bridge(accounts: Self.ours)
        _ = try await bridge.talk.ask(.login(with: .github))
        bridge.pipe.say(page(url))
        #expect(await bridge.next() == .pageRefused(errand: 1))
        await bridge.pipe.waitFor(2)
        #expect(bridge.pipe.lines.last?.contains("givesUp") == true)
    }

    @Test func noPageOpensForAnotherErrandOrWithoutAnAddress() async throws {
        let url = "\(Self.ours)/go/\(Self.ticket)"
        for request in [HostRequest.account, .logout, .join, .cancelDeletion, stop] {
            let bridge = await Bridge(accounts: Self.ours)
            _ = try await bridge.talk.ask(request)
            bridge.pipe.say(page(url))
            #expect(await bridge.next() == .pageRefused(errand: 1))
        }
        let given = await Bridge(accounts: Self.ours)
        _ = try await given.talk.ask(.login(with: .github))
        await given.talk.cancel(1)
        given.pipe.say(page(url))
        #expect(await given.next() == .pageRefused(errand: 1))
        let unknown = await Bridge()
        _ = try await unknown.talk.ask(.login(with: .github))
        unknown.pipe.say(page(url))
        #expect(await unknown.next() == .pageRefused(errand: 1))
        #expect(HostAccounts(nil) == nil)
    }

    @Test("o que a app responde depois de avisar é o que o motor lê")
    func whatItAnswersIsWhatTheHostReads() async throws {
        let bridge = await Bridge()
        await bridge.talk.toldOfUse(there)
        let expected = try JSONDecoder().decode(Shared.self, from: Self.shared()).toldOfUse
        let said = try bridge.pipe.lines.map { try JSONDecoder().decode([String: String].self, from: Data($0.utf8)) }
        #expect(said == expected)
    }

    @Test func everyLineOfTheHostIsRead() throws {
        let shared = try JSONDecoder().decode(Shared.self, from: Self.shared())
        let lands = HostLanding(name: "docs-1", preset: "docs", project: "side-project")
        let news = shared.news.map(\.news.what)
        #expect(news.count == 85 && shared.others.count == 32)
        #expect(
            Array(news[37..<40]) == [
                .openPage(url: "https://ours.example/go/ab"), .ended(.entered(name: "Some One")), .ended(.entered(name: nil)),
            ])
        #expect(
            Array(news[42..<49]) == [
                .ended(.accountChanged), .ended(.accountDeleted), .ended(.accountDeletedLater(at: 9)), .ended(.givenUp), .ended(.unknown),
                .ended(.notDone(.noServer)), .ended(.notDone(.failed)),
            ])
        let listed = shared.others.compactMap { line in
            if case .computers(let all) = line { all } else { nil }
        }
        #expect(listed.first?.map(\.name) == ["Some Computer", nil] && listed.first?.map(\.system) == [.linux, nil])
        #expect(listed.first?.map(\.controls) == [false, true] && listed.first?.map(\.waiting) == [false, true])
        let gone = shared.others.compactMap { line in
            if case .forgotten(let all) = line { all } else { nil }
        }
        #expect(gone.first?.map(\.notTold) == [[there]])
        let paths = shared.others.compactMap { line in
            if case .path(let path) = line { path } else { nil }
        }
        let photos = shared.others.compactMap { line in
            if case .accountPhoto(let photo) = line { photo } else { nil }
        }
        #expect(photos.map(\.number) == [3] && photos[0].kind == .jpeg && photos[0].bytes == Data([0xff, 0xd8, 0xff]))
        #expect(paths.map(\.how) == [.direct, .noAnswer] && paths.map(\.lastSeen) == [9, nil])
        let reaches = shared.others.compactMap { line in
            if case .reach(let reach) = line { reach } else { nil }
        }
        #expect(reaches.map(\.server) == [.noAnswer] && reaches[0].wrongClocks == [paths[0].machine])
        let standings = shared.others.compactMap { line in
            if case .standing(let standing) = line { standing } else { nil }
        }
        #expect(standings == [.fine, .loosens(at: 1_798_000_000), .cut, .anotherAccount])
        let here = paths[1].machine
        #expect(listed.first?.map(\.vouched) == [[here], []] && listed.first?.map(\.stopped) == [.twoOfIt, nil])
        let vouches = shared.others.compactMap { line in
            if case .vouchAsked(let all) = line { all } else { nil }
        }
        #expect(vouches.map(\.count) == [2, 0] && vouches[0].map(\.request) == [4, 5] && vouches[0].map(\.on) == [there, here])
        #expect(vouches[0].map(\.joins) == [here, nil] && vouches[0].map(\.secondsLeft) == [240, 9])
        #expect(vouches[0].map(\.answered) == [false, true])
        let waits = news[67...68].map { if case .waitsForAVouch(let wait) = $0 { wait.by } else { nil } as [HostMachine]? }
        #expect(waits == [[there], []])
        #expect(news[69] == .ended(.vouched))
        #expect(Array(news[70..<73]) == [.wrongNumberThere, .notVouched, .answeredElsewhere].map { .ended(.notDone($0)) })
        let shutOut = shared.others.compactMap { line in
            if case .forgotYou(let by) = line { by } else { nil }
        }
        #expect(
            shutOut == [
                [
                    HostForgotYou(machine: there, controls: true),
                    HostForgotYou(machine: here, controls: false, by: HostMachine(String(repeating: "05", count: 32))),
                ]
            ])
        let used = shared.others.compactMap { if case .used(let used) = $0 { used } else { nil } }
        #expect(
            used == [
                HostUsed(
                    machine: there, name: "Some Computer",
                    times: [
                        .init(.brought, .internet, .unknown, first: 1_798_000_060, last: 1_798_000_060),
                        .init(.wrote, .direct, .done, first: 1_798_000_000, last: 1_798_000_030, count: 2),
                    ], cut: 1_797_000_000, lost: 1_797_000_001, unread: 1_797_000_002, owesNotice: true),
                HostUsed(machine: here, name: nil, times: []),
            ])
        let allGone = shared.others.compactMap { if case .gone(let all) = $0 { all } else { nil } }
        #expect(allGone == [[HostGone(machine: here, isFromHere: true), HostGone(machine: there, isFromHere: false)]])
        guard case .met(let met) = news[50] else {
            Issue.record("nobody met")
            return
        }
        #expect(met.number == "042917" && met.secondsLeft == 300 && met.with.saysItIs == .linux && met.with.enteredByCode)
        let whys: [HostAccountWhy] = [
            .twoOthers, .onlyReceives, .wrongNumber, .otherStopped, .incomplete, .notAccepted, .moving, .needsAVouch, .tooManyTries,
            .noKey, .forgottenHere, .notOpenYet,
        ]
        #expect([news[49], news[51], news[52]] == [.waitsForOther, .waitsForTheirYes, .ended(.joined(there))])
        #expect(Array(news[53..<67]) == whys.map { .ended(.notDone($0)) } + [.ended(.youChanged), .ended(.computerNamed)])
        let big: [HostNews] = [nil, 1_801_440_000].map { .isBig(HostBig(bytes: 94_371_841, slowUntil: $0)) }
        let tree = try #require(HostTree(String(repeating: "ab", count: 20)))
        #expect(
            Array(news[73..<83]) == big + [
                .ended(.moved(.arrivedStillListed(.awake))),
                .ordersClaude(
                    HostOrdersAsked(
                        changes: [
                            HostClaudeChange(
                                path: ".claude/settings.json", kind: .edited,
                                lines: [.init(.skips), .init(.stays, "{"), .init(.goes, "  \"a\": 1"), .init(.comes, "  \"a\": 2")],
                                come: 5, go: 1, isCut: true),
                            HostClaudeChange(path: ".mcp.json", kind: .added, lines: [.init(.comes, "{}")], come: 1, go: 0),
                        ], secondsLeft: 600)),
                .ended(
                    .code(
                        HostCode(
                            folder: "side-project", branch: "work", seen: tree, new: ["docs/new.md"], moreNew: 3, others: 2, someoneElse: true,
                            through: [there]))),
                .ended(.moved(.stayed(.noAnswer))), .ended(.notDone(.providerClosed)), .ended(.moved(.stayed(.boxFailed))), .ended(.boxFailed),
                .ended(.done(.notDone(.kindUnknown))),
            ])
        #expect(news[83] == .ended(.notDone(.needsUpdate)))
        guard case .met(let newer) = news[84] else {
            Issue.record("the unknown one is not read")
            return
        }
        #expect(newer.with.saysItIs == .unknown && Joining.system(of: newer) == "computador de outro tipo")
        let you = shared.others.compactMap { line in
            if case .you(let you) = line { you } else { nil }
        }
        #expect(you.map(\.name) == ["Meu", nil] && you.map(\.provider) == [.github, nil] && you.map(\.hasAccountPhoto) == [true, false])
        #expect(you.map(\.photo) == [HostPhoto(pixels: Data(repeating: 7, count: 49_152)), nil])
        guard case .ended(.account(let account)) = news[41] else {
            Issue.record("no account")
            return
        }
        #expect(account.deletesNow && !account.mayCancel && account.machines.map(\.isLinkedToYou) == [true, false])
        #expect(account.deletion?.askedBy == 2 && account.notDelivered == [2] && !account.hasNoOwner)
        #expect(account.links == [.init(2, 3)])
        #expect(account.machines.map(\.saysItIs) == [.mac, .linux] && account.machines.map(\.isYou) == [true, false])
        #expect(account.machines[0].machine != nil && account.machines[1].machine == nil && account.machines[1].enteredByCode)
        #expect(
            Array(news.prefix(9)) == [
                .goes(at: 4, of: 10), .opensWithout(HostLeftOut(why: .through(there), skipsPermissions: true, readsOutside: false)),
                .opensWithout(HostLeftOut(why: .notOpenFromOutside, skipsPermissions: true, readsOutside: true)),
                .opensWithout(HostLeftOut(why: nil, skipsPermissions: false, readsOutside: false)), .ended(.moved(.arrived(.awake))),
                .ended(.moved(.stayed(.refused(.busy)))), .ended(.moved(.unsettled(.twoAwake))), .ended(.here(.backAsleep)),
                .ended(.here(.arrived(.asleep))),
            ])
        guard case .ended(.crossings(let crossings)) = news[9], let known = crossings.known.first else {
            Issue.record("no crossings")
            return
        }
        #expect(known.phase == .arrived && known.isAsleep && known.isBrought && known.landing == lands && crossings.unreadable == 1)
        #expect(news[10...11] == [.ended(.setAside(2)), .ended(.refused(.crossingClosed))])
        guard case .ended(.done(.agents(let list))) = news[12] else {
            Issue.record("no agents")
            return
        }
        #expect(list.agents.first?.shown == .needsYou && list.lastMessages.first?.ending == .lost(.stopped))
        #expect(
            Array(news[13..<37]) == [
                .ended(.done(.stopped(.init(stillListed: true)))),
                .ended(.done(.opened(.init(name: "b1", withoutReading: true)))),
                .ended(.done(.opened(.init(name: "b1", withoutReading: false, seen: .notYet)))),
                .ended(.done(.opened(.init(name: "b1", withoutReading: false, seen: .failed)))),
                .ended(.done(.opened(.init(name: "b1", withoutReading: false, seen: .unseen)))), .ended(.done(.said(.queued))),
                .ended(.done(.said(.queuedBehindPermission))),
                .ended(.done(.notDone(.presetClosed))), .ended(.done(.notDone(.noClaude))),
                .ended(.done(.notDone(.noClaudeOnServer))), .ended(.moved(.stayed(.refused(.noClaudeOnServer)))),
                .ended(.moved(.stayed(.refused(.noClaudeHere)))), .ended(.noRoad), .ended(.notSent), .ended(.notConfirmed), .ended(.cancelled),
                .ended(.unsure), .ended(.forgotten), .ended(.joinAgain), .ended(.forgot), .ended(.notForgot), .ended(.startAgain),
                .ended(.switchedAccount(hasLeft: true)), .ended(.switchedAccount(hasLeft: false)),
            ])
    }

    @Test func anAgentOfANewerBridgeDoesNotTakeTheOthersWithIt() throws {
        let newer = try JSONDecoder().decode(Shared.self, from: Self.shared()).newer
        guard newer.count == 1, case .agents(let list) = newer[0].passes else {
            Issue.record("no list")
            return
        }
        #expect(list.agents.map(\.name) == ["docs-1", "docs-2"] && list.agents.map(\.kind) == [.claude, .unknown])
        #expect(list.presets.map(\.kind) == [.claude, .unknown] && list.openPresets.map(\.id) == ["docs"])
        #expect(list.lastMessages.map(\.ending) == [.lost(.stopped), .unknown, .unknown])
    }

    @Test func aRequestGoesOutTheOrderIsSignedOnceAndTheEndIsTold() async throws {
        let bridge = await Bridge()
        let errand = try await bridge.talk.ask(stop)
        await bridge.pipe.waitFor(1)
        #expect(bridge.pipe.lines[0].contains(#""wants""#))
        await #expect(throws: HostUnasked.alreadyAsked) { try await bridge.talk.ask(stop) }
        bridge.pipe.say(order(errand, "confirm", number: 1))
        await bridge.pipe.waitFor(2)
        #expect(bridge.pipe.lines[1].contains(#""bytes":"BQ==""#))
        #expect(await bridge.next() == .answered(errand: errand))
        bridge.pipe.say(order(errand, number: 2))
        bridge.pipe.say(order(errand, number: 3))
        await bridge.pipe.waitFor(4)
        #expect(bridge.pipe.lines[2].contains(#""bytes":"BA==""#) && bridge.pipe.lines[3].contains(#""failed""#))
        bridge.pipe.say(#"{"news":{"errand":\#(errand),"what":{"ended":"unsure"}}}"#)
        #expect(await bridge.next() == .news(errand: errand, .ended(.unsure)))
        bridge.pipe.say(#"{"news":{"errand":\#(errand),"what":{"ended":"unsure"}}}"#)
        #expect(await bridge.next() == .closed(.notUnderstood))
        #expect(bridge.pipe.closed)
        await #expect(throws: HostUnasked.notOpen) { try await bridge.talk.ask(stop) }
    }

    @Test("a caixa só abre para um pedido em nome deste computador", arguments: [true, false])
    func theBoxOnlyOpensInTheNameOfThisComputer(isOurs: Bool) async throws {
        let bridge = await Bridge(FakeHostKeys(ours: isOurs ? Self.old : String(repeating: "03", count: 32)))
        let nonce = Data(repeating: 3, count: 32).base64EncodedString()
        let gone = try #require(HostMachine(String(repeating: "04", count: 32)))
        let parties = #""from":"\#(Self.old)","to":"\#(there.text)","nonce":"\#(nonce)""#
        let data = #"{\"agent\":\"\#(Self.agent)\",\"text\":\"oi\"}"#
        let asked: [(HostRequest, String)] = [
            (stop, #"{"pass":{\#(parties),"allows":"lookAndStop"}}"#),
            (.say(on: there, agent: Self.agent, text: "oi"), #"{"order":{\#(parties),"action":"message","data":"\#(data)"}}"#),
            (
                .forget(gone),
                #"{"forget":{"at":"\#(there.text)","by":"\#(Self.old)","gone":"\#(gone.text)","bridge":"\#(String(repeating: "cd", count: 32))"}}"#
            ),
        ]
        for (at, one) in asked.enumerated() {
            let errand = UInt64(at + 1)
            try await bridge.talk.ask(one.0, as: errand)
            let what = #"{"confirm":{"bridge":"\#(String(repeating: "ab", count: 16))","what":\#(one.1)}}"#
            bridge.pipe.say(#"{"asks":{"number":\#(errand),"errand":\#(errand),"what":\#(what)}}"#)
            await bridge.pipe.waitFor(2 * (at + 1))
            let said = try #require(bridge.pipe.lines.last)
            #expect(said.contains(#""bytes":"BQ==""#) == isOurs && said.contains(#""failed""#) != isOurs, "\(said)")
        }
    }

    @Test func theYesToABigTalkNamesItsErrandAndNoneAfterGivingUp() async throws {
        let bridge = await Bridge()
        let errand = try await bridge.talk.ask(stop)
        await bridge.talk.goesOn(errand + 1)
        #expect(bridge.pipe.lines.last?.contains("goesOn") == false)
        await bridge.talk.goesOn(errand)
        #expect(bridge.pipe.lines.last == #"{"goesOn":{"errand":\#(errand)}}"#)
        await bridge.talk.cancel(errand)
        let said = bridge.pipe.lines.count
        await bridge.talk.goesOn(errand)
        #expect(bridge.pipe.lines.count == said)
    }

    @Test func cancellingClosesTheBoxAndNothingIsSigned() async throws {
        for byTheHost in [false, true] {
            let keys = FakeHostKeys(answersBox: false)
            let bridge = await Bridge(keys)
            let errand = try await bridge.talk.ask(stop)
            bridge.pipe.say(order(errand, "confirm", number: 1))
            bridge.pipe.say(#"{"asks":{"number":9,"what":{"orderKey":{"of":"\#(Self.old)"}}}}"#)
            await bridge.pipe.waitFor(2)
            if byTheHost {
                bridge.pipe.say(#"{"neverMind":{"number":1}}"#)
            } else {
                await bridge.talk.cancel(errand)
            }
            for _ in 0..<500 where keys.signed.withLock({ $0.isEmpty }) { try await Task.sleep(for: .milliseconds(5)) }
            #expect(keys.signed.withLock { $0 } == ["box closed: true"])
            await bridge.pipe.waitFor(byTheHost ? 2 : 4)
            let said = bridge.pipe.lines.dropFirst(2)
            #expect(said.contains { $0.contains(#""givesUp""#) } != byTheHost)
            #expect(!said.contains { $0.contains(#""bytes""#) })
            await bridge.talk.stop()
        }
    }

    @Test func theKeysAreSaidWhenThereAreSomeAndAListIsOnlySignedAsOne() async {
        for hasKeys in [true, false] {
            let bridge = await Bridge(FakeHostKeys(hasKeys: hasKeys))
            let name = String(repeating: "ab", count: 16)
            for what in [
                #"{"orderKey":{"of":"\#(Self.old)"}}"#, #"{"confirmKey":{"bridge":"\#(name)"}}"#,
                #"{"signList":{"of":"\#(Self.old)","text":"kiwibridge-host-list-v1\n1"}}"#,
                #"{"signList":{"of":"\#(Self.old)","text":"kiwibridge-host-forget-v1\n1"}}"#,
                #"{"signList":{"of":"\#(Self.old)","text":"kiwibridge-host-order-v1\n1"}}"#, #"{"makeConfirmKey":{"bridge":"\#(name)"}}"#,
                #"{"deleteConfirmKey":{"bridge":"\#(name)"}}"#, #"{"makeOrderKey":{"of":"\#(Self.old)"}}"#,
                #"{"deleteOrderKey":{"of":"\#(Self.old)"}}"#,
            ] {
                bridge.pipe.say(#"{"asks":{"number":1,"what":\#(what)}}"#)
            }
            await bridge.pipe.waitFor(9)
            let isBytes = bridge.pipe.lines.map { $0.contains(#""bytes""#) }
            #expect(isBytes == [hasKeys, hasKeys, hasKeys, hasKeys, false, false, false, true, false])
            #expect(bridge.pipe.lines[4].contains("failed") && bridge.pipe.lines[5].contains("failed"))
            #expect(bridge.pipe.lines[6].contains("done") && bridge.pipe.lines[8].contains("done"))
            await bridge.talk.stop()
        }
    }

    @Test func aMessageTooLongIsNeverSentAndTheTalkGoesOn() async throws {
        let bridge = await Bridge()
        let there = there
        let say = { (text: String) in HostRequest.say(on: there, agent: Self.agent, text: text) }
        for text in [
            String(repeating: "a", count: 300_000), String(repeating: "\u{1}", count: 6000), String(repeating: "é", count: 17_000),
            String(repeating: "\"", count: 9000),
        ] {
            await #expect(throws: HostUnasked.tooLong) { try await bridge.talk.ask(say(text)) }
        }
        #expect(bridge.pipe.lines.isEmpty)
        #expect(try await bridge.talk.ask(say(String(repeating: "😀", count: 4000))) == 1)
        #expect(bridge.pipe.lines.count == 1)
        #expect(HostPhoto(pixels: Data(count: 49_151)) == nil && HostPhoto(pixels: Data(count: 49_153)) == nil)
        let photo = try #require(HostPhoto(pixels: Data(repeating: 255, count: 49_152)))
        try await bridge.talk.ask(.choosePhoto(photo), as: 2)
        #expect(bridge.pipe.lines.last?.contains("choosePhoto") == true)
        await bridge.talk.openedPhoto(3, photo)
        let opened = try #require(bridge.pipe.lines.last)
        #expect(opened.contains(#""openedPhoto""#) && opened.contains(#""number":3"#) && opened.count > 65_536)
        await bridge.talk.openedPhoto(4, nil)
        #expect(bridge.pipe.lines.last == #"{"openedPhoto":{"number":4}}"#)
        await bridge.talk.stop()
    }

    @Test func nothingIsAnsweredBeforeTheVersionIsKnown() async {
        for line in [
            #"{"asks":{"number":1,"what":{"signList":{"of":"\#(Self.old)","text":"kiwibridge-host-list-v1\n1"}}}}"#,
            #"{"asks":{"number":1,"what":{"orderKey":{"of":"\#(Self.old)"}}}}"#,
            #"{"neverMind":{"number":1}}"#,
        ] {
            let keys = FakeHostKeys()
            let bridge = await Bridge(keys, isReady: false)
            bridge.pipe.say(line)
            #expect(await bridge.next() == .closed(.notUnderstood))
            #expect(bridge.pipe.lines.isEmpty && keys.signed.withLock { $0.isEmpty })
        }
    }

    @Test func theMoveThatIsSignedIsToldByItsNumber() async throws {
        let bridge = await Bridge()
        let errand = try await bridge.talk.ask(.bringHere(from: there, agent: Self.agent, HostLanding(name: "docs-1", preset: "docs")))
        let crossing = String(repeating: "a", count: 32)
        let data = #"{\"give\":{\"kind\":\"claude\",\"crossing\":\"\#(crossing)\",\"agent\":\"\#(Self.agent)\"}}"#
        let move = order(errand).replacing(#""stop""#, with: #""move""#).replacing(#"{\"agent\":\"\#(Self.agent)\"}"#, with: data)
        bridge.pipe.say(move)
        #expect(await bridge.next() == .crosses(errand: errand, crossing: crossing))
        await bridge.pipe.waitFor(2)
        #expect(bridge.pipe.lines[1].contains(#""bytes":"BA==""#))
        await bridge.talk.stop()
    }

    @Test func whatIsNotUnderstoodClosesTheTalk() async {
        let lines = [
            "", "{}", #"{"other":1}"#, #"{"ready":{"version":2}}"#, #"{"ready":{"version":1},"x":1}"#, #"{"settled":{"crossing":"a","how":"x"}}"#,
        ]
        for line in lines {
            let bridge = await Bridge(isReady: false)
            bridge.pipe.say(line)
            #expect(await bridge.next() == .closed(.notUnderstood), "\(line)")
        }
        let twice = await Bridge()
        twice.pipe.say(Self.ready)
        #expect(await twice.next() == .closed(.notUnderstood))
        let gone = await Bridge()
        gone.pipe.windows.finish()
        #expect(await gone.next() == .closed(.hostGone))
        let going = await Bridge()
        let asked = try? await going.talk.ask(stop)
        going.pipe.windows.finish()
        #expect(await going.next() == .closed(.hostGone, left: Set([asked].compactMap(\.self))))
        #expect(asked == 1)
    }

    @Test func aRealProgramIsHeardOnBothWaysOut() async throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: "host-talk-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let program = folder.appending(path: "host")
        try Data("#!/bin/sh\necho 'aberto.' >&2\necho '\(Self.ready)'\ncat > /dev/null\n".utf8).write(to: program)
        try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: program.path)
        let said = Mutex<[String]>([])
        let talk = try #require(HostTalk.open(program, keys: FakeHostKeys()) { line in said.withLock { $0.append(line) } })
        let running = Task { await talk.run() }
        var events = talk.events.makeAsyncIterator()
        #expect(await events.next() == .ready)
        for _ in 0..<500 where said.withLock({ $0.isEmpty }) { try await Task.sleep(for: .milliseconds(5)) }
        #expect(said.withLock { $0 } == ["aberto."])
        await talk.stop()
        #expect(await events.next() == .closed(.hostGone))
        await running.value
        for (code, how) in [(0, HostClosing.nothingToDo), (1, .hostGone)] {
            try Data("#!/bin/sh\nexit \(code)\n".utf8).write(to: program)
            try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: program.path)
            let talk = try #require(HostTalk.open(program, keys: FakeHostKeys()) { _ in })
            let running = Task { await talk.run() }
            var events = talk.events.makeAsyncIterator()
            #expect(await events.next() == .closed(how))
            await running.value
        }
    }
}
