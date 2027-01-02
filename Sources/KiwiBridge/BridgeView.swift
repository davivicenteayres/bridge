import BridgeCore
import SwiftUI

struct BridgeView: View {
    @Environment(AppModel.self) private var model
    @Environment(HostModel.self) private var host: HostModel?
    var hub: HubAround?
    @Environment(OpensWithMac.self) private var opensWithMac: OpensWithMac?
    @State private var isHeld = false
    @State private var isAsking = false

    var body: some View {
        let plan = model.plan
        let scene = PonteScene(model: model, plan: plan, others: hub?.others ?? [])
        let isAway = scene.kind != .crossing && hub?.showsAway(scene.asSpoke) == true
        let doing = hub.flatMap { hub in hub.twin.flatMap { hub.host.doing(with: $0) } }
        let isBusy = isAsking || doing != nil
        let staysOpen = !isAway && isHeld && isBusy
        VStack(alignment: .leading, spacing: 20) {
            if model.isHomeClosed {
                PageHeader(title: HomeClosed.title, subtitle: HomeClosed.line)
                HomeClosedCard(isJoined: isHomeJoined).padding(14).cardGlass(in: .rect(cornerRadius: 14))
            } else {
                PageHeader(title: isAway ? ComputerHub.awayTitle : scene.title, subtitle: isAway ? ComputerHub.awayLine : scene.subtitle)
                if let told = HomeClosed.told(model.homeKept) { ProblemsBox(problems: [told]) }
                if let notice = model.homeNotice { ProblemsBox(problems: [notice]) }
            }
            if scene.kind == .alone, let hub, hub.computers.isEmpty {
                GrowingButton(Words.FirstJoin.button, action: hub.join)
                    .buttonStyle(.glassProminent)
                    .tint(Tone.live)
                    .controlSize(.extraLarge)
            }
            if let host = hub?.host ?? host, let opensWithMac, opensWithMac.mayAsk { OpensAtLoginQuestion(host: host, opens: opensWithMac) }
            if let host = hub?.host ?? host { HostNotices(model: host, showsAll: hub?.showsAllStuck == true) }
            if let hub, !hub.notices.isEmpty {
                HubNotices(lines: hub.notices, enterWord: ComputerHub.enterWord(hub.standing, among: hub.computers), enter: hub.enter)
            }

            if !model.recoveryProblems.isEmpty {
                ProblemsBox(problems: model.recoveryProblems)
            }
            if let run = model.crossing, !run.undoProblems.isEmpty {
                ProblemsBox(problems: run.undoProblems)
            }
            ForEach(model.stuckCrossings) { stuck in
                StuckCrossingCard(stuck: stuck)
            }
            if let notice = model.stuckNotice {
                HStack(alignment: .firstTextBaseline, spacing: 10) {
                    Label(notice, systemImage: "checkmark.circle.fill")
                        .symbolRenderingMode(.multicolor)
                        .textSelection(.enabled)
                        .fixedSize(horizontal: false, vertical: true)
                    Spacer(minLength: 0)
                    Button(Words.Buttons.ok) { model.stuckNotice = nil }
                        .buttonStyle(.glass)
                        .controlSize(.small)
                }
                .padding(14)
                .cardGlass(in: .rect(cornerRadius: 14))
            }

            if let hub {
                ComputersHub(
                    spokes: hub.spokes(scene.asSpoke, isHomeClosed: model.isHomeClosed || scene.kind == .alone), chosen: hub.place(scene.asSpoke),
                    book: hub.book,
                    hasNotices: !hub.notices.isEmpty,
                    choose: { (isHeld, hub.chosen) = (false, $0) }, join: hub.join)
            }

            if let hub, let other = hub.other(scene.asSpoke) ?? (staysOpen ? hub.same(scene.asSpoke) : nil) {
                if scene.kind == .crossing {
                    HStack(spacing: 10) {
                        ProgressView().controlSize(.small)
                        Text(scene.title)
                    }
                    .accessibilityElement(children: .combine)
                }
                HostPanel(
                    computer: other, model: hub.host, mine: model.sessions(on: .mac)?.sessions ?? [],
                    presetsHere: model.loadPresets().presets, projectsHere: model.isDemo ? DemoService.story.projectFolders.keys.sorted() : [],
                    forget: hub.forget.map { forget in { forget(other.machine) } },
                    entered: ComputerHub.entered(ComputerHub.name(of: other), since: ComputerHub.since(hub.account)[other.machine]),
                    home: farewell(other),
                    asksToForget: hub.asksToForget, cut: hub.cut, leaves: hub.leaves(other),
                    opensUse: hub.opensUse, seeHere: { (isHeld, hub.chosen) = (false, ComputerHub.home) }
                )
                .id(other.id)
                if isAway || staysOpen {
                    if scene.kind != .looking { BridgeColumn(scene: scene, plan: plan, top: 0, isAway: isAway).frame(maxWidth: 320).frame(maxWidth: .infinity) }
                    ShutdownCard(pauses: pauses(scene, isAway: isAway))
                }
            } else if model.isHomeClosed || scene.kind == .alone {
                thisMac(scene)
                ShutdownCard(pauses: pauses(scene, isAway: false))
            } else {
                homeBridge(scene, plan)
                if let hub, let forget = hub.forget, let same = hub.same(scene.asSpoke) {
                    AlsoInTheAccount(
                        entered: ComputerHub.entered(ComputerHub.name(of: same), since: ComputerHub.since(hub.account)[same.machine]),
                        home: farewell(same), forget: { forget(same.machine) },
                        doing: doing, asksToForget: hub.asksToForget, show: { isHeld = true }, isCut: hub.cut != nil, leaves: hub.leaves(same),
                        used: hub.host.uses[same.machine]
                    )
                    .id("account")
                }
            }

            if let host = hub?.host {
                ForEach(host.usedByGone) { UsedByGone(used: $0, name: host.name(of: $0)) }
            }

            if let run = model.modeRun {
                ModeRunPanel(run: run)
            }
            if let problems = model.status?.problems, !problems.isEmpty, model.mode != .offline {
                ProblemsBox(problems: problems)
            }
        }
        .moving(.smooth(duration: 0.3), value: scene.kind)
        .preference(key: QuietFooter.self, value: isAway)
        .onPreferenceChange(PanelAsks.self) { [$isAsking] in $isAsking.wrappedValue = $0 }
        .onChange(of: [isAway, isBusy], initial: true) { isHeld = ComputerHub.holds(isHeld, showsAway: isAway, isBusy: isBusy) }
        .onChange(of: opensWithMac?.state, initial: true) { OpensAtLoginQuestion.hasChosen(opensWithMac) }
        .task { await model.refreshPonte(force: true) }
    }

