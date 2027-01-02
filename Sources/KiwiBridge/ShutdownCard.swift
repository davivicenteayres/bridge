import BridgeCore
import SwiftUI

struct ParkRunState: Equatable {
    enum Kind: Equatable {
        case park
        case resume
    }

    enum RowState: Equatable {
        case waiting
        case working
        case parked
        case parkedButMayWake
        case resumed
        case resumedButNeeds(String)
        case problem(String)
    }

    struct Row: Equatable, Identifiable {
        var id: String
        var tab: String
        var project: String
        var state: RowState
    }

    let kind: Kind
    var leftOpen = 0
    var rows: [Row] = []
    var finished = false
    var question: StillWorking?
    var opened: [String] = []

    var isRunning: Bool { !finished }

    mutating func apply(_ event: ParkEvent) {
        switch event {
        case .found(let agents):
            rows = agents.map { Row(id: $0.block, tab: $0.sessionName ?? Words.Parking.agent, project: $0.project, state: .working) }
        case .waiting(let a): set(a.block, .waiting)
        case .turnEnded(let a), .stopping(let a): set(a.block, .working)
        case .stillWorking(let who): question = who
        case .openedMeanwhile(let names): opened = names
        case .done(let a, .parked): set(a.block, .parked)
        case .done(let a, .parkedButMayWake): set(a.block, .parkedButMayWake)
        case .done(let a, .leftRunning(let why)): set(a.block, .problem(why))
        }
    }

    mutating func finish() { finished = true }

    mutating func finishResume(_ back: MacReturn) {
        for i in rows.indices {
            let id = rows[i].id
            rows[i].state = back.failures[id].map(RowState.problem) ?? back.needs[id].map(RowState.resumedButNeeds) ?? .resumed
        }
        finished = true
    }

    private mutating func set(_ id: String, _ state: RowState) {
        if let i = rows.firstIndex(where: { $0.id == id }) { rows[i].state = state }
    }

    var note: String? { kind == .resume || !finished ? nil : MacParker.leftOpenNote(leftOpen) }

    var summary: String {
        let done = rows.filter(\.isDone).count
        let left = rows.filter { if case .problem = $0.state { true } else { false } }.count
        switch kind {
        case .park:
            if !finished { return Words.Parking.parkingMac }
            if let question { return question.words(on: .mac) }
            if rows.isEmpty { return Words.Parking.nobodyOnMac }
            return left == 0
                ? Words.Parking.parkedMac(count: done) + "."
                : Words.Parking.someParked(done: String(done), total: String(rows.count), left: Words.Parking.left(count: left))
        case .resume:
            if !finished { return Words.Parking.resumingMac }
            return left == 0
                ? Words.Parking.backOnMac(count: done)
                : Words.Parking.someBack(done: String(done), total: String(rows.count), left: String(left))
        }
    }
}

enum PausesHere: Equatable {
    case both, windowsAway, homeClosed, alone(hasOthers: Bool)

    static func of(isAlone: Bool, hasOthers: Bool, isHomeClosed: Bool, isAway: Bool) -> PausesHere {
        if isHomeClosed { return .homeClosed }
        if isAlone { return .alone(hasOthers: hasOthers) }
        return isAway ? .windowsAway : .both
    }

    var isOnlyMac: Bool { self == .windowsAway || self == .homeClosed }
    var button: String { isOnlyMac ? Words.Parking.onlyMac : Words.Parking.all }
    var ask: String { isOnlyMac ? Words.Parking.askOnlyMac : Words.Parking.askAll }

    var line: String? {
        switch self {
        case .both: nil
        case .windowsAway: Words.Parking.onlyMacAway
        case .homeClosed: Words.Parking.onlyMacKeeps
        case .alone(let hasOthers): hasOthers ? "\(Words.Parking.how) \(Words.Parking.othersGoOn)" : Words.Parking.how
        }
    }

    var whoGoesOn: String? {
        switch self {
        case .both, .alone(hasOthers: false): nil
        case .windowsAway: Words.Parking.windowsAway
        case .homeClosed: Words.Parking.windowsGoesOn
        case .alone(hasOthers: true): Words.Parking.othersGoOn
        }
    }
}

