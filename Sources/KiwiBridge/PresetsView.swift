import BridgeCore
import SwiftUI

enum PresetsRoom {
    static func isTight(width: Double?, textScale: Double) -> Bool {
        guard let width else { return false }
        return width < 620 + 300 * textScale
    }
}

struct PresetsView: View {
    @Bindable var model: AppModel
    @State private var problem: String?
    @State private var pendingLeave: PendingLeave?
    @State private var confirmingSkip = false
    @State private var confirmingReset = false
    @State private var confirmingDelete = false

    enum PendingLeave: Equatable {
        case select(String)
        case create
    }

    @State private var width: Double?
    @Environment(\.textScale) private var textScale

    private var store: PresetStore { model.service.presetStore }

    private var isTight: Bool { PresetsRoom.isTight(width: width, textScale: textScale) }

    private var editor: PresetEditor {
        get { model.presetEditor }
        nonmutating set { model.presetEditor = newValue }
    }

    var body: some View {
        HStack(alignment: .top, spacing: 24) {
            sidebar.frame(width: isTight ? 230 : 290)
            editorPane.frame(maxWidth: .infinity)
        }
        .frame(minWidth: 0, maxWidth: .infinity, alignment: .leading)
        .onGeometryChange(for: Double.self) {
            $0.size.width
        } action: {
            width = $0
        }
        .task {
            load()
            await model.refreshModels()
        }
        .alert(
            Words.PresetAsks.discardIn(name: editor.saved.name),
            isPresented: Binding(
                get: { pendingLeave != nil }, set: { if !$0 { pendingLeave = nil } })
        ) {
            Button(Words.PresetButtons.discard, role: .destructive) {
                if let leave = pendingLeave { perform(leave) }
                pendingLeave = nil
            }
            Button(Words.PresetButtons.keepEditing, role: .cancel) { pendingLeave = nil }
        } message: {
            Text(Words.PresetAsks.discardSays)
        }
        .alert(Words.PresetAsks.skip(name: editor.draft.name), isPresented: $confirmingSkip) {
            Button(Words.PresetButtons.turnOn, role: .destructive) { editor.draft.skipPermissions = true }
            Button(Words.Buttons.cancel, role: .cancel) {}
        } message: {
            Text(Words.PresetAsks.skipSays)
        }
        .alert(Words.PresetAsks.reset(name: editor.saved.name), isPresented: $confirmingReset) {
            Button(Words.PresetButtons.reset, role: .destructive) { resetToCcd() }
            Button(Words.Buttons.cancel, role: .cancel) {}
        } message: {
            Text(Words.PresetAsks.resetSays)
        }
        .alert(Words.PresetAsks.delete(name: editor.saved.name), isPresented: $confirmingDelete) {
            Button(Words.PresetButtons.delete, role: .destructive) { deleteSelected() }
            Button(Words.Buttons.cancel, role: .cancel) {}
        } message: {
            Text(Words.PresetAsks.deleteSays)
        }
    }

