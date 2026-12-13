import BridgeCore
import SwiftUI

struct HistoryView: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        VStack(alignment: .leading, spacing: 24) {
            PageHeader(title: "Histórico", subtitle: "Cada vez que o Windows foi liberado, quem estava rodando e quem voltou")

            if let history = model.history {
                if history.fromCache {
                    Label(
                        "Cópia guardada no Mac: o Windows está livre, então não dá pra ler os agentes de lá agora.",
                        systemImage: "internaldrive"
                    )
                    .font(.callout)
                    .foregroundStyle(.secondary)
                }
                if !history.problems.isEmpty, !history.fromCache {
                    ProblemsBox(problems: history.problems)
                }
                if history.sessions.isEmpty {
                    ContentUnavailableView(
                        "O Windows ainda não foi liberado nenhuma vez", systemImage: "gamecontroller",
                        description: Text("Aparece aqui cada vez que ele for liberado pelo app, pelo `win down` ou pelos atalhos.")
                    )
                    .frame(maxWidth: .infinity, minHeight: 220)
                } else {
                    ForEach(history.sessions) { session in
                        GameModeCard(session: session)
                    }
                }
            } else {
                ProgressView().frame(maxWidth: .infinity, minHeight: 200)
            }
        }
        .task { await model.refreshHistory() }
    }
}

struct GameModeCard: View {
    let session: GameModeSession

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .firstTextBaseline) {
                Image(systemName: "gamecontroller.fill").foregroundStyle(.purple)
                Text(title).font(.headline)
                Spacer()
                Text(summary).font(.callout.weight(.semibold)).foregroundStyle(summaryColor)
            }
            if session.agents.isEmpty {
                Text("Nenhum agente rodava").font(.callout).foregroundStyle(.secondary)
            } else {
                FlowRow(items: session.agents)
            }
        }
        .padding(18)
        .frame(maxWidth: .infinity, alignment: .leading)
        .glassEffect(in: .rect(cornerRadius: 20))
    }

    private var title: String {
        guard let end = session.endedAt else { return "Desde \(Format.day(session.startedAt)) · o Windows ainda está livre" }
        return "\(Format.day(session.startedAt)) → \(Format.day(end)) · \(Format.span(session.startedAt, end))"
    }

    private var summary: String {
        if session.agents.isEmpty { return "" }
        if session.isOpen { return "\(Format.plural(session.agents.count, "agente", "agentes")) esperando" }
        return "\(session.returnedCount) de \(session.agents.count) voltaram"
    }

    private var summaryColor: Color {
        if session.isOpen { return .secondary }
        return session.returnedCount == session.agents.count ? .green : .orange
    }
}

/// The agents of one game mode as small glass chips: tab, project and whether it came back.
struct FlowRow: View {
    let items: [GameModeAgent]

    var body: some View {
        GlassEffectContainer(spacing: 8) {
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 210), spacing: 8, alignment: .leading)], alignment: .leading, spacing: 8) {
                ForEach(items) { item in
                    HStack(spacing: 8) {
                        Image(systemName: symbol(item.state)).foregroundStyle(color(item.state))
                        VStack(alignment: .leading, spacing: 1) {
                            Text(item.agent.rexWindow ?? item.agent.args).bold()
                            Text(item.agent.rexSession ?? item.agent.project).font(.caption).foregroundStyle(.secondary)
                        }
                        Spacer(minLength: 4)
                        Text(label(item.state)).font(.caption).foregroundStyle(color(item.state))
                    }
                    .padding(.horizontal, 12)
                    .padding(.vertical, 8)
                    .glassEffect(in: .rect(cornerRadius: 12))
                    .help("ccd \(item.agent.args) --resume \(item.agent.claudeSessionID)")
                }
            }
        }
    }

    private func symbol(_ s: ReturnState) -> String {
        switch s {
        case .returned: "checkmark.circle.fill"
        case .notSeen: "questionmark.circle.fill"
        case .pending: "hourglass"
        }
    }

    private func color(_ s: ReturnState) -> Color {
        switch s {
        case .returned: .green
        case .notSeen: .orange
        case .pending: .secondary
        }
    }

    private func label(_ s: ReturnState) -> String {
        switch s {
        case .returned: "voltou"
        case .notSeen: "sem sinal"
        case .pending: "esperando"
        }
    }
}
