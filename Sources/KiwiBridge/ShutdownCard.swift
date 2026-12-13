import BridgeCore
import SwiftUI

/// "Desligar tudo" or "Retomar" on this Mac, as the screen shows it: one row per agent.
struct ParkRunState: Equatable {
    enum Kind: Equatable {
        case park(now: Bool)
        case resume
    }

    enum RowState: Equatable {
        /// Busy: got the warning, the Bridge waits for it to stop.
        case waiting
        case working
        case parked
        case resumed
        /// Still running, or didn't come back: why.
        case problem(String)
    }

    struct Row: Equatable, Identifiable {
        var id: String
        var tab: String
        var project: String
        var state: RowState
    }

    let kind: Kind
    var rows: [Row] = []
    var finished = false

    var isRunning: Bool { !finished }

    mutating func apply(_ event: ParkEvent) {
        switch event {
        case .found(let agents):
            rows = agents.map { Row(id: $0.block, tab: $0.rexWindow ?? "agente", project: $0.rexSession ?? $0.project, state: .working) }
        case .waiting(let a): set(a.block, .waiting)
        case .stopping(let a): set(a.block, .working)
        case .done(let a, .parked): set(a.block, .parked)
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

    var summary: String {
        let done = rows.filter { $0.state == .parked || $0.state == .resumed }.count
        let left = rows.filter { if case .problem = $0.state { true } else { false } }.count
        switch kind {
        case .park:
            if !finished { return "Estacionando os agentes do Mac…" }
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

/// The Ponte's end-of-day card: "Desligar tudo" parks the agents of both computers at a safe point,
/// "Retomar" brings them back.
struct ShutdownCard: View {
    @Environment(AppModel.self) private var model
    @State private var confirming = false

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .firstTextBaseline) {
                VStack(alignment: .leading, spacing: 4) {
                    Text("FIM DO DIA").font(.caption.weight(.semibold)).foregroundStyle(.secondary)
                    Text(headline).font(.title3.bold())
                    Text(detail).font(.callout).foregroundStyle(.secondary)
                }
                Spacer()
                if canResume {
                    Button {
                        model.resumeAll()
                    } label: {
                        Label("Retomar", systemImage: "play.fill")
                    }
                    .buttonStyle(.glassProminent)
                    .tint(.green)
                }
                Button {
                    confirming = true
                } label: {
                    Label("Desligar tudo", systemImage: "moon.zzz.fill")
                }
                .buttonStyle(.glassProminent)
                .tint(.red)
                .disabled(macCount + windowsCount == 0)
            }
            .controlSize(.large)
            .disabled(model.isParking || model.isSwitching)

            if let problem = model.parkedProblem {
                Label(problem, systemImage: "exclamationmark.triangle.fill").foregroundStyle(.orange)
            }
            if let run = model.parkRun {
                ParkRunPanel(run: run)
            }
        }
        .padding(18)
        .frame(maxWidth: .infinity, alignment: .leading)
        .glassEffect(in: .rect(cornerRadius: 20))
        .confirmationDialog("Desligar todos os agentes?", isPresented: $confirming) {
            Button("Desligar tudo", role: .destructive) { model.shutdownAll(now: false) }
            Button("Desligar agora, sem esperar", role: .destructive) { model.shutdownAll(now: true) }
            // Return cancels: this stops everyone, so it needs a click, never a stray Enter.
            Button("Cancelar", role: .cancel) {}
                .keyboardShortcut(.defaultAction)
        } message: {
            Text(confirmMessage)
        }
    }

    private var macAgents: [Agent] { model.macAgents?.agents ?? [] }
    private var macCount: Int { macAgents.count }
    /// Only agents that can stop: in game mode the WSL is already off.
    private var windowsCount: Int { model.mode == .code ? (model.agents?.agents.count ?? 0) : 0 }
    private var canResume: Bool { !model.parked.isEmpty || model.mode == .game }

    private var headline: String {
        if !model.parked.isEmpty { return "\(Format.plural(model.parked.count, "agente estacionado", "agentes estacionados")) no Mac" }
        if macCount + windowsCount == 0 { return "Nenhum agente rodando" }
        return "\(Format.plural(macCount + windowsCount, "agente rodando", "agentes rodando"))"
    }

    private var detail: String {
        let windows =
            switch model.mode {
            case .code: "Windows: \(windowsCount)"
            case .game: "Windows livre"
            default: "Windows sem resposta"
            }
        return "Mac: \(macCount) · \(windows). \"Desligar tudo\" estaciona cada um num ponto seguro, e \"Retomar\" traz de volta."
    }

    private var confirmMessage: String {
        func names(_ agents: [Agent]) -> String {
            agents.map { $0.rexWindow ?? $0.project }.joined(separator: ", ")
        }
        var parts: [String] = []
        if macCount > 0 { parts.append("No Mac: \(names(macAgents)).") }
        if windowsCount > 0 { parts.append("No Windows: \(names(model.agents?.agents ?? [])), e o Windows fica livre.") }
        parts.append("Isso inclui os agentes do Channels que rodam aqui, o lead e os builders também.")
        parts.append("Quem está trabalhando recebe um aviso e tem até 3 min pra parar; quem não parar fica ligado. Com \"agora\", todos param na hora.")
        return parts.joined(separator: "\n\n")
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
                Spacer()
                if !run.isRunning {
                    Button("Fechar") { model.parkRun = nil }.buttonStyle(.borderless)
                }
            }
            ForEach(run.rows) { row in
                HStack(alignment: .firstTextBaseline, spacing: 10) {
                    icon(row.state).frame(width: 18)
                    Text(row.tab).bold().frame(width: 70, alignment: .leading)
                    Text(row.project).font(.callout.monospaced()).foregroundStyle(.secondary).frame(width: 150, alignment: .leading)
                    Text(label(row.state)).font(.callout).foregroundStyle(row.isProblem ? .orange : .secondary)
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
        case .parked: Image(systemName: "parkingsign.circle.fill").foregroundStyle(.blue)
        case .resumed: Image(systemName: "checkmark.circle.fill").foregroundStyle(.green)
        case .problem: Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(.orange)
        }
    }

    private func label(_ state: ParkRunState.RowState) -> String {
        switch state {
        case .waiting: "avisado, terminando o passo"
        case .working: run.kind == .resume ? "voltando…" : "parando…"
        case .parked: "estacionado"
        case .resumed: "voltou"
        case .problem(let why): why
        }
    }
}

private extension ParkRunState.Row {
    var isProblem: Bool { if case .problem = state { true } else { false } }
}
