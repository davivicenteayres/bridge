import BridgeCore
import ServiceManagement
import SwiftUI

struct PanelAsks: PreferenceKey {
    static let defaultValue = false
    static func reduce(value: inout Bool, nextValue: () -> Bool) { value = value || nextValue() }
}

struct HostPanel: View {
    @Environment(\.textScale) private var scale
    let computer: HostComputer
    let model: HostModel
    let mine: [BackgroundSession]
    let presetsHere: [Preset]
    let projectsHere: [String]
    var demoForm: String?
    var forget: (() -> Void)?
    var entered: String?
    var home = HomeFarewell.nothing
    var asksToForget = false
    var cut: String?
    var leaves: [String] = []
    var opensUse = false
    var seeHere: (() -> Void)?
    @State private var form: HostForm?
    @State private var isForgetting = false

    private var stopped: HostStopped? { cut == nil ? computer.stopped : nil }

    private var list: HostAgentList? { cut == nil && stopped == nil ? model.lists[computer.machine] : nil }

    private var problem: String? { cut ?? stopped?.line(computer.called) ?? model.lookProblems[computer.machine] }

    var isOld: Bool { list != nil && (problem != nil || model.paths[computer.machine]?.how == .noAnswer) }

    var warning: String? { isOld && cut == nil && model.silent.contains(computer.machine) ? nil : problem }

    private var nameWidth: Double { NameColumn.width(of: (list?.agents ?? []).map(\.name), scale: scale) }

