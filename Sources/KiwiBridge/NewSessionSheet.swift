import AppKit
import BridgeCore
import SwiftUI

struct NewSessionSheet: View {
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    let computer: Computer

    @State private var presets: [Preset] = []
    @State private var presetProblem: String?
    @State private var presetID = Preset.builtIns[1].id
    @State private var place = Place.standard
    @State private var choices: FolderChoices?
    @State private var folder = ""
    @State private var askedFolder = ""
    @State private var name = ""
    @State private var message = ""
    @State private var starting = false
    @State private var problem: String?
    @State private var step: SessionLaunch.PersonStep?
    @State private var stepNote: String?
    @State private var acceptedBypass = false
    @State private var trustedFolder: String?
    @State private var triedHere = false
    @AppStorage(AutoAccept.key) private var acceptsAlone = false

    private enum Place: Hashable {
        case standard
        case used(String)
        case other
    }

    private var preset: Preset? { presets.first { $0.id == presetID } }
    private var device: SessionDevice { computer == .mac ? .mac : .windows }

    private func modelLabel(_ preset: Preset) -> String { model.models.opening(on: device).label(preset.model) }

    private var path: String {
        if case .used(let used) = place { return used }
        let typed = folder.trimmingCharacters(in: .whitespaces)
        return computer == .mac ? (typed as NSString).expandingTildeInPath : typed
    }

    private var suggested: String {
        guard let preset else { return "" }
        return SessionLaunch.suggestName(preset: preset, taken: SessionLaunch.usedNames(in: model.sessions(on: computer)?.sessions ?? []))
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            VStack(alignment: .leading, spacing: 4) {
                Text("Novo agente no \(computer.name)").scaledFont(.title2) { $0.bold() }
                Text("Abre em segundo plano, sem janela. Depois dá pra ver no terminal pela lista.").foregroundStyle(.secondary)
            }

            Form {
                Picker("Preset", selection: $presetID) {
                    ForEach(presets) { p in
                        Text(p.skipPermissions ? "\(p.name)  ⚡" : p.name).tag(p.id)
                    }
                }
                if let preset {
                    LabeledContent("Começa com") {
                        Text("\(modelLabel(preset)) · esforço \(preset.effort.label) · janela \(Format.tokens(preset.contextWindow))")
                            .foregroundStyle(.secondary)
                    }
                    if preset.skipPermissions {
                        LabeledContent("") {
                            Label("Age sem pedir confirmação", systemImage: "bolt.fill")
                                .scaledFont(.callout)
                                .foregroundStyle(.decide)
                        }
                    }
                }
                LabeledContent("Pasta") {
                    VStack(alignment: .leading, spacing: 6) {
                        Picker("Pasta", selection: $place) {
                            Text(choices?.standard.map { "Pasta padrão (\(shown($0)))" } ?? "Pasta padrão").tag(Place.standard)
                            if let used = choices?.used, !used.isEmpty {
                                Section("Já usadas no \(computer.name)") {
                                    ForEach(used, id: \.self) { Text(shown($0)).tag(Place.used($0)) }
                                }
                            }
                            Divider()
                            Text("Outra pasta…").tag(Place.other)
                        }
                        .labelsHidden()
                        if place == .other {
                            HStack {
                                TextField("", text: $folder, prompt: Text(computer == .mac ? "/caminho/do/projeto" : #"C:\caminho\do\projeto"#))
                                    .textFieldStyle(.roundedBorder)
                                    .scaledFont(.callout) { $0.monospaced() }
                                    .accessibilityLabel("Caminho da pasta")
                                if computer == .mac {
                                    Button("Escolher…", action: chooseFolder)
                                }
                            }
                        }
                        if let unread = choices?.problem {
                            Label(unread, systemImage: "exclamationmark.triangle.fill")
                                .scaledFont(.callout)
                                .foregroundStyle(.decide)
                                .fixedSize(horizontal: false, vertical: true)
                        }
                    }
                }
                LabeledContent("Nome") {
                    TextField("", text: $name, prompt: Text(suggested.isEmpty ? "automático" : "automático (\(suggested))"))
                        .textFieldStyle(.roundedBorder)
                        .frame(width: 260)
                }
                LabeledContent("Mensagem inicial") {
                    VStack(alignment: .leading, spacing: 4) {
                        TextEditor(text: $message)
                            .accessibilityLabel("Mensagem inicial, opcional")
                            .scaledFont(.callout)
                            .frame(height: 84)
                            .overlay(RoundedRectangle(cornerRadius: 6).stroke(.quaternary))
                        Text("Opcional. Vazia, o agente abre e espera.")
                            .scaledFont(.caption)
                            .foregroundStyle(.secondary)
                    }
                }
            }
            .formStyle(.columns)

            if let step, !triedHere {
                VStack(alignment: .leading, spacing: 8) {
                    Label(step.acceptWhy(on: device), systemImage: "hand.raised.fill")
                        .foregroundStyle(.decide)
                        .fixedSize(horizontal: false, vertical: true)
                    Button(step.acceptButton) {
                        switch step {
                        case .trustFolder: trustedFolder = askedFolder
                        case .acceptBypass: acceptedBypass = true
                        }
                        start()
                    }
                    .buttonStyle(.glass)
                    .disabled(starting)
                }
            } else if let step {
                VStack(alignment: .leading, spacing: 8) {
                    Label("\(step.acceptFailed(on: device)) \(step.why(on: device))", systemImage: "hand.raised.fill")
                        .foregroundStyle(.decide)
                        .fixedSize(horizontal: false, vertical: true)
                    Button(step.button(on: device)) {
                        stepNote = model.open(step, folder: askedFolder, on: computer)
                    }
                    .buttonStyle(.glass)
                    if let stepNote {
                        Text(stepNote).scaledFont(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                    }
                }
            } else if let shown = presetProblem ?? problem {
                Label(shown, systemImage: "exclamationmark.triangle.fill")
                    .foregroundStyle(.decide)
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
                        Text(step == nil ? "Abrir" : "Tentar de novo")
                    }
                }
                .buttonStyle(.glassProminent)
                .keyboardShortcut(.defaultAction)
                .disabled(starting || preset == nil)
            }
        }
        .padding(24)
        .frame(width: 600)
        .task {
            let loaded = model.loadPresets()
            presets = loaded.presets
            presetProblem = loaded.problem
            if !presets.contains(where: { $0.id == presetID }), let first = presets.first { presetID = first.id }
            async let models: Void = model.refreshModels()
            choices = await model.folderChoices(on: computer)
            await models
            guard model.isDemo, CommandLine.arguments.contains("--demo-folder-list") else { return }
            try? await Task.sleep(for: .seconds(1))
            Self.openFolderList()
        }
    }

