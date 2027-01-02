import AppKit
import BridgeCore
import Observation

extension HostComputer: Identifiable {
    static var another: String { Words.People.another }
    static let demo = HostMachine(String(repeating: "02", count: 32)).map {
        HostComputer(machine: $0, name: Words.DemoNames.server, system: .linux, controls: false, waiting: false)
    }

    public var id: String { machine.text }
    var called: String { name.map(HostShown.clean) ?? Self.another }
    var symbol: String {
        switch system {
        case .mac: "laptopcomputer"
        case .windows: "pc"
        case .linux: "server.rack"
        case .unknown, nil: "desktopcomputer"
        }
    }
}

struct HostCodeKey: Hashable {
    let machine: HostMachine?
    let agent: String
}

enum HostCodeSeen: Equatable {
    case looking
    case seen(HostCode)
    case not(String)
}

struct HostWarning: Equatable, Identifiable {
    let id: String
    let text: String
}

@MainActor @Observable final class HostModel {
    let phrases: HostPhrases
    private(set) var errands = HostErrands()
    private(set) var computers: [HostComputer] = []
    private(set) var lists: [HostMachine: HostAgentList] = [:]
    private(set) var listedAt: [HostMachine: Date] = [:]
    private(set) var lookProblems: [HostMachine: String] = [:]
    private(set) var silent: Set<HostMachine> = []
    private(set) var withoutClaude: Set<HostMachine> = []
    private(set) var paths: [HostMachine: HostPath] = [:]
    private(set) var reach: HostReach?
    private(set) var uses: [HostMachine: HostUsed] = [:]
    private(set) var asksToShow: HostMachine?
    private(set) var codes: [HostCodeKey: HostCodeSeen] = [:]
    private var kept: [HostStuck] = []
    private var keptUnreadable = 0
    private(set) var keptAside: [HostKeptAside] = []
    private var isAsking = false
    private var asksAgain = false
    private let desk: any HostDesk
    private(set) var watched: HostComputer?
    private(set) var looking: Set<HostMachine> = []
    private var drafts: [HostMachine: [String: String]] = [:]
    private var lookAgain: Set<HostMachine> = []
    private var isDown = false
    private var following: Task<Void, Never>?
    private var watching: Task<Void, Never>?
    private var askingAgain: Task<Void, Never>?
    @ObservationIgnored var erases: (() async -> Erasing.Told)?
    @ObservationIgnored var endsTheRest: (() async -> Void)?
    @ObservationIgnored var staysAwake: SleepGuard?
    @ObservationIgnored var tellsUse: ((HostUsed, String, @escaping () -> Void) -> Void)?
    private(set) var guests = 0
    @ObservationIgnored private(set) var account: AccountModel?

    init(desk: any HostDesk, phrases: HostPhrases) {
        self.desk = desk
        self.phrases = phrases
    }

    func hasAccounts(now: @escaping () -> Date = { .now }) {
        account = AccountModel(desk: desk, now: now)
    }

    static func here(
        in folder: URL = .applicationSupportDirectory.appending(path: "KiwiBridge/computers"),
        program: URL? = Bundle.main.url(forAuxiliaryExecutable: "bridge-host"),
        phrases: HostPhrases? = HostPhrases.load(Bundle.main.url(forResource: HostPhrases.fileName, withExtension: "json", subdirectory: HostPhrases.folder)),
        accounts: HostAccounts? = HostAccounts(Bundle.main.object(forInfoDictionaryKey: "KBAccounts") as? String)
    ) -> HostModel? {
        guard let program, let phrases else { return nil }
        let asker = Asker()
        let keys = HostChipKeys(says: { BridgeLog.write(.error, .elo, $0) }, reason: { box in await asker.model?.reason(box) })
        let keeper = HostKeeper(
            list: { HostList.read(in: folder) },
            open: { joining in HostTalk.open(program, joining: joining, keys: keys, accounts: accounts) { BridgeLog.write(.info, .elo, $0) } })
        let model = HostModel(desk: keeper, phrases: phrases)
        asker.model = model
        model.erases = { await Erasing.run(program) }
        let data = folder.deletingLastPathComponent().deletingLastPathComponent()
        model.staysAwake = ponteSleepGuard
        model.endsTheRest = { if Erasing.hasRest(in: data) { await Erasing.endTheRest(program) } }
        if accounts != nil {
            model.hasAccounts()
            model.account?.asksLogins = { HostLogins.ask(program) }
            model.account?.openPage = { NSWorkspace.shared.open($0) }
            model.account?.presence = MacOwnerCheck()
            model.account?.comeToFront = { NSApp.activate() }
        }
        return model
    }

