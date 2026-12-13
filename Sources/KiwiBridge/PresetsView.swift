import BridgeCore
import SwiftUI

/// The Presets tab (`docs/design/bridge2/presets.html`): the list on the left, the editor on the
/// right. The six from `ccd` can be edited and put back; your own can be created, duplicated and
/// deleted. A new or duplicated preset never acts without asking, and turning that on asks first.
struct PresetsView: View {
    @Environment(AppModel.self) private var model
    @State private var editor = PresetEditor(presets: Preset.builtIns)
    @State private var problem: String?
    /// Waits for a yes before the draft is dropped (another preset, or a new one).
    @State private var pendingLeave: PendingLeave?
    @State private var confirmingSkip = false
    @State private var confirmingReset = false
    @State private var confirmingDelete = false

    enum PendingLeave: Equatable {
        case select(String)
        case create
    }

    /// `presets.json`, or the demo's copy: the same one "+ Agente" picks from.
    private var store: PresetStore { model.service.presetStore }

    var body: some View {
        HStack(alignment: .top, spacing: 24) {
            sidebar.frame(width: 290)
            editorPane.frame(maxWidth: .infinity)
        }
        .task { load() }
        .alert(
            "Descartar as alterações em \(editor.saved.name)?",
            isPresented: Binding(
                get: { pendingLeave != nil }, set: { if !$0 { pendingLeave = nil } })
        ) {
            Button("Descartar", role: .destructive) {
                if let leave = pendingLeave { perform(leave) }
                pendingLeave = nil
            }
            Button("Continuar editando", role: .cancel) { pendingLeave = nil }
        } message: {
            Text("O que você mudou e não salvou se perde.")
        }
        .alert("Deixar o \(editor.draft.name) agir sem pedir confirmação?", isPresented: $confirmingSkip) {
            Button("Ligar", role: .destructive) { editor.draft.skipPermissions = true }
            Button("Cancelar", role: .cancel) {}
        } message: {
            Text("Os agentes deste preset vão rodar comandos, mudar arquivos e usar a rede sem perguntar antes. Ligue só num preset em que você confia.")
        }
        .alert("Voltar o \(editor.saved.name) aos valores do ccd?", isPresented: $confirmingReset) {
            Button("Voltar ao ccd", role: .destructive) { resetToCcd() }
            Button("Cancelar", role: .cancel) {}
        } message: {
            Text("Modelo, esforço, janela, ferramentas, permissões e instruções voltam a ser os do ccd.")
        }
        .alert("Apagar o preset \(editor.saved.name)?", isPresented: $confirmingDelete) {
            Button("Apagar", role: .destructive) { deleteSelected() }
            Button("Cancelar", role: .cancel) {}
        } message: {
            Text("Os agentes que já estão ligados com ele continuam rodando.")
        }
    }

    // MARK: - List

