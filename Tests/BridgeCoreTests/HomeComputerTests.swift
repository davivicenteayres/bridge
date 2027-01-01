import Foundation
import Testing

@testable import BridgeCore

@Suite struct HomeComputerTests {
    private let suite = "homeComputer-\(UUID().uuidString)"
    private let one = String(repeating: "07", count: 32)
    private let ours = String(repeating: "06", count: 32)

    private func home(_ host: String = "windows") -> HomeComputer { HomeComputer(windowsHost: host, suite: suite) }

    private func greeted(_ home: HomeComputer?) async -> EloConversation {
        let talk = EloConversation(mac: FakeEloMac(), computer: home)
        _ = await talk.receive(#"{"elo":1,"type":"hello","side":"windows","bridge":"0.3.0"}"#)
        return talk
    }

    private func ask(_ args: String) -> String { EloProtocolTests.request("elo.computer", args) }

    @Test func eachSideSaysWhoItIs() async throws {
        defer { UserDefaults.standard.removePersistentDomain(forName: suite) }
        let home = home()
        home.weAre(HostMachine(ours))
        let talk = await greeted(home)
        #expect(talk.opening().contains(#""elo.computer""#))
        let answer = try #require(await talk.receive(ask(#"{"computer":"\#(one)"}"#)).lines.first)
        #expect(answer.contains(#""computer":"\#(ours)""#))
        _ = await talk.receive(EloProtocolTests.request("mac.status", "{}"))
        #expect(home.heard?.text == one)
        #expect(self.home().heard?.text == one)
        #expect(self.home("outro").heard == nil)
    }

    @Test func aNewLinkReplacesItAlsoByNone() async {
        defer { UserDefaults.standard.removePersistentDomain(forName: suite) }
        let home = home()
        _ = await greeted(home).receive(ask(#"{"computer":"\#(one)"}"#))
        _ = await greeted(home).receive(ask(#"{"computer":null}"#))
        #expect(home.heard == nil)
    }

    @Test func anOldWindowsThatNeverSaysItLeavesNone() async {
        defer { UserDefaults.standard.removePersistentDomain(forName: suite) }
        let home = home()
        _ = await greeted(home).receive(ask(#"{"computer":"\#(one)"}"#))
        let old = await greeted(home)
        #expect(home.heard?.text == one)
        _ = await old.receive(EloProtocolTests.request("mac.status", "{}"))
        #expect(home.heard == nil)
    }

    @Test func notKnowingYetIsNotNobody() async throws {
        defer { UserDefaults.standard.removePersistentDomain(forName: suite) }
        let home = home()
        _ = await greeted(home).receive(ask(#"{"computer":"\#(one)"}"#))
        let talk = await greeted(home)
        let answer = try #require(await talk.receive(ask("{}")).lines.first)
        #expect(answer.contains(#""result":{}"#))
        _ = await talk.receive(EloProtocolTests.request("mac.status", "{}"))
        #expect(home.heard?.text == one)
        home.weAre(nil)
        #expect(await talk.receive(ask("{}")).lines.first?.contains(#""computer":null"#) == true)
    }

    @Test func thePanelWaitsForWhatThePersonIsDoing() {
        #expect(ComputerHub.holds(false, showsAway: true, isBusy: false))
        #expect(ComputerHub.holds(true, showsAway: false, isBusy: true))
        #expect(!ComputerHub.holds(true, showsAway: false, isBusy: false))
        #expect(!ComputerHub.holds(false, showsAway: false, isBusy: true))
    }

    @Test func onlyAnIdentityIsTaken() async {
        let talk = await greeted(home())
        for args in [#"{"computer":"Windows"}"#, #"{"computer":7}"#, #"{"name":"x"}"#] {
            #expect(await talk.receive(ask(args)).lines.first?.contains("bad_args") == true)
        }
        #expect(await greeted(nil).opening().contains("elo.computer") == false)
    }

    private func spokes(_ reach: ComputerHub.Reach, how: HostPath.How) throws -> (all: [ComputerHub.Spoke], twin: HostMachine) {
        let twin = try #require(HostMachine(one))
        let computer = HostComputer(machine: twin, name: "Windows", system: .windows, controls: false, waiting: false)
        #expect(ComputerHub.twin(twin, ours: nil, among: [computer]) == twin)
        #expect(ComputerHub.twin(twin, ours: twin, among: [computer]) == nil)
        #expect(ComputerHub.twin(twin, ours: nil, among: []) == nil)
        let server = HostComputer(machine: twin, name: "Servidor", system: .linux, controls: false, waiting: false)
        #expect(ComputerHub.twin(twin, ours: nil, among: [server]) == nil)
        #expect(ComputerHub.twin(nil, ours: nil, among: [computer]) == nil)
        let all = ComputerHub.spokes(
            home: .init(name: "Windows", drawn: .desk, reach: reach), computers: [computer], lists: [:], problems: [],
            paths: [twin: HostPath(machine: twin, how: how)])
        return (all, twin)
    }

    @Test func homeAnsweringIsTheOneShown() throws {
        let (all, twin) = try spokes(.answers(agents: 1), how: .internet)
        #expect(!ComputerHub.opensInstead(all, twin: twin, home: .answers(agents: 1)))
        #expect(ComputerHub.asOne(all, twin: twin, isAway: false).map(\.id) == [ComputerHub.home])
        #expect(ComputerHub.place(twin.text, twin: twin, isAway: false) == ComputerHub.home)
    }

    @Test func awayFromHomeTheAccountKeepsItLinked() throws {
        let (all, twin) = try spokes(.silent, how: .internet)
        #expect(ComputerHub.opensInstead(all, twin: twin, home: .silent))
        let shown = ComputerHub.asOne(all, twin: twin, isAway: true)
        #expect(shown.map(\.id) == [twin.text] && shown.first?.isLinked == true && shown.first?.line == "Ligado pela internet")
        #expect(ComputerHub.place(ComputerHub.home, twin: twin, isAway: true) == twin.text)
    }

    @Test func whileHomeIsLookedForTheAccountIsShown() throws {
        let looking = try spokes(.looking, how: .internet)
        #expect(ComputerHub.opensInstead(looking.all, twin: looking.twin, home: .looking))
    }

    @Test(arguments: [HostPath.How.noAnswer, .direct])
    func withTheServerDownHomeIsStillTheOneShown(how: HostPath.How) throws {
        let (all, twin) = try spokes(.answers(agents: 2), how: how)
        #expect(!ComputerHub.opensInstead(all, twin: twin, home: .answers(agents: 2)))
        let shown = ComputerHub.asOne(all, twin: twin, isAway: false)
        #expect(shown.map(\.id) == [ComputerHub.home])
        #expect(shown.first?.isLinked == true && shown.first?.line == "2 agentes")
    }

    @Test func neitherAnsweringKeepsHome() throws {
        let none = try spokes(.silent, how: .noAnswer)
        #expect(!ComputerHub.opensInstead(none.all, twin: none.twin, home: .silent))
        #expect(ComputerHub.asOne(none.all, twin: nil, isAway: false).count == 2)
    }
}