    private var movable: [BackgroundSession] { Self.movable(mine) }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            ForEach(model.errands(with: computer.machine), id: \.number) { HostErrandRow(errand: $0, model: model, seeHere: seeHere) }
            VStack(alignment: .leading, spacing: 0) {
                header
                ThemeLine()
                if let warning {
                    HStack(spacing: 12) {
                        Label {
                            VStack(alignment: .leading, spacing: 6) {
                                if stopped == nil { WithCommand(warning) } else { Text(warning) }
                                if let next = stopped?.next { HostCommand.marked(next).foregroundStyle(.primary).textSelection(.enabled) }
                            }
                            .fixedSize(horizontal: false, vertical: true)
                        } icon: {
                            Image(systemName: "exclamationmark.triangle.fill")
                        }
                        .foregroundStyle(.decideText)
                        Spacer(minLength: 0)
                        if stopped == nil { CopyCommand(warning) }
                        if cut == nil, stopped?.triesAgain != false, !isOld { again }
                    }
                    .padding(16)
                    if list != nil { ThemeLine() }
                }
                if let noPresets {
                    HStack(spacing: 12) {
                        WithCommand(noPresets).foregroundStyle(.secondary).textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
                        Spacer(minLength: 0)
                        CopyCommand(noPresets)
                    }
                    .padding(16)
                    ThemeLine()
                }
                if isOld {
                    HStack(spacing: 12) {
                        TimelineView(.periodic(from: .now, by: 20)) { context in
                            Text(Self.old(model.listedAt[computer.machine] ?? .distantPast, now: context.date)).foregroundStyle(.secondary)
                        }
                        Spacer(minLength: 0)
                        again
                    }
                    .padding(16)
                    ThemeLine()
                }
                if let list, !list.agents.isEmpty {
                    ForEach(list.agents, id: \.id) { agent in
                        if agent.id != list.agents.first?.id { ThemeLine() }
                        HostAgentRow(agent: agent, computer: computer, model: model, nameWidth: nameWidth, isOld: isOld) { form = .bring(agent) }
                    }
                } else if list != nil || problem == nil {
                    Text(Self.nobody(isListed: list != nil, answers: problem == nil)).foregroundStyle(.secondary).padding(16)
                }
            }
            .cardGlass(in: .rect(cornerRadius: 18))
            if let used = model.uses[computer.machine] {
                UsedLine(used: used, name: ComputerHub.name(of: computer), opensNow: opensUse).padding(.horizontal, 16)
            }
        }
        .task(id: computer.id) {
            await model.watch(computer) { NSApplication.shared.occlusionState.contains(.visible) }
        }
        .task(id: movable.count + (list == nil ? 0 : 1000)) {
            guard form == nil, let demoForm else { return }
            form = Self.form(named: demoForm, theirs: list?.agents ?? [], mine: movable)
        }
        .onChange(of: computer.id) { form = nil }
        .transformPreference(PanelAsks.self) { [form, isForgetting] in $0 = $0 || form != nil || isForgetting }
        .task { if asksToForget { isForgetting = true } }
        .sheet(isPresented: $isForgetting) {
            ForgetSheet(name: ComputerHub.name(of: computer), entered: entered, home: home, leaves: leaves, forget: forget ?? {})
        }
        .sheet(item: $form) { form in
            HostFormSheet(
                form: form, computer: computer, model: model, presets: presets(for: form), projects: projects(for: form),
                chosen: demoForm == "send" ? "builder" : nil)
        }
    }

    @ViewBuilder private var again: some View {
        if model.looking.contains(computer.machine) { ProgressView().controlSize(.small) }
        GrowingButton(Words.Buttons.again) { model.look(at: computer) }
            .buttonStyle(.glass)
            .disabled(model.looking.contains(computer.machine))
    }

    static func old(_ last: Date, now: Date) -> String {
        let minutes = Int((now.timeIntervalSince(last) / 60).rounded(.down))
        return switch minutes {
        case ..<1: Words.Panel.oldLess
        case ..<60: Words.Panel.oldMinutes(count: minutes)
        case ..<1440: Words.Panel.oldHours(count: minutes / 60)
        default: Words.Panel.oldDays(count: minutes / 1440)
        }
    }

    static func nobody(isListed: Bool, answers: Bool) -> String {
        guard isListed else { return Words.Panel.looking }
        return answers ? Words.Panel.onAndEmpty : Words.Panel.empty
    }

    static func form(named name: String, theirs: [HostAgentList.Agent], mine: [BackgroundSession]) -> HostForm? {
        switch name {
        case "open" where !theirs.isEmpty: .open
        case "bring": theirs.first.map(HostForm.bring)
        case "send" where !theirs.isEmpty: mine.first.map(HostForm.send)
        default: nil
        }
    }

    static func movable(_ mine: [BackgroundSession]) -> [BackgroundSession] {
        mine.filter { $0.kind == .background && $0.isAlive && $0.sessionID != nil }
    }

    var canOpen: Bool { !model.withoutClaude.contains(computer.machine) && list?.openPresets.isEmpty == false }

    var noPresets: String? {
        guard let list else { return nil }
        if list.presets.count > list.openPresets.count { return model.phrases.updateForPresets(computer.called) }
        return list.presets.isEmpty ? model.phrases.noPresets(on: computer.system, computer.called) : nil
    }

    private var header: some View {
        HStack(spacing: 12) {
            Image(systemName: computer.symbol).scaledFont(.title2).foregroundStyle(.secondary).frame(width: 32)
            Text(computer.called).scaledFont(.title3) { $0.bold() }.lineLimit(1)
            if let list, !isOld { Text("· \(Words.Card.agents(count: list.agents.count))").foregroundStyle(.secondary) }
            Spacer(minLength: 0)
            Menu(Words.Panel.send, systemImage: "arrow.right") {
                ForEach(movable, id: \.rowID) { session in
                    Button(session.label) { form = .send(session) }
                }
            }
            .menuStyle(.button)
            .buttonStyle(.glass)
            .fixedSize()
            .disabled(movable.isEmpty || !canOpen)
            .help(noPresets ?? (movable.isEmpty ? Words.Panel.noneToSend : Words.Panel.sendHelp(there: computer.called)))
            Button(Words.Panel.agent, systemImage: "plus") { form = .open }
                .buttonStyle(.glass)
                .disabled(!canOpen)
                .help(noPresets ?? Words.Panel.openHelp(there: computer.called))
            if forget != nil { Button(Words.Forgetting.begin) { isForgetting = true }.buttonStyle(.glass) }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 12)
    }

    func presets(for form: HostForm) -> [HostAgentList.Preset] {
        if case .bring = form {
            presetsHere.map { HostAgentList.Preset(id: $0.id, name: $0.name, skipsPermissions: $0.skipPermissions) }
        } else {
            list?.openPresets ?? []
        }
    }

    private func projects(for form: HostForm) -> [String] {
        if case .bring = form { projectsHere } else { list?.projects ?? [] }
    }
}