private struct Weight: ViewModifier {
    let isQuiet: Bool

    func body(content: Content) -> some View {
        if isQuiet { content.buttonStyle(.glass) } else { content.buttonStyle(.filled(.alert)) }
    }
}

struct ShutdownCard: View {
    var pauses = PausesHere.both
    @Environment(AppModel.self) private var model
    @State private var confirming = false
    @State private var asked = PausesHere.both

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .firstTextBaseline) {
                VStack(alignment: .leading, spacing: 4) {
                    Text(Words.Parking.endOfDay).scaledFont(.caption) { $0.weight(.semibold) }.foregroundStyle(.secondary)
                    Text(headline).scaledFont(.title3) { $0.bold() }
                    Text(detail).scaledFont(.callout).foregroundStyle(.secondary)
                }
                Spacer()
                if canResume {
                    Button {
                        model.resumeAll()
                    } label: {
                        Label(Words.Parking.resume, systemImage: "play.fill")
                    }
                    .buttonStyle(.filled(.live))
                }
                Button {
                    (asked, confirming) = (pauses, true)
                } label: {
                    Label(pauses.button, systemImage: "moon.zzz.fill")
                }
                .modifier(Weight(isQuiet: pauses == .alone(hasOthers: false)))
                .disabled(running == 0)
            }
            .controlSize(.large)
            .disabled(!model.busy.canPark)

            if let problem = model.parkedProblem {
                Label(problem, systemImage: "exclamationmark.triangle.fill").foregroundStyle(.decideText)
            }
            if let run = model.parkRun {
                ParkRunPanel(run: run)
            }
        }
        .padding(18)
        .frame(maxWidth: .infinity, alignment: .leading)
        .cardGlass(in: .rect(cornerRadius: 20))
        .confirmationDialog(asked.ask, isPresented: $confirming) {
            Button(asked.button, role: .destructive) { model.shutdownAll(.wait, onlyMac: asked != .both) }
            Button(Words.Parking.now, role: .destructive) { model.shutdownAll(.now, onlyMac: asked != .both) }
            Button(Words.Buttons.cancel, role: .cancel) {}
                .keyboardShortcut(.defaultAction)
        } message: {
            Text(confirmMessage)
        }
    }

    private var macAgents: [Agent] { model.macAgents?.agents ?? [] }
    private var macCount: Int { macAgents.count }
    private var windowsCount: Int { model.windowsAgents.count }
    private var running: Int { pauses == .both ? macCount + windowsCount : macCount }
    private var canResume: Bool { !model.parked.isEmpty || model.mode == .game }

    private var headline: String {
        if !model.parked.isEmpty { return Words.Parking.parkedMac(count: model.parked.count) }
        let count = running == 0 ? Words.Parking.nobody : Words.Parking.running(count: running)
        return pauses.isOnlyMac ? Words.Parking.runningOnMac(running: count) : count
    }

    private var detail: String {
        let open = model.macTerminalAgents.count
        let terminal = open == 0 ? "" : " " + Words.Parking.openStay(count: open)
        if let line = pauses.line { return pauses.isOnlyMac ? line : line + terminal }
        let windows =
            switch model.mode {
            case .code: "Windows: \(windowsCount)"
            case .game: Words.Parking.windowsFree
            default: Words.Parking.windowsSilent
            }
        return "Mac: \(macCount) · \(windows). \(Words.Parking.how)\(terminal)"
    }

    private var confirmMessage: String {
        func names(_ agents: [Agent]) -> String {
            agents.map { $0.sessionName ?? $0.project }.joined(separator: ", ")
        }
        var parts: [String] = []
        if macCount > 0 { parts.append(Words.Parking.onMac(agents: names(macAgents))) }
        if let goesOn = asked.whoGoesOn { parts.append(goesOn) }
        if windowsCount > 0, asked == .both { parts.append(Words.Parking.onWindows(agents: names(model.windowsAgents))) }
        parts.append(Words.Parking.inBackground)
        if !model.macTerminalAgents.isEmpty {
            parts.append(Words.Parking.terminals(agents: names(model.macTerminalAgents)))
        }
        parts.append(Words.Parking.picksUp)
        parts.append(MacParker.turnNote(waitSeconds: Int(MacParker.defaultWaitLimit.components.seconds)))
        return parts.joined(separator: "\n\n")
    }
}

