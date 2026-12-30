import BridgeCore
import Foundation

extension AppModel {
    func homeIsGone(_ machine: HostMachine, name: String?, by: HomeLeaving.By) {
        guard !isDemo else { return }
        let leaving = HomeLeaving(road: road, keys: eloKeys)
        do {
            guard try leaving.ends(machine, home: homeMachine, name: name, by: by) else { return }
        } catch {
            homeNotice = HomeClosed.notClosed
        }
        readRoad()
        guard isHomeClosed else { return }
        setElo(false)
        if by == .us {
            forgetHomeAnswers()
            registeredKeys = eloKeys.load()
        }
        Task { await refresh() }
    }

    func homeJoined(_ machine: HostMachine) {
        try? HomeLeaving(road: road, keys: eloKeys).joined(machine)
        readRoad()
    }

    func useHomeAgain() async {
        homeNotice = nil
        guard await ownerCheck.confirm(reason: HomeClosed.reason) == .approved else {
            homeNotice = HomeClosed.notConfirmed
            return
        }
        guard !isDemo else { return showHome(isClosed: false) }
        do { try road.reopen() } catch { homeNotice = HomeClosed.notKept }
        readRoad()
        guard !isHomeClosed else { return }
        setElo(EloSwitch.isOn())
        await refresh()
    }

    func stopTellingOfHome() {
        homeNotice = nil
        guard !isDemo else { return showHome(isClosed: isHomeClosed) }
        try? road.stopTelling()
        readRoad()
    }

    func farewellFacts(hasBuilds: Bool) -> HomeFarewell.Facts {
        HomeFarewell.Facts(
            isBusy: !busy.canStartElo, isFreed: mode == .game, answers: status?.windows == .reachable, hasBuilds: hasBuilds,
            stuck: stuckCrossings.map(\.record.agent.tab))
    }
}
