import AppKit
import BridgeCore
import SwiftUI

/// "+ Agente" on the Mac (`docs/design/bridge2/novo-agente.html`): pick a preset and a project, and the
/// agent opens in a new Rex tab of that project's session. The Bridge shows the tab; it doesn't become one.
struct AddAgentSheet: View {
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss

    @State private var presets: [Preset] = []
    @State private var presetProblem: String?
    @State private var presetID = Preset.builtIns[1].id
    @State private var folder = ""
    @State private var tab = ""
    @State private var starting = false
    @State private var failure: String?

    private var preset: Preset? { presets.first { $0.id == presetID } }

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            VStack(alignment: .leading, spacing: 4) {
                Text("Novo agente no Mac").font(.title2.bold())
                Text("Abre numa aba nova do Rex, na sessão do projeto.").foregroundStyle(.secondary)
            }

            Form {
                Picker("Preset", selection: $presetID) {
                    ForEach(presets) { p in
                        Text(p.skipPermissions ? "\(p.name)  ⚡" : p.name).tag(p.id)
                    }
                }
                if let preset {
                    LabeledContent("Começa com") {
                        Text("\(preset.model.label) · esforço \(preset.effort.label) · janela \(Format.tokens(preset.contextWindow))")
                            .foregroundStyle(.secondary)
                    }
                    if preset.skipPermissions {
                        LabeledContent("") {
                            Label("Age sem pedir confirmação", systemImage: "bolt.fill")
                                .font(.callout)
                                .foregroundStyle(.orange)
                        }
                    }
                }
                LabeledContent("Projeto") {
                    HStack {
                        TextField("", text: $folder, prompt: Text("/caminho/do/projeto"))
                            .textFieldStyle(.roundedBorder)
                            .font(.callout.monospaced())
                        if !recentFolders.isEmpty {
                            Menu {
                                ForEach(recentFolders, id: \.self) { f in
                                    Button(Format.homeRelative(f)) { folder = f }
                                }
                            } label: {
                                Image(systemName: "clock.arrow.circlepath")
                            }
                            .menuStyle(.borderlessButton)
                            .fixedSize()
                            .help("Projetos com agentes rodando agora neste Mac")
                        }
                        Button("Escolher…", action: chooseFolder)
                    }
                }
                LabeledContent("Aba do Rex") {
                    TextField("", text: $tab, prompt: Text(tabPrompt))
                        .textFieldStyle(.roundedBorder)
                        .frame(width: 160)
                }
            }
            .formStyle(.columns)

            if let problem = presetProblem ?? failure {
                Label(problem, systemImage: "exclamationmark.triangle.fill")
                    .foregroundStyle(.orange)
                    .fixedSize(horizontal: false, vertical: true)
            }

            HStack {
                Spacer()
                Button("Cancelar", role: .cancel) { dismiss() }
                    .keyboardShortcut(.cancelAction)
                Button {
                    start()
                } label: {
                    if starting {
                        ProgressView().controlSize(.small).padding(.horizontal, 12)
                    } else {
                        Text("Ligar")
                    }
                }
                .buttonStyle(.glassProminent)
                .keyboardShortcut(.defaultAction)
                .disabled(starting || preset == nil || folder.trimmingCharacters(in: .whitespaces).isEmpty)
            }
        }
        .padding(24)
        .frame(width: 560)
        .task {
            let loaded = model.loadPresets()
            presets = loaded.presets
            presetProblem = loaded.problem
            if !presets.contains(where: { $0.id == presetID }), let first = presets.first { presetID = first.id }
            if folder.isEmpty, let recent = recentFolders.first { folder = recent }
        }
    }

    /// The folders the Mac's agents run in now, most used first.
    private var recentFolders: [String] {
        let all = (model.macAgents?.agents ?? []).map(\.cwd).filter { !$0.isEmpty }
        let counts = Dictionary(all.map { ($0, 1) }, uniquingKeysWith: +)
        return counts.keys.sorted { (counts[$0]!, $1) > (counts[$1]!, $0) }
    }

    private var tabPrompt: String {
        guard let preset else { return "automático" }
        let taken = (model.macAgents?.agents ?? []).filter { $0.cwd == folder }.compactMap(\.rexWindow)
        return "automático (\(MacLauncher.suggestTab(for: preset, taken: taken)))"
    }

    private func chooseFolder() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.allowsMultipleSelection = false
        panel.prompt = "Escolher"
        if !folder.isEmpty { panel.directoryURL = URL(fileURLWithPath: folder) }
        if panel.runModal() == .OK, let url = panel.url { folder = url.path }
    }

    private func start() {
        guard let preset else { return }
        let path = (folder.trimmingCharacters(in: .whitespaces) as NSString).expandingTildeInPath
        let name = tab.trimmingCharacters(in: .whitespaces)
        starting = true
        failure = nil
        Task {
            let problem = await model.startMacAgent(MacAgentLaunch(folder: path, tab: name.isEmpty ? nil : name, preset: preset))
            starting = false
            if let problem { failure = problem } else { dismiss() }
        }
    }
}