    private func farewell(_ one: HostComputer) -> HomeFarewell {
        guard !model.isHomeClosed else { return .nothing }
        guard hub?.twin == one.machine else { return .maybe(ComputerHub.mayBeHome(one, hasHome: model.hasHomeAccess)) }
        return .home(model.farewellFacts())
    }

    private func pauses(_ scene: PonteScene, isAway: Bool) -> PausesHere {
        .of(
            isAlone: scene.kind == .alone, hasOthers: hub?.computers.contains { !$0.waiting } == true, isHomeClosed: model.isHomeClosed,
            isAway: isAway)
    }

    private var awake: ComputerHub.AwakeNote? {
        let fromOthers = hub.map { $0.host.guests + $0.demoGuests } ?? 0
        return ComputerHub.awakeNote(guests: model.homeGuests + fromOthers, on: model.macPlace?.state)
    }

    private var isHomeJoined: Bool { hub?.computers.contains { $0.machine.text == model.homeKept?.machine && !$0.waiting } == true }

    private func thisMac(_ scene: PonteScene) -> PlaceCard {
        PlaceCard(computer: .mac, isHere: true, status: scene.macStatus, tokens: scene.macTokens, empty: Words.Card.noneHere, awake: awake)
    }

    @ViewBuilder private func homeBridge(_ scene: PonteScene, _ plan: CrossingPlan) -> some View {
        HStack(alignment: .top, spacing: 16) {
            thisMac(scene)
            BridgeColumn(scene: scene, plan: plan)
                .frame(width: 250)
            PlaceCard(computer: .windows, isHere: false, status: scene.windowsStatus, tokens: scene.windowsTokens, empty: scene.windowsEmpty)
        }

        ShutdownCard()
    }
}

@MainActor
struct PonteScene {
    enum Kind: Equatable, CaseIterable {
        case looking
        case onWindows, crossing, onMac, offline
        case nobody, free, alone
    }

    struct Token: Identifiable {
        enum Style { case plain, leaving, arriving }
        var id: String
        var name: String
        var role: AgentRole?
        var caption: String
        var asleep = false
        var alert = false
        var inTerminal = false
        var style = Style.plain
    }

    let model: AppModel
    let plan: CrossingPlan
    var others: [WhereAgentsAre.Place] = []

    var run: CrossingRun? { model.crossing }
    var mode: BridgeStatus.Mode? { model.mode }