struct AlsoInTheAccount: View {
    var entered: String?
    let home: HomeFarewell
    let forget: () -> Void
    var doing: HostModel.Doing?
    var asksToForget = false
    var show: () -> Void = {}
    var isCut = false
    var leaves: [String] = []
    var used: HostUsed?
    @State private var isAsking = false

    var body: some View {
        HStack(spacing: 16) {
            VStack(alignment: .leading, spacing: 4) {
                Text(
                    doing?.line
                        ?? (isCut
                            ? Words.Forgetting.isCut(name: "Windows") : Words.Forgetting.alsoThere(name: "Windows"))
                )
                .fixedSize(horizontal: false, vertical: true)
                if let used { UsedLine(used: used, name: "Windows") }
            }
            Spacer(minLength: 0)
            if doing != nil { Button(Words.Forgetting.show, action: show).buttonStyle(.glass) }
            Button(Words.Forgetting.begin) { isAsking = true }.buttonStyle(.glass)
        }
        .padding(14)
        .cardGlass(in: .rect(cornerRadius: 14))
        .task { if asksToForget { isAsking = true } }
        .sheet(isPresented: $isAsking) { ForgetSheet(name: "Windows", entered: entered, home: home, leaves: leaves, forget: forget) }
    }
}

struct ForgetSheet: View {
    @Environment(AppModel.self) private var app: AppModel?
    @Environment(\.dismiss) private var dismiss
    let name: String
    var entered: String?
    var home = HomeFarewell.nothing
    var leaves: [String] = []
    let forget: () -> Void
    @State var showsDetails = false

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(Words.Forgetting.ask(name: name)).scaledFont(.title2) { $0.bold() }
            if let entered { Text(Words.Forgetting.which(entered: entered)) }
            Text(Words.Forgetting.dropsNow)
            VStack(alignment: .leading, spacing: 6) {
                if let first = home.first { Text("• \(first)") }
                Text("• " + Words.Forgetting.agentsStay)
                Text("• " + Words.Forgetting.othersToo)
                ForEach(leaves, id: \.self) { Text("• \($0)") }
                ForEach(home.lines, id: \.self) { Text("• \($0)") }
            }
            if !home.details.isEmpty {
                DisclosureGroup(Words.Forgetting.details, isExpanded: $showsDetails) {
                    VStack(alignment: .leading, spacing: 6) { ForEach(home.details, id: \.self) { Text("• \($0)") } }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(.top, 6)
                }
            }
            Text(Words.Forgetting.selling(name: name))
                .padding(12)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Tone.decide.opacity(0.15), in: .rect(cornerRadius: 10))
            if let waits = home.waits { Label(waits, systemImage: "hourglass").foregroundStyle(.decideText) }
            HStack(spacing: 8) {
                if home.offersWake {
                    GrowingButton(Words.Panel.resumeFirst) {
                        dismiss()
                        app?.switchMode(to: .code)
                    }
                }
                Spacer(minLength: 0)
                GrowingButton(Words.Buttons.cancel, role: .cancel) { dismiss() }.keyboardShortcut(.cancelAction)
                GrowingButton(Words.Forgetting.forget, role: .destructive) {
                    dismiss()
                    forget()
                }
                .buttonStyle(.filled(.alert))
                .disabled(home.waits != nil)
            }
        }
        .fixedSize(horizontal: false, vertical: true)
        .padding(24)
        .frame(width: 480)
    }
}

struct HostNotices: View {
    let model: HostModel
    @State private var showsAll: Bool

    init(model: HostModel, showsAll: Bool = false) {
        self.model = model
        _showsAll = State(initialValue: showsAll)
    }

    var body: some View {
        ForEach(model.warnings) { warning in
            Label(warning.text, systemImage: "exclamationmark.triangle.fill")
                .foregroundStyle(.decideText)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(14)
                .cardGlass(in: .rect(cornerRadius: 14))
        }
        if model.stuck.count > 1 {
            HostStuckRow(text: model.phrases.many(model.stuck.count), button: showsAll ? Words.Buttons.close : Words.Forgetting.show) { showsAll.toggle() }
        }
        ForEach(showsAll || model.stuck.count == 1 ? model.stuck : [], id: \.crossing) { stuck in
            HostStuckRow(
                text: model.phrases.stuck(stuck, model.shown(stuck)), button: stuck.may.button,
                other: stuck.staysThere.map { _ in (Words.Panel.keepTheirs, { model.staysThere(stuck) }) }
            ) { model.unstick(stuck) }
        }
        ForEach(model.keptAside, id: \.folder) { kept in
            HostStuckRow(text: model.phrases.keptAside(kept), button: Words.Panel.saw) { model.saw(kept) }.textSelection(.enabled)
        }
        if model.unreadable > 0 {
            HostStuckRow(text: model.phrases.unreadable(model.unreadable), button: Words.Panel.setAside) { model.setUnreadableAside() }
        }
        ForEach(model.withoutComputer, id: \.number) { HostErrandRow(errand: $0, model: model) }
    }
}

