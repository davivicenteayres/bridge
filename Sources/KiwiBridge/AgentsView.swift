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
    @Environment(HostModel.self) private var host: HostModel?
    var join: (() -> Void)?

    var body: some View {
        VStack(alignment: .leading, spacing: 20) {
            PageHeader(title: Words.AgentList.title, subtitle: summary)
            let problems = model.macAgents?.problems ?? []
            if !problems.isEmpty {
                ProblemsBox(problems: problems)
            }
            if let notice = model.sessionNotice {
                HStack(spacing: 10) {
                    Image(systemName: "info.circle").foregroundStyle(.quietText)
                    Text(notice).scaledFont(.callout)
                    Spacer(minLength: 0)
                    Button(Words.AgentList.close) { model.dismissSessionNotice() }
                        .buttonStyle(.glass)
                        .controlSize(.small)
                }
                .padding(12)
                .cardGlass(in: .rect(cornerRadius: 12))
            }
            ComputerSection(
                computer: .mac, isHere: true, subtitle: macSubtitle, empty: macEmpty,
                presets: presets, sessions: model.sessions(on: .mac), onSession: { opening = .mac })
            if !model.isHomeNew {
                ComputerSection(
                    computer: .windows, isHere: false, subtitle: windowsSubtitle, empty: windowsEmpty,
                    presets: presets, sessions: model.sessions(on: .windows),
                    onSession: model.mode == .code ? { opening = .windows } : nil)
            } else if host?.computers.contains(where: { !$0.waiting }) != true {
                FirstJoin(join: join)
            }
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
        guard let mac = model.macAgents else { return Words.AgentList.looking }
        guard !model.isHomeNew, model.mode == .code, model.windowsSessions != nil else {
            return Words.AgentList.agentsOn(count: mac.agents.count, there: Computer.mac.name)
        }
        return Words.AgentList.agentsOnBoth(
            count: model.windowsAgents.count, here: Computer.windows.name, others: "\(mac.agents.count)", there: Computer.mac.name)
    }

    private var macSubtitle: String {
        guard let list = model.macAgents else { return Words.AgentList.lookingShort }
        let open = model.macTerminalAgents.count
        let agents = Words.AgentList.agents(count: list.agents.count)
        if open > 0 { return Words.AgentList.withTerminal(agents: agents, open: "\(open)") }
        return list.agents.isEmpty ? Words.AgentList.noAgents : agents
    }

    private var macEmpty: String {
        model.macAgents == nil ? Words.MacAgentList.lookingHere : Words.MacAgentList.noneHere
    }

    private var windowsSubtitle: String {
        switch model.mode {
        case .code:
            let count = model.windowsAgents.count
            return count == 0 ? Words.AgentList.noAgents : Words.AgentList.agents(count: count)
        case .game: return Words.MacAgentList.windowsFree
        case .offline: return Words.MacAgentList.windowsSilent
        case .unknown, nil: return Words.AgentList.lookingShort
        }
    }

    private var windowsEmpty: String {
        switch model.mode {
        case .code: Words.MacAgentList.noneOnWindows
        case .game: Words.MacAgentList.windowsIsFree
        case .offline: Words.MacAgentList.windowsIsSilent
        case .unknown, nil: Words.MacAgentList.windowsNotYet
        }
    }
}

struct FirstJoin: View {
    var join: (() -> Void)?