    var kind: Kind {
        if run?.isRunning == true { return .crossing }
        if model.isHomeNew { return .alone }
        switch mode {
        case nil, .unknown: return .looking
        case .offline: return .offline
        case .game: return model.migratedAgents.isEmpty ? .free : .onMac
        case .code:
            if plan.coming.isEmpty && plan.staying.isEmpty { return model.migratedAgents.isEmpty ? .nobody : .onMac }
            return .onWindows
        }
    }

    private var agentsHere: Int { (model.macAgents?.agents.count ?? 0) + model.macTerminalAgents.count }

    static func withAgentsThere(here: Int, mayCome: Bool, others: [WhereAgentsAre.Place] = []) -> (title: String, line: String) {
        let title = WhereAgentsAre.title(here: "Mac", hasHere: here > 0, there: "Windows", hasThere: true, others: others)
        guard here > 0 else {
            return (title, Words.Ponte.needWindows)
        }
        return (
            title,
            mayCome ? Words.Ponte.bringWindows : Words.Ponte.noneFromWindows
        )
    }

    var title: String {
        switch kind {
        case .looking: Words.Ponte.looking
        case .onWindows: Self.withAgentsThere(here: agentsHere, mayCome: !plan.coming.isEmpty, others: others).title
        case .crossing:
            run.map { run in
                let (count, computer) = (run.agents.count, Words.place(run.destination))
                if run.cancelling { return Words.Ponte.cancelling }
                return run.direction == .toMac
                    ? Words.Ponte.bringing(count: count, computer: computer) : Words.Ponte.sending(count: count, computer: computer)
            } ?? ""
        case .onMac: WhereAgentsAre.title(here: "Mac", hasHere: true, there: "Windows", hasThere: false, others: others)
        case .offline: Words.Ponte.away
        case .alone:
            others.isEmpty
                ? Words.FirstJoin.title : WhereAgentsAre.title(besides: "Mac", hasHere: agentsHere > 0, others: others)
        case .nobody: Words.Ponte.nobody
        case .free: Words.Ponte.free
        }
    }

    var subtitle: String {
        switch kind {
        case .looking: Words.Ponte.waiting
        case .onWindows: Self.withAgentsThere(here: agentsHere, mayCome: !plan.coming.isEmpty).line
        case .crossing:
            run.map { run in
                if run.cancelling { return Words.Ponte.whoStays(to: Words.place(run.destination), from: Words.place(run.origin)) }
                return run.direction == .toMac
                    ? Words.Ponte.windowsGetsFree
                    : Words.Ponte.macGetsFree
            } ?? ""
        case .onMac:
            mode == .game
                ? Words.Ponte.sendBack
                : Words.Ponte.goesOnHere
        case .offline: Words.Ponte.awayLine
        case .alone: others.isEmpty ? Words.FirstJoin.line : Words.FirstJoin.choose
        case .nobody: Words.Ponte.nobodyLine
        case .free: Words.Ponte.freeThere
        }
    }

    var macStatus: String {
        guard let place = model.macPlace else { return Words.Card.lookingAround }
        if kind == .crossing { return run?.direction == .toWindows ? Words.Card.gettingFree : Words.Card.receiving }
        let power = place.state.onPower == false ? Words.Card.onBattery : Words.Card.pluggedIn
        let came = model.migratedAgents.count
        let terminal = MacCard.count(background: 0, inTerminal: model.macTerminalAgents.count).map { "\($0) · " } ?? ""
        if came > 0 { return "\(Words.Card.cameFromWindows(count: came)) · \(terminal)\(power)" }
        let agents = MacCard.count(background: model.macAgents?.agents.count ?? 0, inTerminal: model.macTerminalAgents.count)
        return (agents.map { "\($0) · " } ?? "") + "\(power) · \(Words.Card.gbFree(size: Format.gb(place.state.availableBytes)))"
    }

    var macTokens: [Token] {
        let here = MacCard.agents(background: model.macAgents?.agents ?? [], inTerminal: model.macTerminalAgents)
        var tokens: [Token] = here.compactMap { agent in
            var t = token(agent, preset: model.preset(of: agent, on: .mac, among: Preset.builtIns)?.character)
            if agent.isInTerminal {
                t.inTerminal = true
                return t
            }
            if run?.direction == .toWindows {
                switch run?.states[agent.id] {
                case .arrived: return nil
                case .crossing: (t.style, t.caption) = (.leaving, Words.Card.crossing)
                case .returning: (t.style, t.caption) = (.leaving, Words.Card.returning)
                default: break
                }
            }
            return t
        }
        guard run?.direction == .toMac else { return tokens }
        for agent in run?.arrived ?? [] where !tokens.contains(where: { !$0.inTerminal && $0.name == agent.name && $0.caption == agent.agent.project }) {
            var t = token(agent.agent)
            t.id = "arrived:\(agent.id)"
            tokens.append(t)
        }
        if let arriving { tokens.append(arriving) }
        return tokens
    }