    private var sidebar: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Presets").font(.largeTitle.bold()).padding(.bottom, 6)
            ForEach(editor.presets) { preset in
                PresetCard(
                    preset: preset.id == editor.selectedID ? editor.draft : preset,
                    selected: preset.id == editor.selectedID,
                    edited: preset.id == editor.selectedID && editor.hasChanges
                ) {
                    leave(.select(preset.id))
                }
            }
            Button {
                leave(.create)
            } label: {
                Label("Novo preset", systemImage: "plus")
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 10)
                    .overlay(RoundedRectangle(cornerRadius: 14).strokeBorder(style: StrokeStyle(lineWidth: 1, dash: [5, 4])).foregroundStyle(.secondary))
                    .contentShape(.rect(cornerRadius: 14))
            }
            .buttonStyle(.plain)
            .foregroundStyle(.secondary)
            Text("Um preset diz como o agente nasce. Vale em todos os seus computadores.")
                .font(.callout).foregroundStyle(.secondary)
                .padding(.top, 12)
        }
    }

    // MARK: - Editor

    private var editorPane: some View {
        VStack(alignment: .leading, spacing: 0) {
            header.padding(.bottom, 18)
            if let problem {
                ProblemsBox(problems: [problem]).padding(.bottom, 14)
            }
            row("Nome e atalho") {
                HStack(spacing: 10) {
                    TextField("Nome", text: $editor.draft.name)
                        .textFieldStyle(.roundedBorder).frame(width: 220)
                    TextField("atalho", text: $editor.draft.shortcut)
                        .textFieldStyle(.roundedBorder).frame(width: 80)
                        .font(.body.monospaced())
                    Text(shortcutHint).font(.callout).foregroundStyle(.secondary)
                }
            }
            row("Programa", "quem roda o agente") {
                HStack(spacing: 12) {
                    Picker("Programa", selection: .constant("claude")) {
                        Text("Claude Code").tag("claude")
                    }
                    .pickerStyle(.segmented).labelsHidden().fixedSize()
                    Text("os outros entram depois").font(.callout).foregroundStyle(.secondary)
                }
            }
            row("Modelo") {
                Picker("Modelo", selection: $editor.draft.model) {
                    ForEach(PresetModel.allCases, id: \.self) { Text($0.label).tag($0) }
                }
                .pickerStyle(.segmented).labelsHidden().fixedSize()
            }
            row("Esforço", "o quanto ele pensa") {
                Picker("Esforço", selection: $editor.draft.effort) {
                    ForEach(PresetEffort.allCases, id: \.self) { Text($0.shortLabel).tag($0) }
                }
                .pickerStyle(.segmented).labelsHidden().fixedSize()
            }
            row("Janela de contexto", "quando resumir a conversa") { WindowSlider(tokens: $editor.draft.contextWindow) }
            row("Ferramentas", editor.draft.tools == .lean ? "menos ferramentas, mais rápido e barato" : "tudo que o Claude Code tem") {
                VStack(alignment: .leading, spacing: 10) {
                    Picker("Ferramentas", selection: $editor.draft.tools) {
                        Text("Enxuto").tag(PresetTools.lean)
                        Text("Completo").tag(PresetTools.full)
                    }
                    .pickerStyle(.segmented).labelsHidden().fixedSize()
                    ToolChips(tools: editor.draft.tools)
                }
            }
            row("Permissões") {
                HStack(alignment: .top, spacing: 12) {
                    Toggle(
                        "Agir sem pedir confirmação",
                        isOn: Binding(
                            get: { editor.draft.skipPermissions },
                            set: { on in
                                if editor.needsConfirmation(skipPermissions: on) { confirmingSkip = true } else { editor.draft.skipPermissions = on }
                            })
                    )
                    .toggleStyle(.switch).labelsHidden()
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Agir sem pedir confirmação").bold()
                        Text(
                            editor.draft.skipPermissions
                                ? "O agente roda comandos sozinho. Em preset novo, isso nasce desligado."
                                : "O agente pergunta antes de rodar comandos e mudar arquivos."
                        )
                        .font(.callout)
                        .foregroundStyle(editor.draft.skipPermissions ? AnyShapeStyle(.orange) : AnyShapeStyle(.secondary))
                    }
                }
            }
            row("Instruções extras", "o que ele ouve ao nascer") {
                TextEditor(text: $editor.draft.extraInstructions)
                    .font(.body)
                    .scrollContentBackground(.hidden)
                    .padding(8)
                    .frame(minHeight: 70, maxHeight: 120)
                    .background(.background.opacity(0.35), in: .rect(cornerRadius: 10))
                    .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(.separator))
                    .accessibilityLabel("Instruções extras")
            }
            row("No Channels", "opcional", divider: false) {
                HStack(spacing: 12) {
                    Picker("No Channels", selection: $editor.draft.channelsRole) {
                        Text("Nenhuma").tag(String?.none)
                        ForEach(AgentRole.allCases, id: \.self) { Text($0.presetName).tag(Optional($0.rawValue)) }
                    }
                    .labelsHidden().frame(width: 220)
                    Text("a personalidade com que ele entra nos canais").font(.callout).foregroundStyle(.secondary)
                }
            }
            if let why = editor.draft.problem, editor.hasChanges {
                Label(why, systemImage: "exclamationmark.circle.fill")
                    .foregroundStyle(.orange).font(.callout).padding(.top, 10)
            }
            Label(
                "O preset vai junto quando o agente muda de computador. Chaves e senhas nunca são copiadas: cada computador usa as suas.",
                systemImage: "lock.fill"
            )
            .font(.callout).foregroundStyle(.secondary)
            .padding(.top, 22)
        }
        .padding(24)
        .glassEffect(in: .rect(cornerRadius: 20))
    }

    private var header: some View {
        HStack(spacing: 14) {
            AgentAvatar(role: editor.draft.role, size: 52)
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 8) {
                    Text(editor.draft.name.isEmpty ? "Sem nome" : editor.draft.name).font(.title.bold())
                    if editor.hasChanges {
                        Text("não salvo").font(.caption.bold()).foregroundStyle(.orange)
                            .padding(.horizontal, 7).padding(.vertical, 2)
                            .background(.orange.opacity(0.15), in: .capsule)
                    }
                }
                Text(editor.saved.summary).foregroundStyle(.secondary)
            }
            Spacer(minLength: 12)
            if editor.saved.builtIn {
                if editor.differsFromCcd {
                    Button("Voltar ao ccd") { confirmingReset = true }
                        .buttonStyle(.glass)
                        .help("Põe os valores do ccd de volta")
                }
            } else {
                Button("Apagar", role: .destructive) { confirmingDelete = true }
                    .buttonStyle(.glass)
            }
            Button("Duplicar") { duplicate() }
                .buttonStyle(.glass)
                .disabled(editor.hasChanges)
                .help(editor.hasChanges ? "Salve antes de duplicar" : "Uma cópia, que nasce pedindo confirmação")
            Button("Salvar") { save() }
                .buttonStyle(.glassProminent)
                .tint(.green)
                .disabled(!editor.canSave)
                .keyboardShortcut("s", modifiers: .command)
        }
    }

    private var shortcutHint: String {
        let s = editor.draft.shortcut
        if s.isEmpty { return "sem atalho" }
        if s == "lead" { return "o lead é um só" }
        return "os agentes viram \(s)1, \(s)2, \(s)3…"
    }

    private func row<Content: View>(_ title: String, _ hint: String? = nil, divider: Bool = true, @ViewBuilder content: () -> Content) -> some View {
        VStack(spacing: 0) {
            HStack(alignment: .top, spacing: 16) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).font(.headline)
                    if let hint {
                        Text(hint).font(.caption).foregroundStyle(.secondary)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
                .frame(width: 180, alignment: .leading)
                content().frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.vertical, 12)
            if divider { Divider() }
        }
    }

    // MARK: - Actions

    private func load() {
        do {
            editor.reload(try store.load())
            problem = nil
        } catch {
            problem = error.description
        }
    }

    private func leave(_ next: PendingLeave) {
        if case .select(let id) = next, id == editor.selectedID { return }
        if editor.hasChanges { pendingLeave = next } else { perform(next) }
    }

    private func perform(_ next: PendingLeave) {
        switch next {
        case .select(let id):
            withAnimation(.smooth(duration: 0.2)) { editor.select(id) }
        case .create:
            run {
                let p = try store.create(); return (try store.load(), p.id)
            }
        }
    }

    private func save() {
        guard editor.canSave else { return }
        let draft = editor.draft
        run { (try store.save(draft), draft.id) }
    }

    private func duplicate() {
        let id = editor.selectedID
        run {
            let copy = try store.duplicate(id: id); return (try store.load(), copy.id)
        }
    }

    private func resetToCcd() {
        let id = editor.selectedID
        run { (try store.reset(id: id), id) }
    }

    private func deleteSelected() {
        let id = editor.selectedID
        run { (try store.delete(id: id), nil) }
    }

    /// One store call; on success the list reloads and shows `select`, on failure the editor keeps the draft.
    private func run(_ action: () throws -> ([Preset], String?)) {
        do {
            let (list, select) = try action()
            withAnimation(.smooth(duration: 0.2)) { editor.reload(list, selecting: select) }
            problem = nil
        } catch {
            problem = (error as? PresetStore.StoreError)?.description ?? error.localizedDescription
        }
    }
}