    func start() {
        guard following == nil else { return }
        following = Task { await follow() }
        account?.look()
    }

    func eraseHere() async -> Erasing.Told {
        guard let erases else { return .stayed([Words.EraseTold.notOpened]) }
        await desk.stop()
        let log = BridgeLog.stop()
        let told = await erases()
        if case .stayed = told {
            if let log { BridgeLog.start(log) }
            await desk.resume()
        }
        return told
    }

    func follow() async {
        await endsTheRest?()
        await desk.start()
        for await event in desk.events { hear(event) }
    }

    var answersOthers: Bool {
        computers.contains { !$0.waiting } && ComputerHub.cutWord(account?.standing ?? .fine) == nil
    }

    var inSight: String? { InSight.line(computers, paths: paths, standing: account?.standing ?? .fine) }

    var isMoving: Bool {
        computers.flatMap { errands(with: $0.machine) }.contains { one in
            switch one.request {
            case .sendAway, .bringHere: !one.isOver
            default: false
            }
        }
    }

    func name(of machine: HostMachine) -> String { computers.first { $0.machine == machine }?.called ?? HostComputer.another }

    private func shown(_ who: HostWho?) -> HostShown {
        guard let who else { return HostShown(agent: Words.People.someAgent, there: HostComputer.another) }
        let computer = computers.first { $0.machine == who.machine }
        return HostShown(agent: who.shown.agent, there: computer?.name ?? who.shown.there)
    }

    func errands(with machine: HostMachine) -> [HostErrand] {
        errands.inSight.filter { $0.request.machine == machine && !$0.request.isLook }
    }

    var withoutComputer: [HostErrand] { errands.inSight.filter { $0.request.machine == nil && !$0.request.isLook } }

    var warnings: [HostWarning] {
        let asked = Set(kept.filter { $0.may == .choose }.map(\.crossing))
        return errands.warnings.filter { !asked.contains($0.crossing) }.map {
            HostWarning(id: $0.crossing, text: phrases.twoAwake(shown($0.who)))
        }
    }

    var stuck: [HostStuck] {
        let going = errands.inSight.filter { !$0.isOver }.map(\.request)
        return kept.filter { one in !going.contains { $0 == one.request || $0 == one.staysThere } }
    }

    var unreadable: Int { errands.inSight.contains { !$0.isOver && $0.request == .setUnreadableAside } ? 0 : keptUnreadable }

    func shown(_ stuck: HostStuck) -> HostShown {
        HostShown(agent: stuck.name ?? Words.People.someAgent, there: name(of: stuck.with))
    }

    func unstick(_ stuck: HostStuck) { ask(stuck.request, shown(stuck)) }

    func staysThere(_ stuck: HostStuck) { if let request = stuck.staysThere { ask(request, shown(stuck)) } }

    func setUnreadableAside() { ask(.setUnreadableAside, HostShown(agent: "", there: HostComputer.another)) }

    func saw(_ kept: HostKeptAside) {
        ask(.sawKeptAside(crossing: kept.crossing, isTalk: kept.commit == nil), HostShown(agent: "", there: HostComputer.another))
    }

    enum Doing {
        case waits, going, over, draft

        var line: String {
            switch self {
            case .waits: Words.DoingElsewhere.waits
            case .going: Words.DoingElsewhere.going
            case .over: Words.DoingElsewhere.over
            case .draft: Words.DoingElsewhere.draft
            }
        }
    }

    func doing(with machine: HostMachine) -> Doing? {
        let errands = errands(with: machine)
        let going = errands.filter { !$0.isOver }
        if going.contains(where: \.waitsForThePerson) { return .waits }
        if !going.isEmpty { return .going }
        if !errands.isEmpty { return .over }
        return drafts[machine]?.isEmpty == false ? .draft : nil
    }

