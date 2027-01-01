import BridgeCore
import SwiftUI

enum Computer: String, CaseIterable, Identifiable {
    case mac, windows
    var id: Self { self }
    var device: SessionDevice { self == .mac ? .mac : .windows }

    var name: String {
        switch self {
        case .mac: "Mac"
        case .windows: "Windows"
        }
    }

    var symbol: String {
        switch self {
        case .mac: "laptopcomputer"
        case .windows: "pc"
        }
    }

    var tint: Color {
        switch self {
        case .mac: .secondary
        case .windows: .blue
        }
    }
}

struct AgentsView: View {
    @Environment(AppModel.self) private var model
    @State private var presets: [Preset] = Preset.builtIns
    @State private var opening: Computer?

    var body: some View {
        VStack(alignment: .leading, spacing: 20) {
            PageHeader(title: "Agentes", subtitle: summary)
            let problems = model.macAgents?.problems ?? []
            if !problems.isEmpty {
                ProblemsBox(problems: problems)
            }
            if let notice = model.sessionNotice {
                HStack(spacing: 10) {
                    Image(systemName: "info.circle").foregroundStyle(.secondary)
                    Text(notice).scaledFont(.callout)
                    Spacer(minLength: 0)
                    Button("Fechar") { model.dismissSessionNotice() }
                        .buttonStyle(.glass)
                        .controlSize(.small)
                }
                .padding(12)
                .cardGlass(in: .rect(cornerRadius: 12))
            }
            ComputerSection(
                computer: .mac, isHere: true, subtitle: macSubtitle, empty: macEmpty,
                presets: presets, sessions: model.sessions(on: .mac), onSession: { opening = .mac })
            ComputerSection(
                computer: .windows, isHere: false, subtitle: windowsSubtitle, empty: windowsEmpty,
                presets: presets, sessions: model.sessions(on: .windows),
                onSession: model.mode == .code ? { opening = .windows } : nil)
        }
        .task {
            presets = model.loadPresets().presets
            let args = CommandLine.arguments
            guard model.isDemo, let at = args.firstIndex(of: "--demo-new-agent") else { return }
            for _ in 0..<40 where model.macAgents == nil || model.windowsSessions == nil { try? await Task.sleep(for: .milliseconds(100)) }
            opening = args.dropFirst(at + 1).first.flatMap(Computer.init(rawValue:))
        }
        .sheet(item: $opening) { computer in
            NewSessionSheet(computer: computer)
        }
    }

    private var summary: String {
        guard let mac = model.macAgents else { return "Procurando os agentes…" }
        let here = Format.plural(mac.agents.count, "agente", "agentes")
        guard model.mode == .code, model.windowsSessions != nil else { return "\(here) no Mac." }
        return "\(Format.plural(model.windowsAgents.count, "agente", "agentes")) no Windows, \(mac.agents.count) no Mac."
    }

    private var macSubtitle: String {
        guard let list = model.macAgents else { return "procurando…" }
        let open = model.macTerminalAgents.count
        if open > 0 { return "\(Format.plural(list.agents.count, "agente", "agentes")) · \(open) num terminal" }
        return list.agents.isEmpty ? "nenhum agente" : Format.plural(list.agents.count, "agente", "agentes")
    }

    private var macEmpty: String {
        model.macAgents == nil ? "Procurando os agentes deste Mac…" : "Nenhum agente em segundo plano aqui."
    }

    private var windowsSubtitle: String {
        switch model.mode {
        case .code:
            let count = model.windowsAgents.count
            return count == 0 ? "nenhum agente" : Format.plural(count, "agente", "agentes")
        case .game: return "livre pra você"
        case .offline: return "sem resposta"
        case .unknown, nil: return "procurando…"
        }
    }

    private var windowsEmpty: String {
        switch model.mode {
        case .code: "Nenhum agente em segundo plano no Windows."
        case .game: "O Windows está livre. Os agentes de lá estão estacionados e continuam de onde pararam quando ele voltar ao trabalho."
        case .offline: "O Windows não responde. Ele pode estar desligado, dormindo ou fora da rede."
        case .unknown, nil: "Esperando o Windows responder…"
        }
    }
}