struct OpensAtLoginQuestion: View {
    static let asked = "askedToOpenAtLogin"
    let host: HostModel
    let opens: OpensWithMac
    @AppStorage(Self.asked) private var wasAsked = false

    static func hasChosen(_ opens: OpensWithMac?) {
        if let opens, opens.mayAsk, opens.state == .on { UserDefaults.standard.set(true, forKey: asked) }
    }

    private var trouble: String? {
        opens.state == .waitsForThePerson ? Words.SettingsMac.openWaits : opens.hasFailed ? Words.SettingsMac.openFailed : nil
    }

    var body: some View {
        let asks = InSight.atLogin(host.computers, isOn: opens.isOn, waits: opens.state == .waitsForThePerson, wasAsked: wasAsked)
        if asks != .nothing {
            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 4) {
                    Text(Words.Panel.opensMac).scaledFont(.headline)
                    Text(Words.Panel.opensMacWhy)
                        .foregroundStyle(.secondary)
                        .fixedSize(horizontal: false, vertical: true)
                    if let trouble { Text(trouble).foregroundStyle(.decideText).fixedSize(horizontal: false, vertical: true) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                GrowingButton(Words.Panel.notNow) {
                    wasAsked = true
                    WaitingNotice.shared.askPermission()
                }
                .buttonStyle(.glass).controlSize(.small)
                if asks == .waitsForTheSystem {
                    GrowingButton(Words.Panel.openSettings) { SMAppService.openSystemSettingsLoginItems() }
                        .buttonStyle(.glassProminent).controlSize(.small)
                } else {
                    GrowingButton(Words.Panel.openWithMac) {
                        opens.set(true)
                        WaitingNotice.shared.askPermission()
                    }
                    .buttonStyle(.glassProminent).controlSize(.small)
                }
            }
            .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in opens.read() }
            .padding(14)
            .cardGlass(in: .rect(cornerRadius: 14))
        }
    }
}

struct HostStuckRow: View {
    let text: String
    let button: String
    var other: (button: String, act: () -> Void)?
    let act: () -> Void

    var body: some View {
        HStack(spacing: 12) {
            Label(text, systemImage: "pause.circle.fill")
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
            VStack(alignment: .trailing, spacing: 8) {
                GrowingButton(button, action: act)
                if let other { GrowingButton(other.button, action: other.act) }
            }
            .buttonStyle(.glass).controlSize(.small)
        }
        .padding(14)
        .cardGlass(in: .rect(cornerRadius: 14))
    }
}

extension HostStuck.May {
    var button: String {
        switch self {
        case .turnOn: Words.Panel.turnOn
        case .turnOnAnyway: Words.Panel.turnOnAnyway
        case .cancel: Words.Panel.cancelMove
        case .takeBack: Words.Panel.takeBack
        case .choose: Words.Panel.keepMine
        }
    }
}

struct HostErrandRow: View {
    @Environment(\.palette) private var palette
    let errand: HostErrand
    let model: HostModel
    var seeHere: (() -> Void)?
    @State private var isReading = false

    private var left: [String] {
        errand.leftOut.map { model.phrases.left($0, errand.shown) { model.name(of: $0) } } ?? []
    }

