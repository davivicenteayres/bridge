import BuildGate
import BuildGateCore
import SwiftUI

/// Pedidos: the build the Windows is asking for now (the big card, like design 5) and the last ones.
struct RequestsView: View {
    @Environment(GateModel.self) private var gate

    var body: some View {
        VStack(alignment: .leading, spacing: 24) {
            HStack(alignment: .top) {
                PageHeader(title: "Pedidos", subtitle: "Builds que os agentes do Windows pedem pro Mac, com Touch ID")
                Spacer()
                GateToggle()
            }

            GateStatusLine()

            if case .notConfigured = gate.state {
                SetupCard()
            }

            // The hero: the request going on now, or one that just ended (it stays a minute, then joins the list).
            TimelineView(.periodic(from: .now, by: 5)) { context in
                let hero = heroRecord(now: context.date)
                VStack(alignment: .leading, spacing: 24) {
                    if let hero {
                        RequestHeroCard(record: hero)
                            .id(hero.id)
                            .transition(
                                .asymmetric(
                                    insertion: .scale(scale: 0.94).combined(with: .opacity),
                                    removal: .opacity))
                    }
                    RecentList(records: gate.records.filter { $0.id != hero?.id })
                }
                .animation(.smooth(duration: 0.45), value: hero?.id)
            }
        }
        .animation(.smooth(duration: 0.35), value: gate.activity)
        .animation(.smooth(duration: 0.35), value: gate.state)
    }

    private func heroRecord(now: Date) -> GateRecord? {
        if let current = gate.current { return current }
        guard let last = gate.records.first, let end = last.finishedAt, now.timeIntervalSince(end) < 60 else { return nil }
        return last
    }
}

struct GateToggle: View {
    @Environment(GateModel.self) private var gate

    var body: some View {
        @Bindable var gate = gate
        Toggle("Atender pedidos", isOn: $gate.enabled)
            .toggleStyle(.switch)
            .disabled(gate.current != nil)
            .help(gate.current != nil ? "Espere o pedido de agora terminar" : "Desligado, o app não responde aos pedidos (o kb-gate run pode atender)")
    }
}

/// One line saying who's answering, as a glass capsule.
struct GateStatusLine: View {
    @Environment(GateModel.self) private var gate

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 10) {
                Circle().fill(color).frame(width: 9, height: 9)
                Text(text).font(.callout)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
            .glassEffect(in: .capsule)

            if let problem = gate.problem {
                ProblemsBox(problems: [problem])
            }
        }
    }

    private var text: String {
        switch gate.state {
        case .listening(let channels):
            "Atendendo em " + channels.joined(separator: ", ") + (gate.isDemo ? " (demonstração)" : "")
        case .off: "Desligado: os pedidos ficam sem resposta"
        case .busyElsewhere(let who): "Quem atende agora é \(who). Os pedidos aparecem lá"
        case .notConfigured(let why): "Ainda não atende: \(why)"
        }
    }

    private var color: Color {
        switch gate.state {
        case .listening: .green
        case .off: .gray
        case .busyElsewhere: .blue
        case .notConfigured: .orange
        }
    }
}

/// What's missing on the Mac, step by step, while the gate isn't set up.
struct SetupCard: View {
    @Environment(GateModel.self) private var gate

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Pra atender pedidos").font(.headline)
            ForEach(Array(gate.setup.enumerated()), id: \.element.id) { i, item in
                HStack(alignment: .firstTextBaseline, spacing: 10) {
                    Image(systemName: item.done ? "checkmark.circle.fill" : "\(i + 1).circle")
                        .foregroundStyle(item.done ? .green : .secondary)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(item.title)
                        Text(item.detail).font(.caption.monospaced()).foregroundStyle(.secondary).textSelection(.enabled)
                    }
                }
            }
        }
        .padding(18)
        .frame(maxWidth: .infinity, alignment: .leading)
        .glassEffect(in: .rect(cornerRadius: 20))
    }
}

// MARK: - The big card

struct RequestHeroCard: View {
    let record: GateRecord

    var body: some View {
        VStack(spacing: 16) {
            PhaseBadge(phase: record.phase, size: 68)

            VStack(spacing: 4) {
                Text(RequestStyle.title(record)).font(.title.bold())
                    .contentTransition(.opacity)
                PhaseSubtitle(record: record)
                    .font(.title3)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
            }

            RequestDetails(record: record)
                .padding(18)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(.background.opacity(0.35), in: .rect(cornerRadius: 18))

            if record.phase == .waitingForFinger || record.phase == .authorizingAgent {
                Label("Encoste o dedo no Touch ID. Cancelar no diálogo nega o pedido.", systemImage: "touchid")
                    .font(.callout)
                    .foregroundStyle(.secondary)
                    .transition(.opacity)
            }

            if !record.log.isEmpty {
                LogView(lines: record.log, live: record.phase == .building)
                    .transition(.opacity.combined(with: .move(edge: .top)))
            }
        }
        .padding(24)
        .frame(maxWidth: 680)
        .glassEffect(.regular.tint(RequestStyle.color(record.phase).opacity(0.10)), in: .rect(cornerRadius: 32))
        .frame(maxWidth: .infinity)
        .animation(.smooth(duration: 0.4), value: record)
    }
}

