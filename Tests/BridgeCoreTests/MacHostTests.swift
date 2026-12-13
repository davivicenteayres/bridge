import Foundation
import Synchronization
import Testing
@testable import BridgeCore

@Suite struct MacCapacityTests {
    let gb: UInt64 = 1_000_000_000

    @Test func defaultWhenNothingRunsHere() {
        // 10 GB available - 4 reserved = 6 GB / 1.5 GB = 4.
        let c = MacCapacity.estimate(available: 10 * gb)
        #expect(c.fits == 4)
        #expect(c.perAgent == MacCapacity.defaultPerAgent)
        #expect(c.label == "cabem ~4")
    }

    @Test func measuredAgentsTakeOverWhenBigger() {
        // Average of 2 and 4 GB = 3 GB per agent: 10 - 4 = 6 GB → 2.
        let c = MacCapacity.estimate(available: 10 * gb, measured: [2 * gb, 4 * gb, 0])
        #expect(c.perAgent == 3 * gb)
        #expect(c.fits == 2)
    }

    @Test func smallFreshAgentsDontInflateTheEstimate() {
        let c = MacCapacity.estimate(available: 10 * gb, measured: [200_000_000])
        #expect(c.perAgent == MacCapacity.defaultPerAgent)
    }

    @Test func belowTheReserveNothingFits() {
        #expect(MacCapacity.estimate(available: 3 * gb).fits == 0)
        #expect(MacCapacity.estimate(available: 3 * gb).label == "não cabe mais nenhum")
        #expect(MacCapacity.estimate(available: 5_600_000_000).label == "cabe ~1")
    }

    @Test func notReadySaysWhy() {
        let mem = Memory(usedBytes: 8 * gb, totalBytes: 16 * gb)
        #expect(
            MacHostState(onPower: false, lidOpen: true, memory: mem, availableBytes: 8 * gb).notReady
                == "O Mac está na bateria. Ligue na tomada pra trazer agentes.")
        // Lid closed on the charger is fine (#1148); on battery the charger is what's missing.
        #expect(MacHostState(onPower: true, lidOpen: false, memory: mem, availableBytes: 8 * gb).notReady == nil)
        #expect(
            MacHostState(onPower: false, lidOpen: false, memory: mem, availableBytes: 8 * gb).notReady
                == "O Mac está na bateria. Ligue na tomada pra trazer agentes.")
        #expect(MacHostState(onPower: true, lidOpen: true, memory: mem, availableBytes: 8 * gb).notReady == nil)
        // Unknown isn't a no.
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
        // Already closed (so a monitor keeps it awake), no lid, or unknown: nothing to say.
        #expect(state(lid: false, external: false).lidWarning == nil)
        #expect(state(lid: nil, external: false).lidWarning == nil)
        #expect(state(lid: true, external: nil).lidWarning == nil)
        #expect(state(lid: true, external: false).notReady == nil)
    }

    @Test func readsThisMac() {
        let state = MacHost.current()
        #expect(state.memory.totalBytes > 0)
        #expect(state.availableBytes <= state.memory.totalBytes)
        let mine = MacHost.residentBytes(pids: [Int(getpid()), 999_999])
        #expect(mine[0] > 0)
        #expect(mine[1] == 0)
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
        guardian.update(migratedAgents: 0)
        #expect(!guardian.isHolding)
        guardian.update(migratedAgents: 1)
        guardian.update(migratedAgents: 3)  // still one assertion
        #expect(guardian.isHolding)
        guardian.update(migratedAgents: 0)
        #expect(!guardian.isHolding)
        guardian.update(migratedAgents: 0)
        #expect(fake.events == ["hold Kiwi Bridge: 1 agente veio de outro computador", "release 7"])
    }

    @Test func releasesWhenGoneAway() {
        let fake = FakeAssertions()
        do {
            let guardian = SleepGuard(assertions: fake)
            guardian.update(migratedAgents: 2)
        }
        #expect(fake.events == ["hold Kiwi Bridge: 2 agentes vieram de outro computador", "release 7"])
    }
}