    var body: some View {
        HStack(spacing: 16) {
            Text(join == nil ? Words.FirstJoin.whenLinked : Words.FirstJoin.line)
                .foregroundStyle(.quietText)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
            if let join { GrowingButton(Words.FirstJoin.button, action: join).buttonStyle(.bordered) }
        }
        .padding(14)
        .cardGlass(in: .rect(cornerRadius: 14))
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

    @State private var room = Double.infinity
    @State private var wanted = 0.0

    private var probes: some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(agents + inTerminal) { AgentRow(agent: $0, computer: computer, presets: presets, nameWidth: nameWidth, isProbe: true) }
        }
        .fixedSize()
        .onGeometryChange(for: Double.self) {
            $0.size.width
        } action: {
            wanted = $0
        }
        .hidden()
        .accessibilityHidden(true)
        .allowsHitTesting(false)
    }

    private var background: [BackgroundSession] {
        groups.others
            .sorted { ($0.label.localizedLowercase, $0.startedAt ?? .distantPast) < ($1.label.localizedLowercase, $1.startedAt ?? .distantPast) }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 12) {
                Image(systemName: computer.symbol)
                    .scaledFont(.title2)
                    .foregroundStyle(computer.tint)
                    .frame(width: 32)
                Text(computer.name).scaledFont(.title3) { $0.bold() }
                Text("· \(subtitle)").foregroundStyle(.quietText)
                if isHere {
                    Label(Words.MacAgentList.youAreHere, systemImage: "mappin")
                        .scaledFont(.caption) { $0.bold() }
                        .padding(.horizontal, 9)
                        .padding(.vertical, 3)
                        .foregroundStyle(.liveText)
                        .background(.live.opacity(0.14), in: .capsule)
                }
                Spacer(minLength: 0)
                if let onSession {
                    Button(Words.AgentList.newAgent, systemImage: "plus", action: onSession)
                        .buttonStyle(.glass)
                        .accessibilityLabel(Words.MacAgentList.newOn(there: Words.place(computer.name)))
                        .help(Words.MacAgentList.newOnHelp(there: Words.place(computer.name)))
                }
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 12)

            if agents.isEmpty, inTerminal.isEmpty, background.isEmpty, sessions?.problem == nil {
                ThemeLine()
                Text(empty)
                    .foregroundStyle(.quietText)
                    .padding(16)
                    .frame(maxWidth: .infinity, alignment: .leading)
            } else {
                ForEach(Self.sorted(agents)) { agent in
                    ThemeLine()
                    AgentRow(agent: agent, computer: computer, presets: presets, nameWidth: nameWidth)
                }
            }
            if !inTerminal.isEmpty {
                ThemeLine()
                Text(Words.AgentList.inTerminal)
                    .scaledFont(.caption) { $0.bold() }
                    .foregroundStyle(.quietText)
                    .padding(.horizontal, 16)
                    .padding(.vertical, 8)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .help(Words.MacAgentList.inTerminalHelp)
                ForEach(inTerminal) { agent in
                    ThemeLine()
                    AgentRow(agent: agent, computer: computer, presets: presets, nameWidth: nameWidth)
                }
            }
            if !background.isEmpty || sessions?.problem != nil {
                ThemeLine()
                HStack(spacing: 8) {
                    Text(agents.isEmpty ? Words.AgentList.background : Words.MacAgentList.others).scaledFont(.caption) { $0.bold() }.foregroundStyle(.quietText)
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
        .onGeometryChange(for: Double.self) {
            $0.size.width
        } action: {
            room = $0
        }
        .background(alignment: .topLeading) { Color.clear.frame(width: 0, height: 0).overlay(alignment: .topLeading) { probes } }
        .environment(\.saysButtons, wanted <= room)
        .cardGlass(in: .rect(cornerRadius: 18))
    }

    @Environment(AppModel.self) private var model

    private static func sorted(_ agents: [Agent]) -> [Agent] {
        agents.sorted {
            ($0.project.localizedLowercase, $0.name.localizedLowercase, $0.pid) < ($1.project.localizedLowercase, $1.name.localizedLowercase, $1.pid)
        }
    }
}

extension EnvironmentValues {
    @Entry var saysButtons = true
}

struct RowButtonWords: LabelStyle {
    let saysIt: Bool

    func makeBody(configuration: Configuration) -> some View {
        HStack(spacing: 5) {
            configuration.icon
            if saysIt { configuration.title }
        }
        .lineLimit(1)
        .fixedSize()
    }
}

struct AgentRow: View {
    @Environment(AppModel.self) private var model
    @Environment(\.textScale) private var scale
    @Environment(\.saysButtons) private var saysButtons
    let agent: Agent
    let computer: Computer
    let presets: [Preset]
    let nameWidth: Double
    var isProbe = false