    var body: some View {
        HStack(spacing: 12) {
            if errand.isOver {
                Image(systemName: errand.isGood ? "checkmark.circle.fill" : "exclamationmark.circle.fill")
                    .foregroundStyle(errand.isGood ? palette[.live] : palette[.decide])
            } else if errand.step.asksToGoOn {
                Image(systemName: "questionmark.circle.fill").foregroundStyle(palette[.decide])
            } else {
                ProgressView().controlSize(.small)
            }
            VStack(alignment: .leading, spacing: 4) {
                WithCommand(model.line(errand)).fixedSize(horizontal: false, vertical: true)
                if case .going(let at, let total) = errand.step, !errand.isOver, total > 0 {
                    ProgressView(value: Double(min(at, total)), total: Double(total))
                }
                if !left.isEmpty {
                    Text(left.joined(separator: " ")).scaledFont(.callout).foregroundStyle(.secondary)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            Spacer(minLength: 0)
            CopyCommand(model.line(errand)).controlSize(.small)
            if errand.isOver {
                if let seeHere, errand.isGood, case .bringHere = errand.request {
                    GrowingButton(Words.Panel.seeHere) {
                        model.dismiss(errand); seeHere()
                    }.buttonStyle(.glassProminent).controlSize(.small)
                }
                if errand.mayTryAgain {
                    GrowingButton(Words.Buttons.again) { model.tryAgain(errand) }.buttonStyle(.glassProminent).controlSize(.small)
                }
                GrowingButton(Words.Buttons.ok) { model.dismiss(errand) }.buttonStyle(.glass).controlSize(.small)
            } else {
                if case .claude(let asked, let since) = errand.step {
                    GrowingButton(model.phrases.code(.see)) { isReading = true }.buttonStyle(.glassProminent).controlSize(.small)
                        .sheet(isPresented: $isReading) {
                            HostOrdersSheet(
                                asked: asked, since: since, from: model.phrases.orders(of: errand.request, errand.shown), phrases: model.phrases,
                                accept: { model.goesOn(errand) }, refuse: { model.cancel(errand) })
                        }
                } else if errand.step.asksToGoOn {
                    GrowingButton(Words.Buttons.goOn) { model.goesOn(errand) }.buttonStyle(.glassProminent).controlSize(.small)
                }
                GrowingButton(Words.Buttons.cancel) { model.cancel(errand) }.buttonStyle(.glass).controlSize(.small)
            }
        }
        .padding(14)
        .cardGlass(in: .rect(cornerRadius: 14))
    }
}

struct HostAgentRow: View {
    @Environment(\.textScale) private var scale
    let agent: HostAgentList.Agent
    let computer: HostComputer
    let model: HostModel
    let nameWidth: Double
    let isOld: Bool
    let bring: () -> Void
    @State private var stopping = false
    @State private var writing = false

    private var shown: HostShown { HostShown(agent: agent.name, there: computer.called) }

    var body: some View {
        HStack(spacing: NameColumn.gap) {
            AgentName(name: shown.agent, width: nameWidth, hint: nil)
            Text(HostShown.clean(agent.project)).scaledFont(.callout) { $0.monospaced() }.foregroundStyle(.secondary).lineLimit(1)
                .frame(maxWidth: .infinity, alignment: .leading)
            if agent.messagesWaiting > 0 {
                Label("\(agent.messagesWaiting)", systemImage: "envelope").scaledFont(.callout).foregroundStyle(.secondary)
                    .help(Words.Panel.waiting)
            }
            if agent.isMoving {
                Text(Words.Panel.moving).scaledFont(.callout).foregroundStyle(.secondary)
            } else {
                SessionStateBadge(shown: agent.shown.asSession)
            }
            if agent.kind == .unknown {
                Text(model.phrases.updateHere).scaledFont(.callout).foregroundStyle(.secondary).help(model.phrases.updateHint)
            } else if agent.inTerminal {
                Text(Words.Panel.inTerminal).scaledFont(.callout).foregroundStyle(.secondary)
                    .help(Words.Panel.onlyThere)
            } else {
                buttons
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 9)
        .opacity(isOld ? 0.85 : 1)
        .transformPreference(PanelAsks.self) { [stopping, writing] in $0 = $0 || stopping || writing }
    }

    private var buttons: some View {
        HStack(spacing: 8) {
            Button(Words.Panel.bring(agent: shown.agent), systemImage: "arrow.left", action: bring)
                .labelStyle(.iconOnly)
                .help(Words.Panel.bring(agent: shown.agent))
            Button(Words.Panel.write(agent: shown.agent), systemImage: "paperplane") { writing = true }
                .labelStyle(.iconOnly)
                .help(Words.Panel.write(agent: shown.agent))
                .popover(isPresented: $writing, arrowEdge: .bottom) { balloon }
            Button(Words.Panel.stop(agent: shown.agent), systemImage: "stop.circle") { stopping = true }
                .labelStyle(.iconOnly)
                .disabled(!agent.canStop)
                .help(Words.Panel.stop(agent: shown.agent))
                .confirmationDialog(Words.Panel.askStop(agent: shown.agent, there: shown.there), isPresented: $stopping) {
                    Button(Words.Panel.stopGo, role: .destructive) { model.ask(.stop(on: computer.machine, agent: agent.id), shown) }
                    Button(Words.Buttons.cancel, role: .cancel) {}
                } message: {
                    Text(Words.Panel.stopNote)
                }
        }
        .buttonStyle(.glass)
        .controlSize(.small)
        .disabled(isOld || agent.isMoving)
    }

    private var text: String { model.draft(to: agent.id, on: computer.machine) }

    private var draft: Binding<String> {
        Binding {
            text
        } set: {
            model.keepDraft($0, to: agent.id, on: computer.machine)
        }
    }

    private var problem: String? { text.isEmpty ? nil : Elo.messageProblem(text) }

    private var balloon: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(Words.Panel.messageTo(agent: shown.agent)).scaledFont(.headline)
            TextEditor(text: draft).scaledFont(.body).frame(height: 110 * scale).accessibilityLabel(Words.Panel.message)
            if let problem { Text(problem).scaledFont(.callout).foregroundStyle(.decideText).fixedSize(horizontal: false, vertical: true) }
            HStack {
                Spacer(minLength: 0)
                Button(Words.Panel.sendMessage) {
                    model.ask(.say(on: computer.machine, agent: agent.id, text: text), shown)
                    model.keepDraft("", to: agent.id, on: computer.machine)
                    writing = false
                }
                .buttonStyle(.glassProminent)
                .keyboardShortcut(.return, modifiers: .command)
                .disabled(text.isEmpty || problem != nil)
                .help(Words.Panel.sendKeys)
            }
        }
        .padding(16)
        .frame(width: 360 * scale)
    }
}

enum HostForm: Identifiable {
    case open
    case bring(HostAgentList.Agent)
    case send(BackgroundSession)

