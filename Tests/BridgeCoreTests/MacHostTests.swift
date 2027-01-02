import Foundation
import Synchronization
import Testing
@testable import BridgeCore

@Suite struct MacHostStateTests {
    let gb: UInt64 = 1_000_000_000

    @Test func notReadySaysWhy() {
        let mem = Memory(usedBytes: 8 * gb, totalBytes: 16 * gb)
        #expect(
            MacHostState(onPower: false, lidOpen: true, memory: mem, availableBytes: 8 * gb).notReady
                == "O Mac está na bateria. Ligue na tomada pra trazer agentes.")
        #expect(MacHostState(onPower: true, lidOpen: false, memory: mem, availableBytes: 8 * gb).notReady == nil)
        #expect(
            MacHostState(onPower: false, lidOpen: false, memory: mem, availableBytes: 8 * gb).notReady
                == "O Mac está na bateria. Ligue na tomada pra trazer agentes.")
        #expect(MacHostState(onPower: true, lidOpen: true, memory: mem, availableBytes: 8 * gb).notReady == nil)
        #expect(MacHostState(onPower: nil, lidOpen: nil, memory: mem, availableBytes: 8 * gb).notReady == nil)
    }

    @Test func warnsWhenClosingTheLidWouldSleep() {
        let mem = Memory(usedBytes: 8 * gb, totalBytes: 16 * gb)
        func state(lid: Bool?, external: Bool?) -> MacHostState {
            MacHostState(onPower: true, lidOpen: lid, externalDisplay: external, memory: mem, availableBytes: 8 * gb)
        }
        #expect(
            state(lid: true, external: false).lidWarning
                == "Sem monitor externo, fechar a tampa faz o Mac dormir, e os agentes param até abrir de novo.")
        #expect(state(lid: true, external: true).lidWarning == nil)
        #expect(state(lid: false, external: false).lidWarning == nil)
        #expect(state(lid: nil, external: false).lidWarning == nil)
        #expect(state(lid: true, external: nil).lidWarning == nil)
        #expect(state(lid: true, external: false).notReady == nil)
    }

    @Test func readsThisMac() {
        let state = MacHost.current()
        #expect(state.memory.totalBytes > 0)
        #expect(state.availableBytes <= state.memory.totalBytes)
    }
}

final class FakeAssertions: SleepAssertions {
    private let log = Mutex<[String]>([])
    var events: [String] { log.withLock { $0 } }
    func hold(reason: String) -> UInt32? { log.withLock { $0.append("hold \(reason)") }; return 7 }
    func release(_ id: UInt32) { log.withLock { $0.append("release \(id)") } }
}

@Suite struct SleepGuardTests {
    @Test func holdsOnlyWhileAgentsAreHere() {
        let fake = FakeAssertions()
        let guardian = SleepGuard(assertions: fake)
        guardian.update(.home, guests: 0)
        #expect(!guardian.isHolding)
        guardian.update(.home, guests: 1)
        guardian.update(.home, guests: 3)
        #expect(guardian.isHolding)
        guardian.update(.home, guests: 0)
        #expect(!guardian.isHolding)
        guardian.update(.home, guests: 0)
        #expect(fake.events == ["hold Bridge: 1 agente veio de outro computador", "release 7"])
    }

    @Test func holdsForBothRoadsUntilTheLastOneIsGone() {
        let fake = FakeAssertions()
        let guardian = SleepGuard(assertions: fake)
        guardian.update(.home, guests: 1)
        guardian.update(.others, guests: 2)
        guardian.update(.home, guests: 0)
        #expect(guardian.isHolding)
        guardian.update(.others, guests: 0)
        #expect(!guardian.isHolding)
        #expect(fake.events.count == 2)
    }

    @Test func aListThatFailedOrCameShortOnceLetsNobodySleep() {
        let guardian = SleepGuard(assertions: FakeAssertions())
        guardian.looked(atHome: 1)
        guardian.looked(atHome: nil)
        guardian.looked(atHome: 0)
        #expect(guardian.isHolding)
        #expect(guardian.guests(on: .home) == 1, "a tela diz o mesmo que segura")
        guardian.looked(atHome: 1)
        guardian.looked(atHome: 0)
        #expect(guardian.isHolding)
        guardian.looked(atHome: 0)
        #expect(!guardian.isHolding)
    }

    @Test func releasesWhenGoneAway() {
        let fake = FakeAssertions()
        do {
            let guardian = SleepGuard(assertions: fake)
            guardian.update(.home, guests: 2)
        }
        #expect(fake.events == ["hold Bridge: 2 agentes vieram de outro computador", "release 7"])
    }
}