struct PhaseSubtitle: View {
    let record: GateRecord

    var body: some View {
        switch record.phase {
        case .building:
            // A clock that ticks while it runs.
            TimelineView(.periodic(from: .now, by: 1)) { context in
                let elapsed = context.date.timeIntervalSince(record.startedAt ?? record.receivedAt)
                Text("No usuário kiwibuild · \(Format.duration(elapsed))")
                    .monospacedDigit()
                    .contentTransition(.numericText())
                    .animation(.default, value: Int(elapsed))
            }
        default:
            Text(RequestStyle.subtitle(record))
        }
    }
}

/// Command, project, task, commit, who asked and as whom it runs, like the design's sheet.
struct RequestDetails: View {
    let record: GateRecord

    var body: some View {
        Grid(alignment: .leadingFirstTextBaseline, horizontalSpacing: 18, verticalSpacing: 9) {
            row("Comando") {
                Text(record.commandLine).font(.body.monospaced().bold())
            }
            if let request = record.request {
                row("Projeto") {
                    Text(request.repo + (request.repo == record.channel ? "" : " · canal \(record.channel)"))
                }
                if request.task != nil || request.branch != nil {
                    row("Tarefa") {
                        Text([request.task, request.branch.map { "branch \($0)" }].compactMap { $0 }.joined(separator: " · "))
                    }
                }
                row("Commit") {
                    HStack(alignment: .firstTextBaseline, spacing: 6) {
                        Text(String(request.commit.prefix(10))).font(.callout.monospaced())
                            .textSelection(.enabled)
                            .help(request.commit)
                        if let subject = record.commit?.subject, !subject.isEmpty {
                            Text("· \(subject)").lineLimit(1)
                        }
                    }
                }
            } else {
                row("Canal") { Text(record.channel) }
            }
            row("Pedido por") {
                Text("@\(record.from) no Windows · \(Format.ago(record.receivedAt))")
            }
            row("Roda como") {
                Text("usuário kiwibuild (sem acesso aos teus arquivos)")
            }
        }
    }

    private func row(_ label: String, @ViewBuilder _ value: () -> some View) -> some View {
        GridRow {
            Text(label).foregroundStyle(.secondary).gridColumnAlignment(.leading)
            value()
        }
    }
}

/// The end of the build's output; follows the last line while it runs.
struct LogView: View {
    let lines: [String]
    var live = false
    var maxHeight: CGFloat = 220

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 1) {
                ForEach(Array(lines.enumerated()), id: \.offset) { _, line in
                    Text(line.isEmpty ? " " : line)
                        .font(.caption.monospaced())
                        .foregroundStyle(color(line))
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
            .padding(12)
            .textSelection(.enabled)
        }
        .defaultScrollAnchor(.bottom)
        .frame(maxHeight: maxHeight)
        .background(.black.opacity(0.06), in: .rect(cornerRadius: 12))
        .overlay(alignment: .topTrailing) {
            if live {
                ProgressView().controlSize(.mini).padding(8)
            }
        }
    }

    private func color(_ line: String) -> Color {
        let l = line.lowercased()
        if l.contains("error") || l.contains("✘") || l.contains("failed") { return .red }
        if l.contains("✔") || l.contains("passed") || l.contains("build complete") { return .green }
        return .primary
    }
}

/// The round icon of a request: what it's waiting for, or how it ended.
struct PhaseBadge: View {
    let phase: GateRecord.Phase
    var size: CGFloat = 34

    var body: some View {
        let color = RequestStyle.color(phase)
        ZStack {
            Circle().fill(color.gradient)
            Image(systemName: RequestStyle.symbol(phase))
                .font(.system(size: size * 0.46, weight: .semibold))
                .foregroundStyle(.white)
                .contentTransition(.symbolEffect(.replace))
                .symbolEffect(.pulse, options: .repeating, isActive: phase == .waitingForFinger || phase == .authorizingAgent)
                .symbolEffect(.rotate, options: .repeating, isActive: phase == .building)
        }
        .frame(width: size, height: size)
        .padding(size * 0.08)
        .background(Circle().fill(color.opacity(0.22)))
        .animation(.smooth, value: phase)
    }
}

// MARK: - The list

struct RecentList: View {
    let records: [GateRecord]

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            if records.isEmpty {
                ContentUnavailableView {
                    Label("Nenhum pedido ainda", systemImage: "touchid")
                } description: {
                    Text("Quando um agente do Windows pedir um build, o pedido aparece aqui e o Touch ID abre por cima.")
                }
                .frame(maxWidth: .infinity, minHeight: 220)
            } else {
                Text("ÚLTIMOS").font(.caption.weight(.semibold)).foregroundStyle(.secondary)
                GlassEffectContainer(spacing: 10) {
                    VStack(spacing: 10) {
                        ForEach(records) { record in
                            RequestRow(record: record)
                                .transition(.move(edge: .top).combined(with: .opacity))
                        }
                    }
                }
            }
        }
    }
}

