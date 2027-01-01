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
            rows = agents.map { Row(id: $0.block, tab: $0.sessionName ?? "agente", project: $0.project, state: .working) }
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

    mutating func finishResume(failures: [String: String]) {
        for i in rows.indices {
            rows[i].state = failures[rows[i].id].map(RowState.problem) ?? .resumed
        }
        finished = true
    }

    private mutating func set(_ id: String, _ state: RowState) {
        if let i = rows.firstIndex(where: { $0.id == id }) { rows[i].state = state }
    }

    var note: String? { kind == .resume || !finished ? nil : MacParker.leftOpenNote(leftOpen) }

    var summary: String {
        let done = rows.filter { [.parked, .parkedButMayWake, .resumed].contains($0.state) }.count
        let left = rows.filter { if case .problem = $0.state { true } else { false } }.count
        switch kind {
        case .park:
            if !finished { return "Estacionando os agentes do Mac…" }
            if let question { return question.words(on: .mac) }
            if rows.isEmpty { return "Nenhum agente rodando no Mac." }
            return left == 0
                ? "\(Format.plural(done, "agente estacionado", "agentes estacionados")) no Mac."
                : "\(done) de \(rows.count) estacionados no Mac; \(Format.plural(left, "ficou ligado", "ficaram ligados"))."
        case .resume:
            if !finished { return "Retomando os agentes do Mac…" }
            return left == 0
                ? "\(Format.plural(done, "agente voltou", "agentes voltaram")) no Mac."
                : "\(done) de \(rows.count) voltaram; \(left) não."
        }
    }
}

struct ShutdownCard: View {
    var isAway = false
    @Environment(AppModel.self) private var model
    @State private var confirming = false
    @State private var asksOnlyMac = false

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .firstTextBaseline) {
                VStack(alignment: .leading, spacing: 4) {
                    Text("FIM DO DIA").scaledFont(.caption) { $0.weight(.semibold) }.foregroundStyle(.secondary)
                    Text(headline).scaledFont(.title3) { $0.bold() }
                    Text(detail).scaledFont(.callout).foregroundStyle(.secondary)
                }
                Spacer()
                if canResume {
                    Button {
                        model.resumeAll()
                    } label: {
                        Label("Retomar", systemImage: "play.fill")
                    }
                    .buttonStyle(.glassProminent)
                    .tint(Tone.live)
                }
                Button {
                    (asksOnlyMac, confirming) = (isAway, true)
                } label: {
                    Label(isAway ? "Desligar só o Mac" : "Desligar tudo", systemImage: "moon.zzz.fill")
                }
                .buttonStyle(.glassProminent)
                .tint(Tone.alert)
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
        .confirmationDialog(asksOnlyMac ? "Desligar só os agentes deste Mac?" : "Desligar todos os agentes?", isPresented: $confirming) {
            Button(asksOnlyMac ? "Desligar só o Mac" : "Desligar tudo", role: .destructive) { model.shutdownAll(.wait, onlyMac: asksOnlyMac) }
            Button("Desligar agora, sem esperar", role: .destructive) { model.shutdownAll(.now, onlyMac: asksOnlyMac) }
            Button("Cancelar", role: .cancel) {}
                .keyboardShortcut(.defaultAction)
        } message: {
            Text(confirmMessage)
        }
    }

    private var macAgents: [Agent] { model.macAgents?.agents ?? [] }
    private var macCount: Int { macAgents.count }
    private var windowsCount: Int { model.windowsAgents.count }
    private var running: Int { isAway ? macCount : macCount + windowsCount }
    private var canResume: Bool { !model.parked.isEmpty || model.mode == .game }

    private var headline: String {
        if !model.parked.isEmpty { return "\(Format.plural(model.parked.count, "agente estacionado", "agentes estacionados")) no Mac" }
        let count = running == 0 ? "Nenhum agente rodando" : Format.plural(running, "agente rodando", "agentes rodando")
        return isAway ? "\(count) neste Mac" : count
    }

    private var detail: String {
        if model.isHomeClosed { return "\"Desligar só o Mac\" desliga só os daqui. Os do Windows continuam." }
        if isAway { return "O Windows está ligado pela internet: \"Desligar só o Mac\" desliga só os daqui, e os do Windows continuam." }
        let windows =
            switch model.mode {
            case .code: "Windows: \(windowsCount)"
            case .game: "Windows livre"
            default: "Windows sem resposta"
            }
        let open = model.macTerminalAgents.count
        let terminal =
            switch open {
            case 0: ""
            case 1: " O que está aberto num terminal fica como está."
            default: " Os \(open) abertos num terminal ficam como estão."
            }
        return "Mac: \(macCount) · \(windows). \"Desligar tudo\" estaciona cada um num ponto seguro, e \"Retomar\" traz de volta.\(terminal)"
    }

    private var confirmMessage: String {
        func names(_ agents: [Agent]) -> String {
            agents.map { $0.sessionName ?? $0.project }.joined(separator: ", ")
        }
        var parts: [String] = []
        if macCount > 0 { parts.append("No Mac: \(names(macAgents)).") }
        if asksOnlyMac {
            parts.append(model.isHomeClosed ? "Os agentes do Windows continuam." : "O Windows está ligado pela internet, e os agentes de lá continuam.")
        }
        if windowsCount > 0, !asksOnlyMac { parts.append("No Windows: \(names(model.windowsAgents)), e o Windows fica livre.") }
        parts.append("São os agentes em segundo plano (claude --bg).")
        if !model.macTerminalAgents.isEmpty {
            parts.append("Ficam ligados os abertos num terminal: \(names(model.macTerminalAgents)).")
        }
        parts.append("O \"Retomar\" traz cada um de volta de onde parou.")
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
                    Button("Fechar") { model.parkRun = nil }.buttonStyle(.borderless)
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
                    Text(label(row.state)).scaledFont(.callout).foregroundStyle(row.isProblem ? AnyShapeStyle(.decideText) : AnyShapeStyle(.secondary))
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
        case .problem: Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(.decide)
        }
    }

    private func label(_ state: ParkRunState.RowState) -> String {
        switch state {
        case .waiting: "terminando o turno"
        case .working: run.kind == .resume ? "voltando…" : "parando…"
        case .parked: "estacionado"
        case .parkedButMayWake: "estacionado, mas outro programa ainda pode acordar"
        case .resumed: "voltou"
        case .problem(let why): why
        }
    }
}

private extension ParkRunState.Row {
    var isProblem: Bool { if case .problem = state { true } else { false } }
}
