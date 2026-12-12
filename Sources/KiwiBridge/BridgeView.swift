import BridgeCore
import SwiftUI

/// The Ponte tab. For now it holds what the overview had (the Windows' mode, RAM and the switch);
/// the crossing of `docs/design/bridge2/ponte.html` comes with its own task.
struct BridgeView: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        VStack(alignment: .leading, spacing: 24) {
            PageHeader(title: "Ponte", subtitle: "Teu Windows e os agentes que rodam nele")

            GlassEffectContainer(spacing: 16) {
                Grid(horizontalSpacing: 16) {
                    GridRow {
                        StateCard()
                        MemoryCard()
                        AgentsSummaryCard()
                    }
                }
            }

            ShutdownCard()

            if let run = model.modeRun {
                ModeRunPanel(run: run)
            }

            if let problems = model.status?.problems, !problems.isEmpty {
                ProblemsBox(problems: problems)
            }
        }
    }
}

/// A glass card with a small uppercase title, like the design.
struct Card<Content: View>: View {
    let title: String
    @ViewBuilder var content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title.uppercased())
                .font(.caption.weight(.semibold))
                .foregroundStyle(.secondary)
            content
        }
        .padding(18)
        .frame(maxWidth: .infinity, minHeight: 150, maxHeight: .infinity, alignment: .topLeading)
        .glassEffect(in: .rect(cornerRadius: 20))
    }
}

struct StateCard: View {
    @Environment(AppModel.self) private var model
    @State private var confirmGame: ModeTarget?

    var body: some View {
        Card(title: "Estado") {
            HStack(spacing: 10) {
                Circle().fill(color).frame(width: 12, height: 12)
                Text(title).font(.title.bold())
                if model.status == nil || model.isSwitching { ProgressView().controlSize(.small) }
            }
            ModeButtons(confirmGame: $confirmGame)
                .padding(.top, 6)
        }
        .confirmationDialog("Entrar no modo jogo?", isPresented: Binding(
            get: { confirmGame != nil }, set: { if !$0 { confirmGame = nil } }), presenting: confirmGame
        ) { target in
            Button(target == .game(now: true) ? "Desligar agora" : "Modo jogo", role: .destructive) {
                model.switchMode(to: target)
            }
            // Return cancels: game mode needs a click, never a stray Enter (#543).
            Button("Cancelar", role: .cancel) {}
                .keyboardShortcut(.defaultAction)
        } message: { target in
            Text(gameMessage(target))
        }
    }

    private func gameMessage(_ target: ModeTarget) -> String {
        let n = model.agents?.agents.count ?? 0
        let agents = n == 0 ? "Nenhum agente está rodando." : "\(Format.plural(n, "agente", "agentes")) vão parar"
        if target == .game(now: true) { return n == 0 ? agents + " O WSL desliga já." : agents + " sem aviso, e o WSL desliga já." }
        return n == 0 ? agents + " O WSL desliga." : agents + ": eles recebem um aviso, têm 20 s pra salvar e voltam no modo código."
    }

    private var title: String {
        switch model.mode {
        case .code: "Modo código"
        case .game: "Modo jogo"
        case .offline: "Fora do ar"
        case .unknown: "Não sei"
        case nil: "Procurando…"
        }
    }

    private var color: Color {
        switch model.mode {
        case .code: .green
        case .game: .purple
        case .offline: .red
        case .unknown, nil: .gray
        }
    }
}

/// The big mode buttons: in code mode, game mode (+ "now"); in game mode, code mode.
struct ModeButtons: View {
    @Environment(AppModel.self) private var model
    @Binding var confirmGame: ModeTarget?
    var compact = false

    var body: some View {
        HStack(spacing: 10) {
            switch model.mode {
            case .code:
                Button { confirmGame = .game(now: false) } label: {
                    Label("Modo jogo", systemImage: "gamecontroller.fill").frame(maxWidth: .infinity)
                }
                .buttonStyle(.glassProminent)
                .tint(.red)
                Button { confirmGame = .game(now: true) } label: {
                    Label("Agora", systemImage: "bolt.fill").frame(maxWidth: .infinity)
                }
                .buttonStyle(.glass)
                .help("Modo jogo sem esperar os 20 s dos agentes")
            case .game:
                Button { model.switchMode(to: .code) } label: {
                    Label("Modo código", systemImage: "chevron.left.forwardslash.chevron.right").frame(maxWidth: .infinity)
                }
                .buttonStyle(.glassProminent)
                .tint(.green)
            case .offline, .unknown, nil:
                Text(model.mode == .offline ? "Ligue o Windows na rede de casa" : "Esperando o Windows responder")
                    .font(.callout)
                    .foregroundStyle(.secondary)
            }
        }
        .controlSize(compact ? .regular : .large)
        .disabled(model.isSwitching)
    }
}

struct MemoryCard: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        Card(title: "RAM livre no Windows") {
            if let m = model.status?.windowsMemory {
                Text(Format.gb(m.freeBytes)).font(.title.bold())
                ProgressView(value: Double(m.usedBytes), total: Double(m.totalBytes))
                    .tint(.blue)
                    .padding(.top, 6)
                Text(wslLine(total: m.totalBytes)).font(.caption).foregroundStyle(.secondary)
            } else {
                Text("–").font(.title.bold())
            }
        }
    }

    private func wslLine(total: UInt64) -> String {
        if let w = model.status?.wslMemory { return "WSL usa \(Format.gb(w.usedBytes)) de \(Format.gbWhole(w.totalBytes))" }
        if model.mode == .game { return "WSL desligado · \(Format.gbWhole(total)) no total" }
        return "\(Format.gbWhole(total)) no total"
    }
}

struct AgentsSummaryCard: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        Card(title: "Agentes") {
            let n = model.agents?.agents.count
            Text(n.map { "\($0) rodando" } ?? "–").font(.title.bold())
            Text(detail).font(.caption).foregroundStyle(.secondary).padding(.top, 6)
        }
    }

    private var detail: String {
        if model.mode == .game { return "O WSL está desligado; eles voltam no modo código" }
        guard let list = model.agents else { return model.mode == .offline ? "Sem o Windows, não dá pra ver" : "" }
        var text = Format.plural(list.groups.count, "sessão no Rex", "sessões no Rex")
        if let last = model.history?.sessions.first {
            text += " · último modo jogo " + Format.day(last.startedAt)
        }
        return text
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
        .glassEffect(.regular.tint(.orange.opacity(0.25)), in: .rect(cornerRadius: 14))
    }
}