    private var sidebar: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Presets").scaledFont(.largeTitle) { $0.bold() }.padding(.bottom, 6)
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
                Label(Words.PresetsPage.newOne, systemImage: "plus")
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 10)
                    .overlay(RoundedRectangle(cornerRadius: 14).strokeBorder(style: StrokeStyle(lineWidth: 1, dash: [5, 4])).foregroundStyle(.pageText))
                    .contentShape(.rect(cornerRadius: 14))
            }
            .buttonStyle(.plain)
            .foregroundStyle(.pageText)
            Text(Words.PresetsPage.line)
                .scaledFont(.callout).foregroundStyle(.pageText)
                .padding(.top, 12)
        }
    }

    private var editorPane: some View {
        VStack(alignment: .leading, spacing: 0) {
            header.padding(.bottom, 18)
            if let problem {
                ProblemsBox(problems: [problem]).padding(.bottom, 14)
            }
            row(Words.PresetFields.nameAndShortcut) {
                HStack(spacing: 10) {
                    TextField(Words.PresetFields.name, text: $model.presetEditor.draft.name)
                        .textFieldStyle(.roundedBorder).frame(width: 220)
                    TextField(Words.PresetBits.shortcutHint, text: $model.presetEditor.draft.shortcut)
                        .textFieldStyle(.roundedBorder).frame(width: 80)
                        .scaledFont(.body) { $0.monospaced() }
                    Text(shortcutHint).scaledFont(.callout).foregroundStyle(.quietText)
                }
            }
            row(Words.PresetFields.program, Words.PresetHints.program) {
                HStack(spacing: 12) {
                    Picker(Words.PresetFields.program, selection: .constant("claude")) {
                        Text("Claude Code").tag("claude")
                    }
                    .pickerStyle(.segmented).labelsHidden().fixedSize().themeAccent()
                    Text(Words.PresetFields.othersLater).scaledFont(.callout).foregroundStyle(.quietText)
                }
            }
            row(Words.PresetFields.model) {
                VStack(alignment: .leading, spacing: 8) {
                    Picker(Words.PresetFields.model, selection: $model.presetEditor.draft.model) {
                        ForEach(model.models.models) { Text($0.label).tag($0.family) }
                    }
                    .pickerStyle(.segmented).labelsHidden().fixedSize().themeAccent()
                    if let gone = model.models.problem(editor.draft.model) {
                        Label(gone, systemImage: "exclamationmark.triangle.fill")
                            .foregroundStyle(.decideText).scaledFont(.callout)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
            }
            row(Words.PresetFields.effort, Words.PresetHints.effort) {
                Picker(Words.PresetFields.effort, selection: $model.presetEditor.draft.effort) {
                    ForEach(model.models.efforts(editor.draft.model, keeping: editor.draft.effort), id: \.self) { Text($0.shortLabel).tag($0) }
                }
                .pickerStyle(.segmented).labelsHidden().fixedSize().themeAccent()
            }
            row(Words.PresetFields.window, Words.PresetHints.window) { WindowSlider(tokens: $model.presetEditor.draft.contextWindow) }
            row(Words.PresetFields.tools, editor.draft.tools == .lean ? Words.PresetFields.leanHint : Words.PresetFields.fullHint) {
                VStack(alignment: .leading, spacing: 10) {
                    Picker(Words.PresetFields.tools, selection: $model.presetEditor.draft.tools) {
                        Text(Words.PresetFields.lean).tag(PresetTools.lean)
                        Text(Words.PresetFields.full).tag(PresetTools.full)
                    }
                    .pickerStyle(.segmented).labelsHidden().fixedSize().themeAccent()
                    ToolChips(tools: editor.draft.tools)
                }
            }
            row(Words.PresetFields.permissions) {
                HStack(alignment: .top, spacing: 12) {
                    Toggle(
                        Words.PresetSkip.name,
                        isOn: Binding(
                            get: { editor.draft.skipPermissions },
                            set: { on in
                                if editor.needsConfirmation(skipPermissions: on) { confirmingSkip = true } else { editor.draft.skipPermissions = on }
                            })
                    )
                    .toggleStyle(.switch).labelsHidden()
                    choiceText(
                        Words.PresetSkip.name,
                        editor.draft.skipPermissions
                            ? Words.PresetSkip.on
                            : Words.PresetSkip.off,
                        warns: editor.draft.skipPermissions)
                }
            }
            .id("permissions")
            row(Words.PresetFields.outside, Words.PresetFields.outsideHint) {
                HStack(alignment: .top, spacing: 12) {
                    Toggle(
                        ReadOutsideTexts.name,
                        isOn: Binding(
                            get: { editor.draft.readOutside || editor.draft.skipPermissions }, set: { editor.draft.readOutside = $0 })
                    )
                    .toggleStyle(.switch).labelsHidden()
                    .disabled(editor.draft.skipPermissions)
                    choiceText(ReadOutsideTexts.name, ReadOutsideTexts.says(editor.draft))
                }
            }
            row(Words.PresetBits.fromOutside, Words.PresetBits.others) {
                HStack(alignment: .top, spacing: 12) {
                    Toggle(EloSessionTexts.presetSwitch, isOn: $model.presetEditor.draft.opensElsewhere)
                        .toggleStyle(.switch).labelsHidden()
                    VStack(alignment: .leading, spacing: 8) {
                        choiceText(EloSessionTexts.presetSwitch, EloSessionTexts.says(editor.draft))
                        if editor.draft.opensOnlyFromHome {
                            GrowingButton(EloSessionTexts.presetAlsoOthers) { editor.draft.openFromOthers = true }.buttonStyle(.glass)
                        }
                    }
                }
            }
            row(Words.PresetFields.instructions, Words.PresetHints.instructions) {
                TextEditor(text: $model.presetEditor.draft.extraInstructions)
                    .scaledFont(.body)
                    .scrollContentBackground(.hidden)
                    .padding(8)
                    .frame(minHeight: 70, maxHeight: 120)
                    .background(.background.opacity(0.35), in: .rect(cornerRadius: 10))
                    .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(.separator))
                    .accessibilityLabel(Words.PresetFields.instructions)
            }
            row(Words.PresetFields.character, Words.PresetHints.optional, divider: false) {
                HStack(spacing: 12) {
                    Picker(Words.PresetFields.character, selection: $model.presetEditor.draft.role) {
                        Text(Words.PresetFields.noCharacter).tag(String?.none)
                        ForEach(AgentRole.allCases, id: \.self) { Text($0.presetName).tag(Optional($0.rawValue)) }
                    }
                    .labelsHidden().fixedSize()
                    Text(Words.PresetFields.characterHint).scaledFont(.callout).foregroundStyle(.quietText).fixedSize(horizontal: false, vertical: true)
                }
            }
            if let why = editor.draft.problem, editor.hasChanges {
                Label(why, systemImage: "exclamationmark.circle.fill")
                    .foregroundStyle(.decideText).scaledFont(.callout).padding(.top, 10)
            }
            Label(
                Words.PresetFields.keys,
                systemImage: "lock.fill"
            )
            .scaledFont(.callout).foregroundStyle(.quietText)
            .padding(.top, 22)
        }
        .padding(24)
        .cardGlass(in: .rect(cornerRadius: 20))
    }

    private var header: some View {
        HStack(spacing: 14) {
            AgentAvatar(role: editor.draft.character, size: 52)
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 8) {
                    Text(editor.draft.name.isEmpty ? Words.PresetsPage.unnamed : editor.draft.name).scaledFont(.title) { $0.bold() }
                    if editor.hasChanges {
                        Text(Words.PresetsPage.unsaved).scaledFont(.caption) { $0.bold() }.foregroundStyle(.decideText)
                            .padding(.horizontal, 7).padding(.vertical, 2)
                            .background(.decide.opacity(0.15), in: .capsule)
                    }
                }
                Text(editor.saved.summary).foregroundStyle(.quietText).fixedSize(horizontal: false, vertical: true)
            }
            Spacer(minLength: 12)
            if editor.saved.builtIn {
                if editor.differsFromCcd {
                    Button(Words.PresetButtons.reset) { confirmingReset = true }
                        .buttonStyle(.glass)
                        .help(Words.PresetButtons.resetHint)
                }
            } else {
                Button(Words.PresetButtons.delete, role: .destructive) { confirmingDelete = true }
                    .buttonStyle(.glass)
            }
            Button(Words.PresetButtons.duplicate) { duplicate() }
                .buttonStyle(.glass)
                .disabled(editor.hasChanges)
                .help(editor.hasChanges ? Words.PresetButtons.saveFirst : Words.PresetButtons.copyHint)
            Button(Words.PresetButtons.save) { save() }
                .buttonStyle(.filled(.live))
                .disabled(!editor.canSave)
                .keyboardShortcut("s", modifiers: .command)
        }
    }

    private var shortcutHint: String {
        let s = editor.draft.shortcut
        if s.isEmpty { return Words.PresetBits.noShortcut }
        if s == "lead" { return Words.PresetsPage.oneLead }
        return Words.PresetsPage.turnInto(name: s)
    }

    private func choiceText(_ name: String, _ says: String, warns: Bool = false) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(name).bold()
            Text(says)
                .scaledFont(.callout)
                .foregroundStyle(warns ? AnyShapeStyle(.decideText) : AnyShapeStyle(.quietText))
        }
        .fixedSize(horizontal: false, vertical: true)
    }

    private func row<Content: View>(_ title: String, _ hint: String? = nil, divider: Bool = true, @ViewBuilder content: () -> Content) -> some View {
        VStack(spacing: 0) {
            let layout = isTight ? AnyLayout(VStackLayout(alignment: .leading, spacing: 8)) : AnyLayout(HStackLayout(alignment: .top, spacing: 16))
            layout {
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).scaledFont(.headline)
                    if let hint {
                        Text(hint).scaledFont(.caption).foregroundStyle(.quietText)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
                .frame(width: isTight ? nil : 180, alignment: .leading)
                content().frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.vertical, 12)
            if divider { ThemeLine() }
        }
    }

    private func load() {
        do {
            editor.refresh(try store.load())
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

struct PresetCard: View {
    @Environment(\.palette) private var palette
    @Environment(AppModel.self) private var model
    let preset: Preset
    let selected: Bool
    let edited: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 12) {
                AgentAvatar(role: preset.character, size: 34)
                VStack(alignment: .leading, spacing: 1) {
                    Text(preset.name.isEmpty ? Words.PresetsPage.unnamed : preset.name).bold()
                    Text("\(model.models.label(preset.model)) · \(preset.effort.shortLabel) · \(WindowSlider.text(preset.contextWindow))")
                        .scaledFont(.callout).foregroundStyle(.quietText).monospacedDigit()
                }
                Spacer(minLength: 4)
                if edited {
                    Circle().fill(.decide).frame(width: 7, height: 7).accessibilityLabel(Words.PresetsPage.unsaved)
                }
                if preset.opensElsewhere {
                    Image(systemName: preset.opensOnlyFromHome ? "pc" : "network").scaledFont(.caption).foregroundStyle(.quietText)
                        .help(EloSessionTexts.presetSwitch)
                        .accessibilityLabel(EloSessionTexts.presetSwitch)
                }
                if preset.skipPermissions {
                    Image(systemName: "bolt.fill").scaledFont(.caption).foregroundStyle(.decide)
                        .help(Words.PresetsPage.skips)
                        .accessibilityLabel(Words.PresetsPage.skips)
                }
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 10)
            .contentShape(.rect(cornerRadius: 14))
        }
        .buttonStyle(.plain)
        .accessibilityLabel(accessibilityText)
        .glassEffect(selected ? .regular.tint(accent.opacity(0.18)) : palette.glass, in: .rect(cornerRadius: 14))
        .overlay(RoundedRectangle(cornerRadius: 14).strokeBorder(selected ? accent.opacity(0.7) : .clear, lineWidth: 1.5))
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

extension PresetCard {
    var accent: Color { palette.accent ?? .accentColor }

    var accessibilityText: String {
        var parts = [
            preset.name.isEmpty ? Words.PresetsPage.unnamed : preset.name, model.models.label(preset.model),
            Words.PresetsPage.effortOf(effort: preset.effort.label), WindowSlider.text(preset.contextWindow),
        ]
        if preset.skipPermissions { parts.append(Words.PresetsPage.skipsToo) }
        if preset.opensElsewhere { parts.append(EloSessionTexts.presetSwitch.lowercased()) }
        if edited { parts.append(Words.PresetsPage.unsaved) }
        return parts.joined(separator: ", ")
    }
}

struct WindowSlider: View {
    @Environment(\.palette) private var palette
    @Binding var tokens: Int
    private static let marks = [200_000, 400_000, 600_000, 800_000, 1_000_000]

    private var accent: Color { palette.accent ?? .accentColor }

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Slider(
                value: Binding(
                    get: { Double(min(max(tokens, 200_000), 1_000_000)) },
                    set: { tokens = Int(($0 / 50_000).rounded()) * 50_000 }),
                in: 200_000...1_000_000, step: 50_000
            )
            .padding(.trailing, 20)
            .accessibilityValue(Self.text(tokens))
            HStack(spacing: 0) {
                ForEach(Self.marks, id: \.self) { mark in
                    Text(Self.text(mark))
                        .scaledFont(.caption) { [bold = mark == tokens] in $0.weight(bold ? .bold : .regular) }
                        .foregroundStyle(mark == tokens ? AnyShapeStyle(.primary) : AnyShapeStyle(.quietText))
                        .frame(maxWidth: .infinity)
                }
            }
            if !Self.marks.contains(tokens) {
                Text(Self.text(tokens)).scaledFont(.caption) { $0.bold() }.foregroundStyle(.primary).monospacedDigit()
            }
        }
        .frame(minWidth: 300, maxWidth: 440)
    }

    static func text(_ tokens: Int) -> String {
        tokens >= 1_000_000 ? Words.PresetBits.million : Words.PresetBits.thousands(tokens: String(tokens / 1000))
    }
}