    var id: String {
        switch self {
        case .open: "open"
        case .bring(let agent): "bring-\(agent.id)"
        case .send(let session): "send-\(session.rowID)"
        }
    }
}

struct HostFormSheet: View {
    @Environment(\.dismiss) private var dismiss
    @Environment(\.textScale) private var scale
    let form: HostForm
    let computer: HostComputer
    let model: HostModel
    let presets: [HostAgentList.Preset]
    let projects: [String]
    var chosen: String?
    @State private var preset = ""
    @State private var chose: HostProject?
    @State private var name = ""
    @State private var message = ""
    @State private var takesCode = true

    private var there: String { HostShown(agent: "", there: computer.called).there }

    private var agent: String {
        switch form {
        case .open: ""
        case .bring(let agent): HostShown(agent: agent.name, there: "").agent
        case .send(let session): HostShown(agent: session.label, there: "").agent
        }
    }

    private var title: String {
        switch form {
        case .open: Words.Panel.openTitle(there: there)
        case .bring: Words.Panel.bring(agent: agent)
        case .send: Words.Panel.sendTitle(agent: agent, there: there)
        }
    }

    private var note: String {
        switch form {
        case .open: Words.Panel.openNote(there: there)
        case .bring: Words.Panel.bringNote(agent: agent, there: there)
        case .send: Words.Panel.sendNote(agent: agent, there: there)
        }
    }

    private var doIt: String {
        switch form {
        case .open: Words.Panel.openGo
        case .bring: Words.Panel.bringGo
        case .send: Words.Panel.sendGo
        }
    }

    private var isComing: Bool { if case .bring = form { true } else { false } }

    private var codeKey: HostCodeKey? {
        switch form {
        case .open: nil
        case .bring(let agent): HostCodeKey(machine: computer.machine, agent: agent.id)
        case .send(let session): session.sessionID.map { HostCodeKey(machine: nil, agent: $0) }
        }
    }

    private var code: HostTree? {
        guard takesCode, folder != .standard, let codeKey, case .seen(let code) = model.codes[codeKey] else { return nil }
        return code.seen
    }

    private var isLooking: Bool {
        takesCode && (folder != .standard || chose == nil) && codeKey.map { model.codes[$0] == .looking } == true
    }