    private var arriving: Token? {
        guard let traveller = run?.traveller, run?.states[traveller.id] != .returning else { return nil }
        var t = token(traveller.agent)
        t.id = "arriving:\(traveller.id)"
        t.style = .arriving
        t.caption = Words.Card.arriving
        return t
    }

    var windowsStatus: String {
        switch mode {
        case nil, .unknown: return Words.Card.searching
        case .offline: return Words.Card.silent
        case .game: return Words.Card.isFree
        case .code:
            if kind == .crossing { return run?.direction == .toWindows ? Words.Card.receiving : Words.Card.gettingFree }
            let count = model.windowsAgents.count
            let memory = model.status?.windowsMemory.map { " · " + Words.Card.gbOfMemory(size: Format.gb($0.freeBytes)) } ?? ""
            return (count == 0 ? Words.Card.none : Words.Card.agents(count: count)) + memory
        }
    }

    var windowsEmpty: String {
        switch mode {
        case .game: Words.Card.allParked
        case .offline: Words.Card.silent
        case .code: Words.Card.noneHere
        case nil, .unknown: Words.Card.searching
        }
    }

    var windowsTokens: [Token] {
        var tokens: [Token] = model.windowsPonteAgents.compactMap { agent in
            var t = token(agent.agent)
            guard run?.direction == .toMac else { return t }
            switch run?.states[agent.id] {
            case .arrived: return nil
            case .crossing, .returning:
                t.style = .leaving
                t.caption = run?.states[agent.id] == .returning ? Words.Card.returning : Words.Card.crossing
            default: break
            }
            return t
        }
        guard run?.direction == .toWindows else { return tokens }
        for agent in run?.arrived ?? [] where !tokens.contains(where: { $0.name == agent.name && $0.caption == agent.agent.project }) {
            var t = token(agent.agent)
            t.id = "arrived:\(agent.id)"
            tokens.append(t)
        }
        if run?.isRunning == true, let arriving { tokens.append(arriving) }
        return tokens
    }

    private func token(_ agent: Agent, preset: AgentRole? = nil) -> Token {
        Token(
            id: agent.id, name: agent.name, role: preset ?? agent.role, caption: agent.project, asleep: agent.isResting,
            alert: agent.needsPerson)
    }
}

struct PlaceCard: View {
    let computer: Computer
    let isHere: Bool
    let status: String
    let tokens: [PonteScene.Token]
    let empty: String
    var awake: ComputerHub.AwakeNote?

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(alignment: .top, spacing: 12) {
                Image(systemName: computer.symbol)
                    .font(.system(size: 30))
                    .foregroundStyle(computer.tint)
                    .frame(width: 44, height: 40)
                VStack(alignment: .leading, spacing: 2) {
                    ViewThatFits(in: .horizontal) {
                        HStack(spacing: 8) { named }
                        VStack(alignment: .leading, spacing: 4) { named }
                    }
                    Text(status).scaledFont(.callout).foregroundStyle(.secondary)
                }
                Spacer(minLength: 0)
            }

            if tokens.isEmpty {
                Text(empty)
                    .scaledFont(.callout)
                    .foregroundStyle(.tertiary)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 86, maximum: 110), spacing: 10, alignment: .top)], alignment: .leading, spacing: 14) {
                    ForEach(tokens) { token in
                        AgentToken(token: token)
                    }
                }
            }
            if let awake { AwakeLine(note: awake) }
            if !tokens.isEmpty { Spacer(minLength: 0) }
        }
        .padding(18)
        .frame(maxWidth: .infinity, minHeight: 312, alignment: .topLeading)
        .cardGlass(in: .rect(cornerRadius: 18))
        .accessibilityElement(children: .contain)
        .accessibilityLabel("\(computer.name), \(status)")
    }

    @ViewBuilder private var named: some View {
        Text(computer.name).scaledFont(.title2) { $0.bold() }.fixedSize()
        if isHere {
            Label(Words.Card.youAreHere, systemImage: "mappin")
                .scaledFont(.caption) { $0.bold() }
                .fixedSize()
                .padding(.horizontal, 8)
                .padding(.vertical, 2)
                .foregroundStyle(.liveText)
                .background(.live.opacity(0.14), in: .capsule)
        } else {
            Text(Words.Card.otherComputer).scaledFont(.caption).foregroundStyle(.secondary).fixedSize()
        }
    }
}