    func draft(to agent: String, on machine: HostMachine) -> String { drafts[machine]?[agent] ?? "" }

    func keepDraft(_ text: String, to agent: String, on machine: HostMachine) {
        drafts[machine, default: [:]][agent] = text.isEmpty ? nil : text
    }

    func watch(_ computer: HostComputer, every pause: Duration = .seconds(20), isInSight: () -> Bool = { true }) async {
        watched = computer
        look(at: computer)
        while (try? await Task.sleep(for: pause)) != nil {
            if !isDown, isInSight() { look(at: computer) }
        }
        if watched == computer { watched = nil }
    }

    func watchAll(_ isWatched: Bool, every pause: Duration = .seconds(60)) {
        say { await $0.watch(isWatched) }
        askingAgain?.cancel()
        askingAgain = nil
        guard isWatched else { return }
        askingAgain = Task { [weak self] in
            repeat {
                guard let self else { return }
                if !isDown, !isAsking, !computers.isEmpty { askCrossings() }
            } while (try? await Task.sleep(for: pause)) != nil
        }
    }

    func seeAll(_ isInSight: Bool) { say { await $0.inSight(isInSight) } }

    private func say(_ says: @escaping @Sendable (any HostDesk) async -> Void) {
        let before = watching
        watching = Task { [desk] in
            await before?.value
            await says(desk)
        }
    }

    func look(at computer: HostComputer) {
        guard looking.insert(computer.machine).inserted else { return }
        ask(.agents(on: computer.machine), HostShown(agent: "", there: computer.called))
    }

    func ask(_ request: HostRequest, _ shown: HostShown) {
        Task {
            let number = await desk.number()
            errands.add(number, request, shown)
            do throws(HostUnasked) {
                try await desk.ask(request, as: number)
            } catch {
                errands.notAsked(number, error)
                giveBack(number)
                closeLooks()
            }
        }
    }

    func lookAtCode(_ key: HostCodeKey, there: String) {
        guard codes[key] != .looking else { return }
        codes[key] = .looking
        ask(.code(on: key.machine, agent: key.agent), HostShown(agent: "", there: there))
    }

    func cancel(_ errand: HostErrand) {
        Task { await desk.cancel(errand.number) }
    }

    func goesOn(_ errand: HostErrand) {
        errands.goesOn(errand.number)
        Task { await desk.goesOn(errand.number) }
    }

    func dismiss(_ errand: HostErrand) { errands.dismiss(errand.number) }

    func tryAgain(_ errand: HostErrand) {
        dismiss(errand)
        ask(errand.request, errand.shown)
    }

    func reason(_ box: HostBox) -> String? {
        guard let errand = errands.inSight.first(where: { $0.number == box.errand && !$0.isOver }) else {
            return account?.shown(box).flatMap { phrases.reason(box, $0) }
        }
        errands.confirming(box.errand)
        return phrases.reason(box, errand.shown)
    }

    func line(_ errand: HostErrand) -> String {
        if let why = errand.notAsked { return phrases.notAsked(why, errand.shown) }
        guard errand.ended != nil else { return phrases.step(errand.step, of: errand.request, errand.shown) }
        return phrases.end(errand) ?? ""
    }

    private func received(_ count: Int) {
        guests = count
        staysAwake?.update(.others, guests: count)
    }

    private func heard(_ used: HostUsed) {
        uses[used.machine] = used.isEmpty ? nil : used
        let title = known(used).map { Words.UsedNotice.title(name: $0) } ?? Words.UsedNotice.someone
        tellsUse?(used, title) { [weak self] in self?.say { await $0.toldOfUse(used.machine) } }
    }

    private func known(_ used: HostUsed) -> String? {
        (computers.first { $0.machine == used.machine }?.name ?? used.name).map(HostShown.clean)
    }

    func name(of used: HostUsed) -> String { known(used) ?? HostComputer.another }

    var usedByGone: [HostUsed] {
        let listed = Set(computers.map(\.machine))
        return uses.values.filter { !listed.contains($0.machine) }.sorted { ($0.times.first?.last ?? 0, $0.id) > ($1.times.first?.last ?? 0, $1.id) }
    }