    private var words: RowButtonWords { RowButtonWords(saysIt: isProbe || saysButtons) }

    private var preset: Preset? { model.preset(of: agent, on: computer, among: presets) }
    private var role: AgentRole? { preset?.character ?? agent.role }

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            line
            if !isProbe, let notice = model.terminalNotices[agent.id] {
                Label(notice, systemImage: "info.circle")
                    .scaledFont(.caption)
                    .foregroundStyle(.quietText)
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 9)
        .contextMenu {
            Button(Words.AgentList.copyFolder) { copy(agent.cwd) }
            if !agent.claudeSessionID.isEmpty {
                Button(Words.AgentList.copyConversation) { copy(agent.claudeSessionID) }
                Button(Words.AgentList.copyResume) { copy("claude --resume \(agent.claudeSessionID)") }
            }
        }
    }

    private var line: some View {
        HStack(spacing: NameColumn.gap) {
            AgentAvatar(role: role, asleep: agent.isResting, alert: agent.needsPerson)
            AgentName(name: agent.name, width: nameWidth, hint: nil).frame(width: isProbe ? nameWidth : nil)
            Text(preset?.name ?? role?.presetName ?? "–").foregroundStyle(.quietText).lineLimit(1)
                .frame(width: NameColumn.role * scale, alignment: .leading)
            Text(agent.project).scaledFont(.callout) { $0.monospaced() }.foregroundStyle(.quietText).lineLimit(1)
                .frame(maxWidth: .infinity, alignment: .leading)
                .help(agent.displayCwd)
            if agent.isInTerminal {
                InTerminalBadge()
            }
            if let shown = agent.shown {
                SessionStateBadge(shown: shown)
            }
            if agent.runningSeconds != nil {
                Label(Format.running(agent.runningSeconds), systemImage: "clock")
                    .scaledFont(.callout).monospacedDigit().foregroundStyle(.quietText)
                    .lineLimit(1).fixedSize()
                    .help(Words.AgentList.runningFor)
            }
            if !agent.isInTerminal {
                Button {
                    model.openAgent(agent, on: computer)
                } label: {
                    Label(
                        computer == .mac ? Words.AgentList.openInTerminal : Words.MacAgentList.copyCommand,
                        systemImage: computer == .mac ? "terminal" : "doc.on.doc"
                    )
                    .labelStyle(words)
                }
                .buttonStyle(.glass)
                .controlSize(.small)
                .accessibilityLabel(computer == .mac ? Words.AgentList.openInTerminal : Words.MacAgentList.copyOpenCommand)
                .help(
                    computer == .mac
                        ? Words.MacAgentList.opensHelp
                        : Words.MacAgentList.copiesHelp)
            }
            if agent.isInTerminal, computer == .mac {
                Button {
                    Task { await model.goToTerminal(agent) }
                } label: {
                    Label(Words.AgentList.goToTerminal, systemImage: "terminal").labelStyle(words)
                }
                .buttonStyle(.glass)
                .controlSize(.small)
                .accessibilityLabel(Words.AgentList.goToTerminal)
                .disabled(model.goingToTerminal.contains(agent.id))
                .help(Words.MacAgentList.goesHelp)
            }
            if isProbe, let session = model.session(of: agent, on: computer) {
                let symbols =
                    (model.canWake(session, on: computer) ? ["arrow.clockwise"] : []) + ["paperplane"] + (SessionEnd.canEnd(session) ? ["stop.circle"] : [])
                ForEach(symbols, id: \.self) { symbol in
                    Button {
                    } label: {
                        Image(systemName: symbol)
                    }
                    .buttonStyle(.glass)
                    .controlSize(.small)
                }
            } else if let session = model.session(of: agent, on: computer) {
                if model.canWake(session, on: computer) { ResumeButton(session: session, computer: computer) }
                MessageButton(session: session, computer: computer)
                if SessionEnd.canEnd(session) {
                    EndSessionButton(session: session, computer: computer)
                }
            }
        }
    }

    private func copy(_ text: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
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
                .foregroundStyle(.quietText)
                .frame(width: 34)
                .accessibilityHidden(true)
            AgentName(name: session.label, width: nameWidth, hint: session.shortID.map { Words.MacAgentList.agentId(id: $0) })
            Text(session.folderName).scaledFont(.callout) { $0.monospaced() }.foregroundStyle(.quietText).lineLimit(1)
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
            if model.canWake(session, on: computer) { ResumeButton(session: session, computer: computer) }
            MessageButton(session: session, computer: computer)
            if SessionEnd.canEnd(session) {
                EndSessionButton(session: session, computer: computer)
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 9)
    }

    private var openLabel: String {
        switch computer {
        case .mac: Words.MacAgentList.openOne(name: session.label)
        case .windows: Words.MacAgentList.copyOne(name: session.label)
        }
    }

    private var openHelp: String {
        guard let id = session.attachID else { return Words.AgentList.noKnownId }
        switch computer {
        case .mac:
            return Words.MacAgentList.opensOneHelp(id: id)
        case .windows:
            return Words.MacAgentList.copiesOneHelp(id: id)
        }
    }
}