enum NameColumn {
    static let least = 90.0
    static let most = 280.0
    static let role = 100.0
    static let gap = 14.0

    static func width(of names: [String], scale: Double) -> Double {
        let size = NSFont.preferredFont(forTextStyle: .body).pointSize * scale
        let font = NSFont.systemFont(ofSize: size, weight: .bold)
        let widest = names.map { ($0 as NSString).size(withAttributes: [.font: font]).width.rounded(.up) + 2 }.max() ?? 0
        return min(max(widest, least * scale), most * scale)
    }
}

struct AgentName: View {
    @Environment(\.textScale) private var scale
    let name: String
    let width: Double
    let hint: String?

    var body: some View {
        Text(name).bold().lineLimit(1).truncationMode(.middle)
            .frame(minWidth: NameColumn.least * scale, maxWidth: width, alignment: .leading)
            .layoutPriority(1)
            .help([name, hint].compactMap(\.self).joined(separator: " · "))
    }
}

struct ComputerSection: View {
    @Environment(\.textScale) private var scale
    let computer: Computer
    let isHere: Bool
    let subtitle: String
    let empty: String
    let presets: [Preset]
    var sessions: BackgroundSessionList?
    var onSession: (() -> Void)?

    private var groups: SessionGroups { SessionGroups(sessions?.sessions ?? [], on: computer.device) }

    private var agents: [Agent] { groups.agents }

    private var inTerminal: [Agent] { Self.sorted(groups.inTerminal) }

    private var nameWidth: Double { NameColumn.width(of: (agents + inTerminal).map(\.name), scale: scale) }

    private var background: [BackgroundSession] {
        groups.others
            .sorted { ($0.label.localizedLowercase, $0.startedAt) < ($1.label.localizedLowercase, $1.startedAt) }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 12) {
                Image(systemName: computer.symbol)
                    .scaledFont(.title2)
                    .foregroundStyle(computer.tint)
                    .frame(width: 32)
                Text(computer.name).scaledFont(.title3) { $0.bold() }
                Text("· \(subtitle)").foregroundStyle(.secondary)
                if isHere {
                    Label("você está aqui", systemImage: "mappin")
                        .scaledFont(.caption) { $0.bold() }
                        .padding(.horizontal, 9)
                        .padding(.vertical, 3)
                        .foregroundStyle(.liveText)
                        .background(.live.opacity(0.14), in: .capsule)
                }
                Spacer(minLength: 0)
                if let onSession {
                    Button("Agente", systemImage: "plus", action: onSession)
                        .buttonStyle(.glass)
                        .accessibilityLabel("Novo agente no \(computer.name)")
                        .help("Abre um agente em segundo plano neste \(computer.name), a partir de um preset, sem janela")
                }
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 12)

            if agents.isEmpty, inTerminal.isEmpty, background.isEmpty, sessions?.problem == nil {
                ThemeLine()
                Text(empty)
                    .foregroundStyle(.secondary)
                    .padding(16)
                    .frame(maxWidth: .infinity, alignment: .leading)
            } else {
                ForEach(Self.sorted(agents)) { agent in
                    ThemeLine()
                    AgentRow(agent: agent, computer: computer, presets: presets, showsTask: showsTask, nameWidth: nameWidth)
                }
            }
            if !inTerminal.isEmpty {
                ThemeLine()
                Text("Abertos num terminal")
                    .scaledFont(.caption) { $0.bold() }
                    .foregroundStyle(.secondary)
                    .padding(.horizontal, 16)
                    .padding(.vertical, 8)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .help("Agentes abertos numa janela de terminal. O botão de terminal leva até a aba deles. O \"Desligar tudo\" não mexe neles.")
                ForEach(inTerminal) { agent in
                    ThemeLine()
                    AgentRow(agent: agent, computer: computer, presets: presets, showsTask: showsTask, nameWidth: nameWidth)
                }
            }
            if !background.isEmpty || sessions?.problem != nil {
                ThemeLine()
                HStack(spacing: 8) {
                    Text(agents.isEmpty ? "Em segundo plano" : "Outros agentes").scaledFont(.caption) { $0.bold() }.foregroundStyle(.secondary)
                    if let problem = sessions?.problem {
                        Text(problem).scaledFont(.caption).foregroundStyle(.decideText).lineLimit(2)
                    }
                    Spacer(minLength: 0)
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 8)
                ForEach(background, id: \.rowID) { session in
                    ThemeLine()
                    SessionRow(session: session, computer: computer, nameWidth: nameWidth + NameColumn.gap + NameColumn.role * scale)
                }
            }
        }
        .cardGlass(in: .rect(cornerRadius: 18))
    }

    @Environment(AppModel.self) private var model

    private var showsTask: Bool { (agents + inTerminal).contains { model.seat(of: $0, on: computer) != nil } }

    private static func sorted(_ agents: [Agent]) -> [Agent] {
        agents.sorted {
            ($0.project.localizedLowercase, $0.name.localizedLowercase, $0.pid) < ($1.project.localizedLowercase, $1.name.localizedLowercase, $1.pid)
        }
    }
}