struct ToolChips: View {
    let tools: PresetTools

    var body: some View {
        FlowLayout(spacing: 6) {
            switch tools {
            case .lean:
                ForEach(PresetTools.leanList + ["context7"], id: \.self) { PresetChip(text: $0, on: true) }
                ForEach(["Skills", "Artifacts", Words.PresetFields.otherMcps], id: \.self) { PresetChip(text: $0, on: false) }
            case .full:
                ForEach([Words.PresetHints.allTools, "Skills", Words.PresetFields.allMcps], id: \.self) { PresetChip(text: $0, on: true) }
            }
        }
    }
}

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
    var character: AgentRole? { role.flatMap(AgentRole.init(rawValue:)) }

    var summary: String {
        guard builtIn, let character else { return Words.PresetRoles.yours }
        return switch character {
        case .lead: Words.PresetRoles.lead
        case .builder: Words.PresetRoles.builder
        case .reviewer: Words.PresetRoles.reviewer
        case .bugHunter: Words.PresetRoles.bugHunter
        case .explorer: Words.PresetRoles.explorer
        case .releaser: Words.PresetRoles.releaser
        }
    }
}

extension PresetEffort {
    var shortLabel: String { self == .xhigh ? Words.PresetEfforts.extra : label }
}

struct PresetChip: View {
    let text: String
    let on: Bool

    var body: some View {
        Text(text)
            .scaledFont(.callout) { $0.weight(.medium) }
            .strikethrough(!on)
            .foregroundStyle(on ? AnyShapeStyle(.liveText) : AnyShapeStyle(.quietText))
            .padding(.horizontal, 10)
            .padding(.vertical, 3)
            .background(on ? AnyShapeStyle(.live.opacity(0.12)) : AnyShapeStyle(Color.secondary.opacity(0.12)), in: .capsule)
            .accessibilityLabel(on ? text : text + Words.PresetsPage.butNot)
    }
}