struct RequestRow: View {
    let record: GateRecord
    @State private var expanded = false

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Button {
                withAnimation(.smooth(duration: 0.3)) { expanded.toggle() }
            } label: {
                HStack(spacing: 12) {
                    PhaseBadge(phase: record.phase, size: 28)
                    VStack(alignment: .leading, spacing: 2) {
                        HStack(spacing: 6) {
                            Text(record.commandLine).font(.body.monospaced().bold())
                            Text("· \(record.request?.repo ?? record.channel)").bold()
                        }
                        Text(line).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                    }
                    Spacer(minLength: 8)
                    VStack(alignment: .trailing, spacing: 2) {
                        Text(RequestStyle.short(record)).font(.callout.weight(.semibold))
                            .foregroundStyle(RequestStyle.color(record.phase))
                        Text(Format.day(record.receivedAt)).font(.caption).foregroundStyle(.secondary)
                    }
                    Image(systemName: "chevron.right")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(.tertiary)
                        .rotationEffect(.degrees(expanded ? 90 : 0))
                }
                .contentShape(.rect)
            }
            .buttonStyle(.plain)

            if expanded {
                VStack(alignment: .leading, spacing: 12) {
                    RequestDetails(record: record)
                    if !record.log.isEmpty {
                        LogView(lines: record.log, maxHeight: 260)
                    }
                }
                .padding(.leading, 42)
                .transition(.opacity.combined(with: .move(edge: .top)))
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .glassEffect(in: .rect(cornerRadius: 16))
    }

    private var line: String {
        var parts = ["@\(record.from)"]
        if record.request?.repo != record.channel { parts.append("canal \(record.channel)") }
        if let task = record.request?.task { parts.append(task) }
        if let sha = record.request?.commit { parts.append(String(sha.prefix(10)) + (record.commit.map { " \($0.subject)" } ?? "")) }
        return parts.joined(separator: " · ")
    }
}

// MARK: - Words, colors and symbols per phase

enum RequestStyle {
    static func title(_ r: GateRecord) -> String {
        switch r.phase {
        case .checking, .waitingForFinger: "O Windows pede um build"
        case .authorizingAgent: "Agente novo pedindo build"
        case .building: "Rodando o build"
        case .passed: "Passou"
        case .failed: r.timedOut ? "Cortado por tempo" : "Falhou"
        case .refused: "Não rodou"
        case .interrupted: "Interrompido"
        }
    }

    static func subtitle(_ r: GateRecord) -> String {
        switch r.phase {
        case .checking: "Conferindo o pedido e trazendo o commit do Windows…"
        case .authorizingAgent: "Primeiro pedido de @\(r.from) neste canal: autorize o agente com o Touch ID"
        case .waitingForFinger: "Confira e aprove com o Touch ID"
        case .building: "No usuário kiwibuild"
        case .passed: "\(duration(r)) · a resposta já voltou pro agente"
        case .failed:
            if r.timedOut {
                "Passou do tempo da lista · a resposta já voltou pro agente"
            } else if let code = r.exitCode, let runner = BuildRunner.Code(rawValue: code) {
                "\(BuildGateService.runnerCodeText(runner)) · a resposta já voltou pro agente"
            } else {
                "Saída \(r.exitCode ?? -1) em \(duration(r)) · a resposta já voltou pro agente"
            }
        case .refused(let code): GateRecord.refusalText(code).capitalizedFirst + " · nada foi rodado"
        case .interrupted: "O app fechou no meio; o agente pode pedir de novo"
        }
    }

    /// The few words on the right of a row.
    static func short(_ r: GateRecord) -> String {
        switch r.phase {
        case .checking: "conferindo"
        case .authorizingAgent, .waitingForFinger: "esperando a digital"
        case .building: "rodando"
        case .passed: "passou · \(duration(r))"
        case .failed: r.timedOut ? "tempo esgotado" : "falhou · \(duration(r))"
        case .refused(let code): GateRecord.refusalText(code)
        case .interrupted: "interrompido"
        }
    }

    static func duration(_ r: GateRecord) -> String { Format.duration(r.durationSeconds ?? 0) }

    static func color(_ phase: GateRecord.Phase) -> Color {
        switch phase {
        case .checking: .blue
        case .authorizingAgent, .waitingForFinger: .pink
        case .building: .orange
        case .passed: .green
        case .failed: .red
        case .refused: .gray
        case .interrupted: .gray
        }
    }

    static func symbol(_ phase: GateRecord.Phase) -> String {
        switch phase {
        case .checking: "magnifyingglass"
        case .authorizingAgent: "person.badge.key.fill"
        case .waitingForFinger: "touchid"
        case .building: "gearshape.2.fill"
        case .passed: "checkmark"
        case .failed: "xmark"
        case .refused: "hand.raised.fill"
        case .interrupted: "exclamationmark"
        }
    }
}

extension String {
    var capitalizedFirst: String { prefix(1).uppercased() + dropFirst() }
}