    func isGone(_ machine: HostMachine) -> Bool { !computers.isEmpty && !computers.contains { $0.machine == machine } }

    func showsUse(of machine: HostMachine) { asksToShow = machine }

    func showedUse() { asksToShow = nil }

    func hear(_ event: HostEvent) {
        account?.hear(event)
        errands.hear(event)
        if case .news(let number, .ended) = event { giveBack(number) }
        closeLooks()
        switch event {
        case .guests(let count): received(count)
        case .closed(let how, _):
            if how != .hostGone { received(0) }
            isDown = true
            (paths, reach) = ([:], nil)
        case .path(let path): paths[path.machine] = path
        case .reach(let reach): self.reach = reach
        case .used(let used): heard(used)
        case .computers(let all): computers = all
        case .ready:
            isDown = false
            if let watched { look(at: watched) }
            askCrossings()
        case .news(let number, .ended):
            if let errand = errands.inSight.first(where: { $0.number == number }), errand.request.changesCrossings { askCrossings() }
        case .settled:
            if let watched { lookAnew(at: watched) }
            askCrossings()
        default: break
        }
        guard case .news(let number, .ended) = event, let errand = errands.inSight.first(where: { $0.number == number }),
            let machine = errand.request.machine
        else { return }
        if let watched, watched.machine == machine { lookAnew(at: watched) }
    }

    private func lookAnew(at computer: HostComputer) {
        if looking.contains(computer.machine) { lookAgain.insert(computer.machine) } else { look(at: computer) }
    }

    private func giveBack(_ number: UInt64) {
        guard let errand = errands.inSight.first(where: { $0.number == number }), errand.surelyNotSent,
            case .say(let machine, let agent, let text) = errand.request, draft(to: agent, on: machine).isEmpty
        else { return }
        keepDraft(text, to: agent, on: machine)
    }

    func askCrossings() {
        guard !isAsking else {
            asksAgain = true
            return
        }
        (isAsking, asksAgain) = (true, false)
        ask(.crossings, HostShown(agent: "", there: HostComputer.another))
    }

    private func closeLooks() {
        for errand in errands.inSight where errand.request.isLook && errand.isOver {
            if case .code(let machine, let agent) = errand.request {
                let why = phrases.noCode(errand.ended, isComing: machine != nil, errand.shown)
                let seen: HostCodeSeen = if case .code(let code) = errand.ended { .seen(code) } else { .not(why) }
                codes[HostCodeKey(machine: machine, agent: agent)] = seen
                errands.dismiss(errand.number)
                continue
            }
            if let machine = errand.request.machine {
                withoutClaude.remove(machine)
                silent.remove(machine)
                if case .done(.notDone(let why)) = errand.ended, why.isNoClaude { withoutClaude.insert(machine) }
                if case .done(.agents(let list)) = errand.ended {
                    lists[machine] = list
                    listedAt[machine] = .now
                    lookProblems[machine] = nil
                } else {
                    lookProblems[machine] = line(errand)
                    if errand.ended?.isSilence == true { silent.insert(machine) }
                }
            }
            if case .crossings(let known) = errand.ended {
                (kept, keptUnreadable, keptAside) = (known.stuck, known.unreadable, known.kept)
                for crossing in known.known {
                    let shown = HostShown(agent: crossing.landing?.name ?? Words.People.someAgent, there: HostComputer.another)
                    errands.name(crossing.id, HostWho(shown, on: crossing.with))
                }
            }
            errands.dismiss(errand.number)
            if errand.request == .crossings {
                isAsking = false
                if asksAgain, !isDown { askCrossings() }
            }
            if let machine = errand.request.machine {
                looking.remove(machine)
                if lookAgain.remove(machine) != nil, !isDown, let watched, watched.machine == machine { look(at: watched) }
            }
        }
    }
}

@MainActor private final class Asker {
    weak var model: HostModel?
}

extension HostErrand {
    var surelyNotSent: Bool {
        if notAsked != nil { return true }
        return switch ended {
        case .noRoad, .notSent, .boxFailed, .cancelled: true
        case .refused(let why), .done(.notDone(let why)): why != .unsure
        default: false
        }
    }
}
