import BridgeCore
import Foundation

extension AppModel {
    private var leaving: HomeLeaving { HomeLeaving(road: road, keys: eloKeys) }

    private func closing(by: HomeRoad.By, stuck: Int?) -> HomeClosing {
        .decide(.init(by: by, hasRecovered: hasRecovered, busy: busy, isLeavingStuck: leavingStuck != nil, stuck: stuck))
    }

    func homeIsGone(_ machine: HostMachine, name: String?, by: HomeRoad.By) {
        leave { try $0.ends(machine, home: homeMachine, name: name, by: by, waits: closing(by: by, stuck: nil) != .closes) }
        Task { await settleHome() }
    }

    func settleHome() async {
        guard homeKept?.isWaiting == true else { return }
        let stuck = await service.stuckCrossings().count
        guard let homeKept, homeKept.isWaiting, closing(by: homeKept.by, stuck: stuck) == .closes else { return }
        leave { try $0.finish() }
    }

    private func leave(_ act: (HomeLeaving) throws -> Void) {
        guard !isDemo else { return }
        let (before, wasClosed) = (homeKept, isHomeClosed)
        var failed = false
        do { try act(leaving) } catch { failed = true }
        readRoad()
        if failed { homeNotice = isHomeClosed ? HomeClosed.keyLeft : HomeClosed.notClosed }
        guard isHomeClosed, !wasClosed || before != homeKept else { return }
        setElo(false)
        if homeKept?.by == .us {
            forgetHomeAnswers()
            registeredKeys = eloKeys.load()
        }
        Task { await refresh() }
    }

    func homeJoined(_ machines: [HostMachine]) {
        guard !isDemo else { return }
        try? road.joined(machines)
        readRoad()
    }

    func useHomeAgain() async {
        homeNotice = nil
        guard await ownerCheck.confirm(reason: HomeClosed.reason) == .approved else {
            homeNotice = HomeClosed.notConfirmed
            return
        }
        guard !isDemo else { return showHome(isClosed: false) }
        do { try leaving.reopen() } catch { homeNotice = HomeClosed.notReopened }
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