    private var folder: HostProject {
        chose ?? HostProject.first(for: codeKey.flatMap { model.codes[$0] }, named: named, among: projects)
    }

    private var named: String? { if case .bring(let agent) = form { agent.project } else { nil } }

    private var made: String? { HostProject.toMake(codeKey.flatMap { model.codes[$0] }, among: projects) }

    private var kind: HostAgentKind {
        switch form {
        case .open: presets.first { $0.id == preset }?.kind ?? .claude
        case .bring(let agent): agent.kind
        case .send: .claude
        }
    }

    private var landing: HostLanding {
        switch folder {
        case .standard: HostLanding(kind: kind, name: trimmed, preset: preset)
        case .listed(let project): HostLanding(kind: kind, name: trimmed, preset: preset, project: project)
        case .new(let project):
            HostLanding(kind: kind, name: trimmed, preset: preset, project: takesCode ? project : nil, creates: takesCode)
        }
    }

    private var also: [String] {
        let onlyReceives = isComing && !computer.controls
        let through = through
        return switch folder {
        case .new(let project):
            [model.phrases.makes(project, computer.called, isComing: isComing)]
                + (onlyReceives || through != nil ? [model.phrases.code(.noAddress)] : [])
        case .listed where onlyReceives: [model.phrases.apart(computer.called)]
        case .listed: through.map { [model.phrases.apartThrough(model.name(of: $0))] } ?? []
        default: []
        }
    }

    private var through: HostMachine? {
        guard let key = codeKey, case .seen(let code) = model.codes[key] else { return nil }
        return code.through.first { $0 != computer.machine }
    }

    private var isOpening: Bool { if case .open = form { true } else { false } }

    private var problem: String? { message.isEmpty ? nil : Elo.messageProblem(message) }

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            VStack(alignment: .leading, spacing: 4) {
                Text(title).scaledFont(.title2) { $0.bold() }
                Text(note).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
            Form {
                Picker(Words.Panel.preset, selection: $preset) {
                    ForEach(presets, id: \.id) { Text(HostShown.clean($0.name) + ($0.skipsPermissions ? "  ⚡" : "")).tag($0.id) }
                    if preset.isEmpty { Text(Words.Panel.chooseOne).tag("") }
                }
                if presets.first(where: { $0.id == preset })?.skipsPermissions == true {
                    LabeledContent("") {
                        Label(Words.Panel.noConfirm, systemImage: "bolt.fill").scaledFont(.callout).foregroundStyle(.decideText)
                    }
                }
                Picker(Words.Panel.folder, selection: Binding(get: { !takesCode && folder.isNew ? .standard : folder }, set: { chose = $0 })) {
                    Text(Words.Panel.standard).tag(HostProject.standard)
                    if let made, takesCode { Text(model.phrases.newProject(made)).tag(HostProject.new(made)) }
                    ForEach(projects, id: \.self) { Text(HostShown.clean($0)).tag(HostProject.listed($0)) }
                }
                if let codeKey {
                    HostCodeRow(
                        seen: model.codes[codeKey], hasFolder: folder != .standard, isComing: isComing, phrases: model.phrases,
                        also: also, takes: $takesCode)
                }
                TextField(Words.Panel.name, text: $name).textFieldStyle(.roundedBorder)
                if let nameProblem {
                    LabeledContent("") {
                        Text(nameProblem).scaledFont(.caption).foregroundStyle(.decideText).fixedSize(horizontal: false, vertical: true)
                    }
                }
                if isOpening {
                    LabeledContent(Words.Panel.message) {
                        VStack(alignment: .leading, spacing: 4) {
                            TextEditor(text: $message).scaledFont(.callout).frame(height: 84 * scale)
                                .overlay(RoundedRectangle(cornerRadius: 6).stroke(.quaternary))
                                .accessibilityLabel(Words.Panel.firstMessage)
                            Text(problem ?? Words.Panel.optional).scaledFont(.caption)
                                .foregroundStyle(problem == nil ? AnyShapeStyle(.secondary) : AnyShapeStyle(.decideText))
                        }
                    }
                }
            }
            .formStyle(.columns)
            HStack {
                Spacer(minLength: 0)
                Button(Words.Buttons.cancel) { dismiss() }.buttonStyle(.glass).keyboardShortcut(.cancelAction)
                Button(doIt, action: go)
                    .buttonStyle(.glassProminent)
                    .keyboardShortcut(.defaultAction)
                    .disabled(preset.isEmpty || trimmed.isEmpty || nameProblem != nil || problem != nil || isLooking)
            }
        }
        .padding(24)
        .frame(width: 480 * scale)
        .onAppear(perform: fill)
    }