struct AgentRow: View {
    @Environment(AppModel.self) private var model
    @Environment(\.textScale) private var scale
    let agent: Agent
    let computer: Computer
    let presets: [Preset]
    var showsTask = false
    let nameWidth: Double

    private var preset: Preset? { model.preset(of: agent, on: computer, among: presets) }
    private var seat: ChannelSeat? { model.seat(of: agent, on: computer) }
    private var role: AgentRole? {
        preset?.channelsRole.flatMap(AgentRole.init(rawValue:)) ?? agent.role ?? seat?.agentRole
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            line
            if let notice = model.terminalNotices[agent.id] {
                Label(notice, systemImage: "info.circle")
                    .scaledFont(.caption)
                    .foregroundStyle(.secondary)
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 9)
        .contextMenu {
            Button("Copiar a pasta") { copy(agent.cwd) }
            if !agent.claudeSessionID.isEmpty {
                Button("Copiar o id da conversa") { copy(agent.claudeSessionID) }
                Button("Copiar comando de retomar") { copy("claude --resume \(agent.claudeSessionID)") }
            }
        }
    }

    private var line: some View {
        HStack(spacing: NameColumn.gap) {
            AgentAvatar(role: role, asleep: seat?.state == .idle, alert: seat?.needsPerson == true)
            AgentName(name: agent.name, width: nameWidth, hint: seat.map { "@\($0.handle) no canal \($0.channel)" })
            Text(preset?.name ?? role?.presetName ?? "–").foregroundStyle(.secondary).lineLimit(1)
                .frame(width: NameColumn.role * scale, alignment: .leading)
            Text(agent.project).scaledFont(.callout) { $0.monospaced() }.foregroundStyle(.secondary).lineLimit(1)
                .frame(maxWidth: showsTask ? 170 * scale : .infinity, alignment: .leading)
                .help(agent.displayCwd)
            if showsTask {
                taskText
                    .lineLimit(1)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            if agent.isInTerminal {
                InTerminalBadge()
            }
            if let seat, let state = seat.state {
                AgentStateBadge(seat: seat, state: state, running: agent.runningSeconds)
            } else {
                if let shown = agent.shown {
                    SessionStateBadge(shown: shown)
                }
                Label(Format.running(agent.runningSeconds), systemImage: "clock")
                    .scaledFont(.callout).monospacedDigit().foregroundStyle(.secondary)
                    .lineLimit(1).fixedSize()
                    .help("Há quanto tempo este agente está rodando")
            }
            if let link = seat?.opens {
                Button {
                    model.openChannels(at: link)
                } label: {
                    Image(systemName: "bubble.left.and.text.bubble.right")
                }
                .buttonStyle(.glass)
                .controlSize(.small)
                .accessibilityLabel(link.says)
                .help(link.says)
            }
            if !agent.isInTerminal {
                Button {
                    model.openAgent(agent, on: computer)
                } label: {
                    if showsTask {
                        Image(systemName: computer == .mac ? "terminal" : "doc.on.doc")
                    } else {
                        Label(computer == .mac ? "Abrir no terminal" : "Copiar comando", systemImage: computer == .mac ? "terminal" : "doc.on.doc")
                    }
                }
                .buttonStyle(.glass)
                .controlSize(.small)
                .accessibilityLabel(computer == .mac ? "Abrir no terminal" : "Copiar o comando que abre o agente")
                .help(
                    computer == .mac
                        ? "Abre o agente no terminal padrão. Fechar o terminal não fecha o agente."
                        : "Copia o claude attach pra colar no terminal do Windows")
            }
            if agent.isInTerminal, computer == .mac {
                Button {
                    Task { await model.goToTerminal(agent) }
                } label: {
                    if showsTask {
                        Image(systemName: "terminal")
                    } else {
                        Label("Ir pro terminal", systemImage: "terminal")
                    }
                }
                .buttonStyle(.glass)
                .controlSize(.small)
                .accessibilityLabel("Ir pro terminal")
                .help("Traz pra frente a janela e a aba do terminal onde esse agente roda")
            }
            if let session = model.session(of: agent, on: computer) {
                MessageButton(session: session, computer: computer)
                if SessionEnd.canEnd(session) {
                    EndSessionButton(session: session, computer: computer, seat: seat)
                }
            }
        }
    }

    @ViewBuilder private var taskText: some View {
        if let task = seat?.task {
            Text(task.title).bold().help("\(task.id) · \(task.title)")
        } else if seat?.state != nil {
            Text("sem tarefa").foregroundStyle(.secondary)
        } else {
            Text("")
        }
    }

    private func copy(_ text: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
    }
}

struct AgentStateBadge: View {
    @Environment(\.palette) private var palette
    @Environment(AppModel.self) private var model
    let seat: ChannelSeat
    let state: ChannelSeat.State
    let running: Int?