struct AwakeLine: View {
    let note: ComputerHub.AwakeNote
    @State private var isOpen = false

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Button {
                isOpen.toggle()
            } label: {
                HStack(spacing: 4) {
                    Text(note.line)
                    Image(systemName: isOpen ? "chevron.up" : "chevron.down").accessibilityHidden(true)
                }
            }
            .buttonStyle(.plain)
            .help(note.details)
            if isOpen { Text(note.details) }
        }
        .scaledFont(.caption)
        .foregroundStyle(.secondary)
        .multilineTextAlignment(.leading)
        .fixedSize(horizontal: false, vertical: true)
    }
}

struct AgentToken: View {
    let token: PonteScene.Token

    var body: some View {
        VStack(spacing: 5) {
            AgentAvatar(role: token.role, asleep: token.asleep, alert: token.alert, size: 58)
                .opacity(token.style == .plain ? 1 : 0.45)
                .overlay {
                    if token.style != .plain {
                        RoundedRectangle(cornerRadius: 58 * 0.25)
                            .strokeBorder(style: StrokeStyle(lineWidth: 1.5, dash: [5, 4]))
                            .foregroundStyle(.secondary)
                    }
                }
            Text(token.name).scaledFont(.callout) { $0.bold() }.lineLimit(1).truncationMode(.middle).help(token.name)
            Text(token.caption)
                .scaledFont(.caption)
                .foregroundStyle(.secondary)
                .lineLimit(2)
                .multilineTextAlignment(.center)
            if token.inTerminal {
                InTerminalBadge()
            }
        }
        .frame(maxWidth: .infinity)
        .accessibilityElement(children: .combine)
    }
}

struct InTerminalBadge: View {
    var body: some View {
        Label(Words.Card.inTerminal, systemImage: "terminal")
            .scaledFont(.caption2) { $0.bold() }
            .foregroundStyle(.secondary)
            .padding(.horizontal, 7)
            .padding(.vertical, 2)
            .background(.secondary.opacity(0.14), in: .capsule)
            .fixedSize()
            .help(Words.Card.staysHere)
    }
}

struct BridgeColumn: View {
    @Environment(AppModel.self) private var model
    let scene: PonteScene
    let plan: CrossingPlan
    var top = 54.0
    var isAway = false
    @State private var confirmFree: ModeTarget?
    @State private var details = false
    @State private var sharesFolder = false

    static func shown(_ kind: PonteScene.Kind, isAway: Bool) -> PonteScene.Kind { isAway && kind != .looking ? .offline : kind }

    var body: some View {
        VStack(spacing: 12) {
            switch Self.shown(scene.kind, isAway: isAway) {
            case .looking:
                ProgressView().controlSize(.small)
            case .onWindows:
                bring
            case .crossing:
                if let run = model.crossing { crossing(run) }
            case .onMac:
                onMac
            case .offline:
                Button {
                    Task {
                        await model.refresh()
                        await model.refreshPonte(force: true)
                    }
                } label: {
                    Label(Words.Buttons.again, systemImage: "arrow.clockwise").frame(maxWidth: .infinity)
                }
                .buttonStyle(.glassProminent)
                .controlSize(.extraLarge)
                .disabled(model.isRefreshing)
                note(
                    isAway
                        ? Words.Moving.homeComesBack
                        : Words.Moving.cannotBring
                )
            case .nobody:
                freeButton(prominent: true)
            case .free:
                wakeButton
            case .alone:
                EmptyView()
            }
            if let run = model.crossing, !run.isRunning {
                outcome(run)
            }
        }
        .frame(maxWidth: .infinity)
        .padding(.top, top)
        .disabled(!model.busy.canSwitchMode)
        .confirmationDialog(
            Words.Pausing.ask,
            isPresented: Binding(
                get: { confirmFree != nil }, set: { if !$0 { confirmFree = nil } }), presenting: confirmFree
        ) { target in
            Button(target == .game(now: true) ? Words.Pausing.now : Words.Pausing.all, role: .destructive) {
                model.switchMode(to: target)
            }
            Button(Words.Buttons.cancel, role: .cancel) {}
                .keyboardShortcut(.defaultAction)
        } message: { target in
            Text(freeMessage(target))
        }
    }