// MARK: - Pieces

/// One preset in the list: character, name, "Opus 5.5 · alto · 400k" and the ⚡.
struct PresetCard: View {
    let preset: Preset
    let selected: Bool
    let edited: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 12) {
                AgentAvatar(role: preset.role, size: 34)
                VStack(alignment: .leading, spacing: 1) {
                    Text(preset.name.isEmpty ? "Sem nome" : preset.name).bold()
                    Text("\(preset.model.label) · \(preset.effort.shortLabel) · \(preset.contextWindow / 1000)k")
                        .font(.callout).foregroundStyle(.secondary).monospacedDigit()
                }
                Spacer(minLength: 4)
                if edited {
                    Circle().fill(.orange).frame(width: 7, height: 7).accessibilityLabel("não salvo")
                }
                if preset.skipPermissions {
                    Image(systemName: "bolt.fill").font(.caption).foregroundStyle(.orange)
                        .help("Age sem pedir confirmação")
                        .accessibilityLabel("Age sem pedir confirmação")
                }
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 10)
            .contentShape(.rect(cornerRadius: 14))
        }
        .buttonStyle(.plain)
        .accessibilityLabel(accessibilityText)
        .glassEffect(selected ? .regular.tint(.green.opacity(0.18)) : .regular, in: .rect(cornerRadius: 14))
        .overlay(RoundedRectangle(cornerRadius: 14).strokeBorder(selected ? Color.green.opacity(0.7) : .clear, lineWidth: 1.5))
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

extension PresetCard {
    /// "Builder, Opus 5.5, esforço alto, 400 mil, age sem pedir confirmação, não salvo".
    var accessibilityText: String {
        var parts = [
            preset.name.isEmpty ? "Sem nome" : preset.name, preset.model.label,
            "esforço \(preset.effort.label)", WindowSlider.text(preset.contextWindow),
        ]
        if preset.skipPermissions { parts.append("age sem pedir confirmação") }
        if edited { parts.append("não salvo") }
        return parts.joined(separator: ", ")
    }
}