    var body: some View {
        if seat.needsPerson {
            Button {
                model.openChannels(at: seat.opens)
            } label: {
                badge
            }
            .buttonStyle(.plain)
            .help(seat.needsPersonHint)
            .accessibilityLabel("Precisa de você. \(seat.opens?.says ?? "Abrir o Channels")")
        } else {
            badge.help(help)
        }
    }

    private var badge: some View {
        Label(title, systemImage: symbol)
            .scaledFont(.caption) { $0.bold() }
            .padding(.horizontal, 9)
            .padding(.vertical, 3)
            .foregroundStyle(state == .waiting && seat.needsPerson ? AnyShapeStyle(.decideText) : AnyShapeStyle(color))
            .background(color.opacity(0.14), in: .capsule)
            .contentShape(.capsule)
    }

    private var title: String {
        switch state {
        case .working: "trabalhando"
        case .waiting: seat.needsPerson ? "precisa de você" : "esperando"
        case .idle: "descansando"
        }
    }

    private var symbol: String {
        switch state {
        case .working: "play.fill"
        case .waiting: seat.needsPerson ? "exclamationmark" : "hourglass"
        case .idle: "moon.fill"
        }
    }

    private var color: Color {
        switch state {
        case .working: palette[.live]
        case .waiting: seat.needsPerson ? palette[.decide] : .secondary
        case .idle: .secondary
        }
    }

    private var ran: String { "Rodando há \(Format.running(running))." }

    private var help: String {
        switch state {
        case .working: "Trabalhando no canal \(seat.channel). \(ran)"
        case .waiting: "Espera algo que não depende de você\(seat.gate?.text.map { ": \($0)" } ?? ""). \(ran)"
        case .idle: "Sem tarefa no canal \(seat.channel). \(ran)"
        }
    }
}

struct SessionRow: View {
    @Environment(AppModel.self) private var model
    let session: BackgroundSession
    let computer: Computer
    let nameWidth: Double