    @ViewBuilder private var bring: some View {
        if let ask = model.bringAsk {
            asking(ask)
        } else if let title = plan.buttonTitle {
            Button {
                model.bringHere()
            } label: {
                Label(title, systemImage: "arrow.left").frame(maxWidth: .infinity)
            }
            .buttonStyle(.glassProminent)
            .tint(Tone.live)
            .controlSize(.extraLarge)
            .disabled(model.liveRefusal != nil || !model.busy.canCross)
            .help(Words.Moving.bringHelp)
            if let refusal = model.liveRefusal {
                switchedOff(refusal)
            } else if let line = model.busy.eloLine {
                eloWorking(line)
            }
        } else if let blocked = plan.blocked {
            Label(blocked, systemImage: "bolt.slash")
                .scaledFont(.callout) { $0.bold() }
                .foregroundStyle(.decideText)
                .multilineTextAlignment(.center)
                .warningPlate()
        }
        if let notice = model.bringNotice, model.bringAsk == nil {
            Label(notice, systemImage: "touchid")
                .scaledFont(.callout) { $0.bold() }
                .foregroundStyle(.decideText)
                .multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
                .warningPlate()
        }
        ForEach(plan.stayLines(), id: \.self) { line in
            note(line)
        }
        if let files = plan.filesLine, model.bringAsk == nil { note(files) }
        if model.bringAsk == nil { shares(model.sharingOnWindows) }
        if plan.buttonTitle != nil, model.bringAsk == nil {
            note(CrossingPlan.timeLine(plan.coming.count) + " " + Words.Moving.nothingLost)
        }
        freeButton(prominent: false)
    }

    private func asking(_ ask: BringConsent) -> some View {
        VStack(spacing: 10) {
            Label(ask.title, systemImage: "touchid")
                .scaledFont(.headline)
                .symbolRenderingMode(.multicolor)
            Text(ask.lead).scaledFont(.callout).foregroundStyle(.secondary)
            VStack(alignment: .leading, spacing: 6) {
                ForEach(ask.agents) { agent in
                    HStack(spacing: 8) {
                        AgentAvatar(role: agent.role, asleep: agent.agent.isResting, alert: agent.agent.needsPerson, size: 26)
                        Text(agent.name).scaledFont(.callout) { $0.bold() }
                        Spacer(minLength: 0)
                    }
                }
            }
            ForEach(ask.warnings, id: \.self) { note($0) }
            note(ask.footnote)
        }
        .padding(14)
        .frame(maxWidth: .infinity)
        .toneGlass(.live, 0.12, in: .rect(cornerRadius: 14))
    }

    @ViewBuilder private func crossing(_ run: CrossingRun) -> some View {
        if let traveller = run.traveller {
            let returning = run.states[traveller.id] == .returning
            AgentAvatar(role: traveller.role, asleep: traveller.agent.isResting, alert: traveller.agent.needsPerson, size: 58)
            Text(traveller.name).scaledFont(.callout) { $0.bold() }
            if case .crossing(let step)? = run.states[traveller.id] {
                Text(step + "…").scaledFont(.caption).foregroundStyle(.secondary).multilineTextAlignment(.center)
            } else if returning {
                Text(Words.Moving.goingBack(computer: Words.place(run.origin))).scaledFont(.caption).foregroundStyle(.secondary)
            }
        }
        ProgressView(value: Double(run.arrived.count), total: Double(max(1, run.agents.count)))
            .tint(Tone.live)
        Text(Words.Moving.arrivedOf(count: run.arrived.count, total: String(run.agents.count)))
            .scaledFont(.callout) { $0.bold() }
            .monospacedDigit()
        Button(Words.Buttons.cancel) { model.cancelCrossing() }
            .buttonStyle(.glass)
            .controlSize(.large)
            .disabled(run.cancelling)
        note(Words.Moving.ifCanceled(computer: Words.place(run.destination)))
        Button(details ? Words.Moving.hideDetails : Words.Moving.showDetails) { details.toggle() }
            .buttonStyle(.link)
            .scaledFont(.caption)
        if details {
            VStack(alignment: .leading, spacing: 4) {
                ForEach(run.agents) { agent in
                    HStack(spacing: 6) {
                        Text(agent.name).bold()
                        Text(Self.words(run.states[agent.id], origin: run.origin)).foregroundStyle(.secondary)
                        Spacer(minLength: 0)
                    }
                    .scaledFont(.caption)
                }
            }
        }
    }

