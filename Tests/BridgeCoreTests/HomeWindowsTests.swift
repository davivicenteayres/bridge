import Foundation
import Synchronization
import Testing

@testable import BridgeCore

private final class ToldSsh: Sendable {
    private let state = Mutex((asked: 0, told: "hostname windows\n"))

    var asked: Int { state.withLock { $0.asked } }

    func tell(_ text: String) { state.withLock { $0.told = text } }

    func ask() -> String {
        state.withLock {
            $0.asked += 1
            return $0.told
        }
    }
}

@Suite("Um Mac novo não procura nem acusa um Windows que nunca teve")
struct HomeWindowsTests {
    private func emptied(_ body: (UserDefaults) throws -> Void) throws {
        let name = "home-windows-\(UUID().uuidString)"
        let defaults = try #require(UserDefaults(suiteName: name))
        defer { defaults.removePersistentDomain(forName: name) }
        try body(defaults)
    }

    private let key = EloKey(name: "torre", publicKey: "x", addedAt: .now)
    private let kept = HomeRoad.Kept(isClosed: false, by: .them, tells: false)

    @Test("só é novo sem resposta guardada, sem chave, sem caminho guardado e sem agente de lá")
    func onlyAMacThatNeverHadItIsNew() throws {
        try emptied { defaults in
            func isNew(keys: [EloKey] = [], kept: HomeRoad.Kept? = nil, answers: Bool = false, agents: Bool = false) -> Bool {
                HomeWindows.isNew(defaults, keys: keys, kept: kept, answersNow: answers, hasItsAgents: agents)
            }
            #expect(isNew())
            #expect(!isNew(keys: [key]), "de uma versão antiga, só com a chave registrada")
            #expect(!isNew(kept: kept) && !isNew(answers: true) && !isNew(agents: true))
            defaults.set(true, forKey: HomeWindows.answered)
            #expect(!isNew(), "já respondeu uma vez, e agora o PC está desligado")
            defaults.removeObject(forKey: HomeWindows.answered)
            #expect(isNew())
        }
    }

    @Test("o ssh tem para onde ir quando o nome que usaria não é o que se pediu")
    func aNameLeadsSomewhere() {
        #expect(HomeWindows.isNamed("windows", in: "user dev\nhostname 192.168.0.20\nport 22\n"))
        #expect(HomeWindows.isNamed("windows", in: "HostName torre.local\n"))
        for nothing in [nil, "", "user dev\n", "hostname windows\n", "hostname Windows\n", "hostname\n"] {
            #expect(!HomeWindows.isNamed("windows", in: nothing), "\(nothing ?? "nada")")
        }
    }

    @Test("pergunta ao ssh uma vez, e outra quando o prazo passa; quem já o teve não pergunta")
    func itAsksAgainOnlyLater() async throws {
        let ssh = ToldSsh()
        func lookup(_ lasts: Duration, was: Bool = false) -> HomeLookup {
            HomeLookup(host: "windows", lasts: lasts, wasThere: { was }) { _ in
                ssh.ask()
            }
        }
        let patient = lookup(.seconds(600))
        #expect(!patient.leads() && !patient.leads() && ssh.asked == 1)
        let quick = lookup(.zero)
        #expect(!quick.leads())
        ssh.tell("hostname 10.0.0.7\n")
        #expect(quick.leads() && !patient.leads())
        let before = ssh.asked
        #expect(lookup(.zero, was: true).leads() && ssh.asked == before)
    }

    @Test("sem para onde ir, nenhum ssh nem scp; com o nome no ~/.ssh/config, procura")
    func nothingIsCalledWithoutAPlace() async {
        for leads in [false, true] {
            let runner = FakeRunner([:])
            var config = BridgeConfig()
            config.road = HomeRoad(url: URL.temporaryDirectory.appending(path: "road-\(UUID().uuidString).json"))
            config.road.leads = { leads }
            let bridge = WindowsBridge(config: config, runner: runner)
            let status = await bridge.status()
            #expect(status.windows == .unreachable && runner.recorded.isEmpty == !leads)
            #expect(leads || status.problems.isEmpty)
            #expect((config.sshPath == HomeRoad.ssh) == leads && (config.scpPath == HomeRoad.scp) == leads)
        }
    }
}