struct ResumeButton: View {
    @Environment(AppModel.self) private var model
    let session: BackgroundSession
    let computer: Computer

    private var isWaking: Bool { model.waking.contains(session.rowID) }

    var body: some View {
        Button {
            Task { await model.wake(session, on: computer) }
        } label: {
            if isWaking {
                ProgressView().controlSize(.small)
            } else {
                Image(systemName: "arrow.clockwise")
            }
        }
        .buttonStyle(.glass)
        .controlSize(.small)
        .disabled(isWaking)
        .accessibilityLabel(Words.WindowsAgentList.resumeOne(name: session.label))
        .help(Words.WindowsAgentList.resume)
    }
}

struct EndSessionButton: View {
    @Environment(AppModel.self) private var model
    let session: BackgroundSession
    let computer: Computer
    @State private var asking = false
    @State private var ending = false

    private var confirmation: SessionEnd.Confirmation { SessionEnd.confirmation(session, on: computer.device) }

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
        .accessibilityLabel(SessionEnd.label(for: session))
        .help(
            session.isAlive
                ? Words.MacAgentList.stopHelp
                : Words.MacAgentList.removeHelp
        )
        .confirmationDialog(confirmation.title, isPresented: $asking) {
            Button(confirmation.action, role: .destructive) {
                ending = true
                Task {
                    await model.endSession(session, on: computer)
                    ending = false
                }
            }
            Button(Words.AgentList.cancel, role: .cancel) {}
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
            .foregroundStyle(ink)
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
        case .leftWaiting: "exclamationmark"
        case .asleep: "moon.fill"
        case .stopped: "stop.fill"
        case .failed: "xmark"
        case .unknown: "questionmark"
        }
    }

    private var ink: AnyShapeStyle {
        switch shown {
        case .working: AnyShapeStyle(.liveText)
        case .needsYou, .leftWaiting: AnyShapeStyle(.decideText)
        case .failed: AnyShapeStyle(.alertText)
        case .ready, .waiting, .asleep, .stopped, .unknown: AnyShapeStyle(.quietText)
        }
    }

    private var color: Color {
        switch shown {
        case .working: palette[.live]
        case .needsYou, .leftWaiting: palette[.decide]
        case .failed: palette[.alert]
        case .ready, .waiting, .asleep, .stopped, .unknown: .secondary
        }
    }

    private var stateHelp: String {
        switch shown {
        case .ready: Words.AgentStates.readyHint
        case .working: Words.MacAgentStates.working
        case .waiting: Words.MacAgentStates.waiting
        case .needsYou: Words.MacAgentStates.needsYou
        case .leftWaiting: Words.AgentStates.leftWaitingHint
        case .asleep: Words.MacAgentStates.asleep
        case .stopped: Words.MacAgentStates.stopped
        case .failed: Words.MacAgentStates.failed
        case .unknown: Words.MacAgentStates.unknown
        }
    }
}