    @ViewBuilder private func outcome(_ run: CrossingRun) -> some View {
        let arrived = run.arrived.count
        VStack(spacing: 8) {
            if let together = run.together {
                Label(
                    run.cancelling ? Words.Moving.canceled(title: together.title) : together.title,
                    systemImage: run.cancelling ? "arrow.uturn.backward.circle" : "exclamationmark.triangle.fill"
                )
                .symbolRenderingMode(.multicolor)
                .scaledFont(.callout) { $0.bold() }
                ForEach(together.lines, id: \.self) { line in
                    Text(line).scaledFont(.caption).foregroundStyle(.secondary).multilineTextAlignment(.center)
                }
                if run.direction == .toMac { note(Words.Moving.windowsNotFreed) }
            } else {
                Label(
                    Words.Moving.arrivedAt(count: arrived, computer: Words.place(run.destination)), systemImage: "checkmark.circle.fill"
                )
                .symbolRenderingMode(.multicolor)
                .scaledFont(.callout) { $0.bold() }
                if run.freedWindows { note(Words.Moving.freeingWindows) }
            }
            Button(Words.Buttons.ok) { model.dismissCrossing() }
                .buttonStyle(.glass)
                .controlSize(.small)
        }
        .padding(12)
        .frame(maxWidth: .infinity)
        .toneGlass(run.together == nil ? .live : .decide, 0.12, in: .rect(cornerRadius: 14))
    }

    static func words(_ state: AgentCrossing?, origin: String) -> String {
        switch state {
        case .waiting, nil: Words.Moving.queued
        case .crossing(let step): step.lowercased() + "…"
        case .returning: Words.Moving.goesBack(computer: Words.place(origin))
        case .arrived: Words.Moving.arrived
        case .returned: Words.Moving.didNotArrive
        case .stayed: Words.Moving.didNotLeave(computer: Words.place(origin))
        }
    }

    @ViewBuilder private var onMac: some View {
        let came = model.migrated
        let sharing = model.sharingOnMac
        Button {
            if sharing.isEmpty { model.sendToWindows() } else { sharesFolder = true }
        } label: {
            Label(
                came.count == 1 ? Words.Moving.toWindows(agent: came[0].agent.name) : Words.Moving.manyToWindows(total: String(came.count)),
                systemImage: "arrow.right"
            )
            .labelStyle(.titleAndIcon)
            .frame(maxWidth: .infinity)
        }
        .buttonStyle(.glassProminent)
        .tint(Tone.live)
        .controlSize(.extraLarge)
        .disabled(model.liveRefusal != nil || !model.busy.canCross || came.isEmpty)
        .help(Words.Moving.sendHelp)
        .confirmationDialog(SameFolder.title, isPresented: $sharesFolder) {
            Button(SameFolder.goAnyway) { model.sendToWindows() }
            Button(Words.Buttons.cancel, role: .cancel) {}
                .keyboardShortcut(.defaultAction)
        } message: {
            Text(sharing.joined(separator: "\n\n"))
        }
        .task {
            guard model.isDemo, CommandLine.arguments.contains("--demo-send-ask") else { return }
            for _ in 0..<200 where !model.busy.canCross { try? await Task.sleep(for: .milliseconds(150)) }
            sharesFolder = true
        }
        if let refusal = model.liveRefusal {
            switchedOff(refusal)
        } else if let line = model.busy.eloLine {
            eloWorking(line)
        } else {
            note(CrossingPlan.timeLine(came.count) + " " + Words.Moving.picksUp)
        }
        if let files = CrossingPlan.filesLine(came.filter(\.record.agent.filesStay).map(\.agent.name), on: "Mac", comes: false) {
            note(files)
        }
        if let line = MacCard.stayLine(model.macTerminalAgents.map(\.name)) {
            note(line)
        }
        shares(sharing)
        if !came.isEmpty, let warning = model.macPlace?.state.lidWarning {
            Label(warning, systemImage: "laptopcomputer")
                .scaledFont(.caption)
                .foregroundStyle(.decideText)
                .fixedSize(horizontal: false, vertical: true)
                .warningPlate()
        }
        if model.mode == .game { wakeButton.controlSize(.small) } else { freeButton(prominent: false) }
    }

    private func shares(_ lines: [String]) -> some View {
        ForEach(lines, id: \.self) { line in
            Label(line, systemImage: "person.2")
                .scaledFont(.caption)
                .foregroundStyle(.decideText)
                .fixedSize(horizontal: false, vertical: true)
                .warningPlate()
        }
    }

    private func switchedOff(_ refusal: String) -> some View {
        Label(Words.Moving.switchedOff(why: refusal), systemImage: "lock")
            .scaledFont(.caption)
            .foregroundStyle(.decideText)
            .multilineTextAlignment(.center)
            .fixedSize(horizontal: false, vertical: true)
            .warningPlate()
    }

    private func eloWorking(_ line: String) -> some View {
        Label(line, systemImage: "arrow.triangle.2.circlepath")
            .scaledFont(.caption)
            .foregroundStyle(.secondary)
            .multilineTextAlignment(.center)
            .fixedSize(horizontal: false, vertical: true)
    }