struct StillWorkingButtons: View {
    let wait: () -> Void
    let stop: () -> Void
    let keep: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(StillWorking.cost).scaledFont(.callout).foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 8) { buttons }
                VStack(alignment: .leading, spacing: 8) { buttons }
            }
        }
    }

    @ViewBuilder private var buttons: some View {
        Button(StillWorking.wait, action: wait).buttonStyle(.glassProminent)
        Button(StillWorking.stop, role: .destructive, action: stop).buttonStyle(.glass)
        Button(StillWorking.keep, action: keep).buttonStyle(.glass)
    }
}

struct ParkRunPanel: View {
    @Environment(AppModel.self) private var model
    let run: ParkRunState

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                if run.isRunning { ProgressView().controlSize(.small) }
                Text(run.summary).bold()
                if let note = run.note { Text(note).foregroundStyle(.secondary) }
                Spacer()
                if !run.isRunning, run.question == nil {
                    Button(Words.Buttons.close) { model.parkRun = nil }.buttonStyle(.borderless)
                }
            }
            if let question = run.question, !run.isRunning {
                StillWorkingButtons {
                    model.shutdownAll(.wait, onlyMac: true)
                } stop: {
                    model.shutdownAll(.stopAnyway(knowing: question.sessionIDs), onlyMac: true)
                } keep: {
                    model.parkRun = nil
                }
                .disabled(!model.busy.canPark)
            }
            if let opened = MacParker.openedNote(run.opened) {
                Label(opened, systemImage: "exclamationmark.triangle.fill").foregroundStyle(.decideText)
                    .fixedSize(horizontal: false, vertical: true)
            }
            ForEach(run.rows) { row in
                HStack(alignment: .firstTextBaseline, spacing: 10) {
                    icon(row.state).frame(width: 18)
                    Text(row.tab).bold().frame(width: 70, alignment: .leading)
                    Text(row.project).scaledFont(.callout) { $0.monospaced() }.foregroundStyle(.secondary).frame(width: 150, alignment: .leading)
                    Text(label(row.state)).scaledFont(.callout).foregroundStyle(row.needsThePerson ? AnyShapeStyle(.decideText) : AnyShapeStyle(.secondary))
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
        }
        .padding(.top, 4)
    }

    @ViewBuilder private func icon(_ state: ParkRunState.RowState) -> some View {
        switch state {
        case .waiting: Image(systemName: "hourglass").foregroundStyle(.yellow)
        case .working: ProgressView().controlSize(.mini)
        case .parked, .parkedButMayWake: Image(systemName: "parkingsign.circle.fill").foregroundStyle(.blue)
        case .resumed: Image(systemName: "checkmark.circle.fill").foregroundStyle(.live)
        case .resumedButNeeds: Image(systemName: "questionmark.circle.fill").foregroundStyle(.decide)
        case .problem: Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(.decide)
        }
    }

    private func label(_ state: ParkRunState.RowState) -> String {
        switch state {
        case .waiting: Words.Parking.finishing
        case .working: run.kind == .resume ? Words.Parking.returning : Words.Parking.stopping
        case .parked: Words.Parking.parked
        case .parkedButMayWake: Words.Parking.mayWake
        case .resumed: Words.Parking.isBack
        case .resumedButNeeds(let needed): needed
        case .problem(let why): why
        }
    }
}

private extension ParkRunState.Row {
    var needsThePerson: Bool {
        switch state {
        case .problem, .resumedButNeeds: true
        case .waiting, .working, .parked, .parkedButMayWake, .resumed: false
        }
    }

    var isDone: Bool {
        switch state {
        case .parked, .parkedButMayWake, .resumed, .resumedButNeeds: true
        case .waiting, .working, .problem: false
        }
    }
}