    var body: some View {
        HStack(spacing: NameColumn.gap) {
            Image(systemName: "rectangle.dashed")
                .foregroundStyle(.secondary)
                .frame(width: 34)
                .accessibilityHidden(true)
            AgentName(name: session.label, width: nameWidth, hint: session.shortID.map { "Agente \($0)" })
            Text(session.folderName).scaledFont(.callout) { $0.monospaced() }.foregroundStyle(.secondary).lineLimit(1)
                .frame(maxWidth: .infinity, alignment: .leading)
                .help(session.cwd)
            SessionStateBadge(shown: session.shown)
            Button {
                model.openSession(session, on: computer)
            } label: {
                Image(systemName: computer == .mac ? "terminal" : "doc.on.doc")
            }
            .buttonStyle(.glass)
            .controlSize(.small)
            .disabled(session.attachID == nil)
            .accessibilityLabel(openLabel)
            .help(openHelp)
            MessageButton(session: session, computer: computer)
            if SessionEnd.canEnd(session) {
                EndSessionButton(session: session, computer: computer, seat: model.seat(of: session, on: computer))
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 9)
    }

    private var openLabel: String {
        switch computer {
        case .mac: "Abrir o agente \(session.label) no terminal"
        case .windows: "Copiar o comando que abre o agente \(session.label) no Windows"
        }
    }

    private var openHelp: String {
        guard let id = session.attachID else { return "Este agente não tem um id que a Bridge reconheça." }
        switch computer {
        case .mac:
            return "Abre o agente no terminal padrão deste Mac (claude attach \(id)). Fechar a janela não fecha o agente."
        case .windows:
            return "Copia o comando claude attach \(id), pra você colar no terminal do Windows."
        }
    }
}

struct EndSessionButton: View {
    @Environment(AppModel.self) private var model
    let session: BackgroundSession
    let computer: Computer
    var seat: ChannelSeat?
    @State private var asking = false
    @State private var ending = false

    private var confirmation: SessionEnd.Confirmation { SessionEnd.confirmation(session, on: computer.device, seat: seat) }

    var body: some View {
        Button {
            asking = true
        } label: {
            if ending {
                ProgressView().controlSize(.small)
            } else {
                Image(systemName: session.isAlive ? "stop.circle" : "xmark.circle")
            }
        }
        .buttonStyle(.glass)
        .controlSize(.small)
        .disabled(ending)
        .accessibilityLabel("\(confirmation.action) o agente \(session.label)")
        .help(
            session.isAlive
                ? "Para o agente e tira da lista. A conversa fica guardada."
                : "Tira da lista o agente que não roda mais. A conversa fica guardada."
        )
        .confirmationDialog(confirmation.title, isPresented: $asking) {
            Button(confirmation.action, role: .destructive) {
                ending = true
                Task {
                    await model.endSession(session, on: computer)
                    ending = false
                }
            }
            Button("Cancelar", role: .cancel) {}
        } message: {
            Text(confirmation.message)
        }
    }
}

struct SessionStateBadge: View {
    @Environment(\.palette) private var palette
    let shown: BackgroundSession.Shown

    var body: some View {
        Label(shown.title, systemImage: symbol)
            .scaledFont(.caption) { $0.bold() }
            .padding(.horizontal, 9)
            .padding(.vertical, 3)
            .foregroundStyle(shown == .needsYou ? AnyShapeStyle(.decideText) : AnyShapeStyle(color))
            .background(color.opacity(0.14), in: .capsule)
            .fixedSize()
            .help(stateHelp)
    }

    private var symbol: String {
        switch shown {
        case .ready: "ellipsis.bubble"
        case .working: "play.fill"
        case .waiting: "hourglass"
        case .needsYou: "exclamationmark"
        case .asleep: "moon.fill"
        case .stopped: "stop.fill"
        case .failed: "xmark"
        case .unknown: "questionmark"
        }
    }

    private var color: Color {
        switch shown {
        case .working: palette[.live]
        case .needsYou: palette[.decide]
        case .failed: palette[.alert]
        case .ready, .waiting, .asleep, .stopped, .unknown: .secondary
        }
    }

    private var stateHelp: String {
        switch shown {
        case .ready: "Aberto, esperando a primeira mensagem."
        case .working: "Está no meio de um turno."
        case .waiting: "Terminou o turno e espera a próxima mensagem."
        case .needsYou: "Parou numa pergunta ou num pedido de permissão. Abra o agente pra responder."
        case .asleep: "Ficou parado e o Claude Code encerrou o processo pra poupar a máquina. Ele volta de onde parou quando alguém abre ou responde."
        case .stopped: "Foi parado. A conversa está guardada."
        case .failed: "O processo caiu. A conversa está guardada."
        case .unknown: "O Claude Code não disse o estado deste agente."
        }
    }
}