    private var trimmed: String { name.trimmingCharacters(in: .whitespacesAndNewlines) }

    static func firstChoice(of presets: [HostAgentList.Preset]) -> String { presets.count == 1 ? presets[0].id : "" }

    private var nameProblem: String? {
        trimmed.isEmpty ? nil : isOpening ? HostOpening.nameProblem(trimmed) : HostLanding.nameProblem(trimmed)
    }

    private func fill() {
        preset = chosen ?? Self.firstChoice(of: presets)
        switch form {
        case .open: break
        case .bring(let agent): name = agent.name
        case .send(let session): name = session.name ?? ""
        }
        if let codeKey { model.lookAtCode(codeKey, there: computer.called) }
    }

    private func go() {
        let shown = HostShown(agent: trimmed, there: computer.called)
        switch form {
        case .open:
            let opening = HostOpening(kind: kind, preset: preset, project: landing.project, name: trimmed, message: message)
            model.ask(.open(on: computer.machine, opening), shown)
        case .bring(let agent):
            model.ask(.bringHere(from: computer.machine, agent: agent.id, landing, code: code), HostShown(agent: agent.name, there: computer.called))
        case .send(let session):
            guard let id = session.sessionID else { return }
            model.ask(.sendAway(to: computer.machine, agent: id, landing, code: code), HostShown(agent: session.label, there: computer.called))
        }
        dismiss()
    }
}

extension HostErrand {
    var isGood: Bool {
        switch ended {
        case .moved(.arrived(.awake)), .here(.back), .here(.arrived(.awake)), .here(.thePersonTurnedItOn), .here(.neverArrives), .setAside: true
        case .done(.said(let said)): said != .queuedBehindPermission
        case .done(.stopped(let stopped)): !stopped.stillListed
        case .done(.opened(let opened)): !opened.withoutReading && opened.seen == .running
        default: false
        }
    }
}

extension HostAgentList.Shown {
    var asSession: BackgroundSession.Shown {
        switch self {
        case .ready: .ready
        case .working: .working
        case .waiting: .waiting
        case .needsYou: .needsYou
        case .leftWaiting: .leftWaiting
        case .asleep: .asleep
        case .stopped: .stopped
        case .failed: .failed
        case .unknown: .unknown
        }
    }
}

struct HostPanelDemo: View {
    @Environment(AppModel.self) private var model
    @State private var host = HostPhrases.load(Bundle.main.url(forResource: HostPhrases.fileName, withExtension: "json", subdirectory: HostPhrases.folder))
        .map { HostModel(desk: DemoHostDesk(shows: isSilent ? .silent : nil), phrases: $0) }

    static var form: String? {
        let args = CommandLine.arguments
        return args.firstIndex(of: "--demo-computer-form").flatMap { args.dropFirst($0 + 1).first }
    }

    static let isSilent = CommandLine.arguments.contains("--demo-computer-silent")

    static var isWanted: Bool { CommandLine.arguments.contains("--demo-computer") }

    var body: some View {
        if let host, let computer = HostComputer.demo {
            VStack(alignment: .leading, spacing: 20) {
                PageHeader(title: Words.Tabs.ponte, subtitle: Words.Panel.subtitle(name: computer.called))
                HostNotices(model: host)
                HostPanel(
                    computer: computer, model: host, mine: model.sessions(on: .mac)?.sessions ?? [],
                    presetsHere: model.loadPresets().presets, projectsHere: DemoService.story.projectFolders.keys.sorted(), demoForm: Self.form)
            }
            .task { await host.follow() }
            .task {
                guard Self.isSilent else { return }
                while host.lists[computer.machine] == nil, (try? await Task.sleep(for: .milliseconds(50))) != nil {}
                host.look(at: computer)
            }
            .task {
                guard CommandLine.arguments.contains("--demo-computer-moving") else { return }
                host.ask(
                    .bringHere(from: computer.machine, agent: "2", HostLanding(name: "web-server-rev", preset: "reviewer")),
                    HostShown(agent: "web-server-rev", there: computer.called))
            }
        }
    }
}