    private func shown(_ path: String) -> String { computer == .mac ? Format.homeRelative(path) : path }

    private static func openFolderList() {
        func lists(in view: NSView) -> [NSPopUpButton] {
            (view as? NSPopUpButton).map { [$0] } ?? view.subviews.flatMap(lists)
        }
        let all = NSApp.windows.compactMap(\.contentView).flatMap(lists)
        guard let list = all.first(where: { $0.titleOfSelectedItem?.hasPrefix("Pasta padrão") == true }) else {
            FileHandle.standardError.write(Data("demo: a lista de pastas não apareceu; vi \(all.map { $0.titleOfSelectedItem ?? "sem título" })\n".utf8))
            return
        }
        list.performClick(nil)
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
        let chosen = name.trimmingCharacters(in: .whitespaces)
        let new = NewSession(
            device: device, preset: preset, folder: path, name: chosen.isEmpty ? suggested : chosen,
            message: message.replacing("\r\n", with: "\n").trimmingCharacters(in: .whitespacesAndNewlines))
        starting = true
        problem = nil
        Task {
            let outcome = await model.startSession(new, onStandard: place == .standard, trusting: trustedFolder, bypass: acceptedBypass)
            starting = false
            switch outcome {
            case .started: dismiss()
            case .needsPerson(let needed, let asked):
                if step != needed { stepNote = nil }
                askedFolder = asked
                triedHere = acceptsAlone || (needed == .trustFolder ? trustedFolder == asked : acceptedBypass)
                step = needed
            case .refused(let why), .failed(let why):
                step = nil
                stepNote = nil
                problem = why
            }
        }
    }
}