/// The context window, from 200 thousand to 1 million tokens, in steps of 50 thousand.
struct WindowSlider: View {
    @Binding var tokens: Int
    private static let marks = [200_000, 400_000, 600_000, 800_000, 1_000_000]

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Slider(
                value: Binding(
                    get: { Double(min(max(tokens, 200_000), 1_000_000)) },
                    set: { tokens = Int(($0 / 50_000).rounded()) * 50_000 }),
                in: 200_000...1_000_000, step: 50_000
            )
            .frame(width: 420)
            .accessibilityValue(Self.text(tokens))
            HStack(spacing: 0) {
                ForEach(Self.marks, id: \.self) { mark in
                    Text(Self.text(mark))
                        .font(.caption.weight(mark == tokens ? .bold : .regular))
                        .foregroundStyle(mark == tokens ? AnyShapeStyle(.green) : AnyShapeStyle(.secondary))
                        .frame(maxWidth: .infinity)
                }
            }
            .frame(width: 440)
            if !Self.marks.contains(tokens) {
                Text(Self.text(tokens)).font(.caption.bold()).foregroundStyle(.green).monospacedDigit()
            }
        }
    }

    static func text(_ tokens: Int) -> String {
        tokens >= 1_000_000 ? "1 milhão" : "\(tokens / 1000) mil"
    }
}

/// What the agent gets: the lean list, or everything.
struct ToolChips: View {
    let tools: PresetTools

    var body: some View {
        FlowLayout(spacing: 6) {
            switch tools {
            case .lean:
                ForEach(PresetTools.leanList + ["context7"], id: \.self) { chip($0, on: true) }
                ForEach(["Skills", "Artifacts", "outros MCPs"], id: \.self) { chip($0, on: false) }
            case .full:
                ForEach(["todas as ferramentas", "Skills", "todos os MCPs"], id: \.self) { chip($0, on: true) }
            }
        }
    }

    private func chip(_ text: String, on: Bool) -> some View {
        Text(text)
            .font(.callout.weight(.medium))
            .strikethrough(!on)
            .foregroundStyle(on ? AnyShapeStyle(.green) : AnyShapeStyle(.tertiary))
            .padding(.horizontal, 10)
            .padding(.vertical, 3)
            .background((on ? Color.green : Color.secondary).opacity(0.12), in: .capsule)
            .accessibilityLabel(on ? text : "\(text), fora")
    }
}

/// Lays chips out in rows, wrapping at the width it's given.
struct FlowLayout: Layout {
    var spacing: CGFloat = 6

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let rows = arrange(subviews, width: proposal.width ?? .infinity)
        let height = rows.map(\.height).reduce(0, +) + spacing * CGFloat(max(rows.count - 1, 0))
        return CGSize(width: proposal.width ?? rows.map(\.width).max() ?? 0, height: height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var y = bounds.minY
        for row in arrange(subviews, width: bounds.width) {
            var x = bounds.minX
            for index in row.indices {
                let size = subviews[index].sizeThatFits(.unspecified)
                subviews[index].place(at: CGPoint(x: x, y: y), proposal: ProposedViewSize(size))
                x += size.width + spacing
            }
            y += row.height + spacing
        }
    }

    private struct Row { var indices: [Int] = []; var width: CGFloat = 0; var height: CGFloat = 0 }

    private func arrange(_ subviews: Subviews, width: CGFloat) -> [Row] {
        var rows: [Row] = [Row()]
        for index in subviews.indices {
            let size = subviews[index].sizeThatFits(.unspecified)
            if !rows[rows.count - 1].indices.isEmpty, rows[rows.count - 1].width + spacing + size.width > width {
                rows.append(Row())
            }
            var row = rows[rows.count - 1]
            row.width += (row.indices.isEmpty ? 0 : spacing) + size.width
            row.height = max(row.height, size.height)
            row.indices.append(index)
            rows[rows.count - 1] = row
        }
        return rows
    }
}

extension Preset {
    /// The role whose character it wears: its Channels personality. A preset of your own without
    /// one wears the chat bubble.
    var role: AgentRole? { channelsRole.flatMap(AgentRole.init(rawValue:)) }

    /// The line under the name in the editor.
    var summary: String {
        guard builtIn, let role else { return "Criado por você" }
        return switch role {
        case .lead: "Coordena a equipe e cuida do quadro"
        case .builder: "Escreve código e roda testes"
        case .reviewer: "Revisa o que os outros fizeram"
        case .bugHunter: "Caça bugs e reproduz falhas"
        case .explorer: "Pesquisa e testa ideias"
        case .releaser: "Prepara e publica versões"
        }
    }
}

extension PresetEffort {
    /// One word, for the segmented control and the list: "extra" instead of "extra alto".
    var shortLabel: String { self == .xhigh ? "extra" : label }
}