    private func freeButton(prominent: Bool) -> some View {
        Menu {
            Button(Words.Pausing.safely) { confirmFree = .game(now: false) }
            Button(Words.Pausing.midway) { confirmFree = .game(now: true) }
        } label: {
            Label(prominent ? Words.Pausing.all : Words.Pausing.only, systemImage: "pause.circle")
        }
        .menuStyle(.button)
        .buttonStyle(.glass)
        .controlSize(prominent ? .large : .small)
        .fixedSize()
        .help(Words.Pausing.help)
    }

    private var wakeButton: some View {
        Button {
            model.switchMode(to: .code)
        } label: {
            Label(Words.Pausing.resume, systemImage: "power").frame(maxWidth: .infinity)
        }
        .buttonStyle(.glassProminent)
        .tint(Tone.live)
        .controlSize(.large)
        .help(Words.Pausing.resumeHelp)
    }

    private func freeMessage(_ target: ModeTarget) -> String {
        let n = model.windowsAgents.count
        if n == 0 { return Words.Pausing.nobody }
        return target == .game(now: true)
            ? Words.Pausing.stopsNow(count: n)
            : Words.Pausing.waitsFirst(count: n, minutes: String(BridgeConfig().turnWaitMinutes))
    }

    private func note(_ text: String) -> some View {
        Text(text)
            .scaledFont(.caption)
            .foregroundStyle(.secondary)
            .multilineTextAlignment(.center)
            .fixedSize(horizontal: false, vertical: true)
    }
}

struct ModeButtons: View {
    @Environment(AppModel.self) private var model
    @Binding var confirmGame: ModeTarget?
    var compact = false

    var body: some View {
        HStack(spacing: 10) {
            switch model.mode {
            case .code:
                Button {
                    confirmGame = .game(now: false)
                } label: {
                    Label(Words.Pausing.all, systemImage: "pause.circle.fill").frame(maxWidth: .infinity)
                }
                .buttonStyle(.glassProminent)
                .tint(Tone.alert)
                Button {
                    confirmGame = .game(now: true)
                } label: {
                    Label(Words.Pausing.short, systemImage: "bolt.fill").frame(maxWidth: .infinity)
                }
                .buttonStyle(.glass)
                .help(Words.Pausing.nowHelp)
            case .game:
                Button {
                    model.switchMode(to: .code)
                } label: {
                    Label(Words.Pausing.resume, systemImage: "power").frame(maxWidth: .infinity)
                }
                .buttonStyle(.glassProminent)
                .tint(Tone.live)
            case .offline, .unknown, nil:
                Text(model.mode == .offline ? Words.Card.turnOnWindows : Words.Card.waitingWindows)
                    .scaledFont(.callout)
                    .foregroundStyle(.secondary)
            }
        }
        .controlSize(compact ? .regular : .large)
        .disabled(!model.busy.canSwitchMode)
    }
}

struct StuckCrossingCard: View {
    @Environment(AppModel.self) private var model
    let stuck: StuckCrossing
    @State private var confirm = false

    private var note: String { StuckCrossing.leaveNote(leftovers: model.service.leftoversFolder) }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Label(stuck.title, systemImage: "exclamationmark.triangle.fill")
                .symbolRenderingMode(.multicolor)
                .scaledFont(.headline)
            Text(stuck.reached).scaledFont(.callout).foregroundStyle(.secondary)
            ForEach(stuck.problems, id: \.self) { problem in
                Text(problem).scaledFont(.callout).fixedSize(horizontal: false, vertical: true)
            }
            Text(note)
                .scaledFont(.caption)
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
            HStack {
                Spacer(minLength: 0)
                if model.leavingStuck == stuck.id { ProgressView().controlSize(.small) }
                Button {
                    confirm = true
                } label: {
                    Label(Words.Moving.backToWindows, systemImage: "arrow.uturn.backward")
                }
                .buttonStyle(.glass)
                .disabled(model.leavingStuck != nil)
            }
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .toneGlass(.decide, 0.18, in: .rect(cornerRadius: 14))
        .confirmationDialog(Words.Moving.askBack(agent: stuck.record.agent.handle), isPresented: $confirm) {
            Button(Words.Moving.backToWindows) { model.leaveOnWindows(stuck) }
            Button(Words.Buttons.cancel, role: .cancel) {}
                .keyboardShortcut(.defaultAction)
        } message: {
            Text(note)
        }
    }
}

struct ProblemsBox: View {
    let problems: [String]

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            ForEach(problems, id: \.self) { p in
                Label(p, systemImage: "exclamationmark.triangle.fill")
                    .symbolRenderingMode(.multicolor)
            }
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .toneGlass(.decide, 0.25, in: .rect(cornerRadius: 14))
    }
}
