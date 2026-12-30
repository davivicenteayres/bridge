import BridgeCore
import SwiftUI

struct HistoryView: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        VStack(alignment: .leading, spacing: 24) {
            PageHeader(title: "Histórico", subtitle: "Cada vez que o Windows foi liberado, quem estava rodando e quem voltou")

            if let history = model.history {
                if !history.problems.isEmpty {
                    ProblemsBox(problems: history.problems)
                }
                if history.sessions.isEmpty {
                    ContentUnavailableView(
                        "O Windows ainda não foi liberado nenhuma vez", systemImage: "pause.circle",
                        description: Text("Aparece aqui cada vez que ele for liberado.")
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
    @Environment(\.palette) private var palette
    let session: GameModeSession

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .firstTextBaseline) {
                Image(systemName: "pause.circle.fill").foregroundStyle(.purple)
                Text(title).scaledFont(.headline)
                Spacer()
                Text(summary).scaledFont(.callout) { $0.weight(.semibold) }.foregroundStyle(summaryColor)
            }
            if session.agents.isEmpty {
                Text("Nenhum agente rodava").scaledFont(.callout).foregroundStyle(.secondary)
            } else {
                FlowRow(items: session.agents)
            }
        }
        .padding(18)
        .frame(maxWidth: .infinity, alignment: .leading)
        .cardGlass(in: .rect(cornerRadius: 20))
    }

    private var title: String {
        guard let end = session.endedAt else {
            if session.isOpen { return "Desde \(Format.day(session.startedAt)) · o Windows ainda está livre" }
            return "\(Format.day(session.startedAt)) · terminou sem retomar"
        }
        return "\(Format.day(session.startedAt)) → \(Format.day(end)) · \(Format.span(session.startedAt, end))"
    }

    private var summary: String {
        if session.agents.isEmpty { return "" }
        if session.isOpen { return "\(Format.plural(session.agents.count, "agente", "agentes")) esperando" }
        return "\(session.returnedCount) de \(session.agents.count) voltaram"
    }

    private var summaryColor: AnyShapeStyle {
        if session.isOpen { return AnyShapeStyle(.secondary) }
        return session.returnedCount == session.agents.count ? AnyShapeStyle(palette[.live]) : AnyShapeStyle(.decideText)
    }
}

struct FlowRow: View {
    @Environment(\.palette) private var palette
    let items: [GameModeAgent]

    var body: some View {
        GlassEffectContainer(spacing: 8) {
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 210), spacing: 8, alignment: .leading)], alignment: .leading, spacing: 8) {
                ForEach(items) { item in
                    HStack(spacing: 8) {
                        Image(systemName: symbol(item.state)).foregroundStyle(color(item.state))
                        VStack(alignment: .leading, spacing: 1) {
                            Text(item.agent.sessionName ?? item.agent.args).bold()
                            Text(item.agent.project).scaledFont(.caption).foregroundStyle(.secondary)
                        }
                        Spacer(minLength: 4)
                        Text(label(item.state)).scaledFont(.caption)
                            .foregroundStyle(item.state == .notSeen ? AnyShapeStyle(.decideText) : AnyShapeStyle(color(item.state)))
                    }
                    .padding(.horizontal, 12)
                    .padding(.vertical, 8)
                    .cardGlass(in: .rect(cornerRadius: 12))
                    .help("claude --resume \(item.agent.claudeSessionID)")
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
        case .returned: palette[.live]
        case .notSeen: palette[.decide]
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
