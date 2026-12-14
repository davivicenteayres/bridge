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
    @State private var folder = ""
    @State private var name = ""
    @State private var invite = ""
    @State private var starting = false
    @State private var problem: String?
    @State private var needsTrust = false
    @State private var trustNote: String?

    private var preset: Preset? { presets.first { $0.id == presetID } }
    private var device: SessionDevice { computer == .mac ? .mac : .windows }

    private var suggested: String {
        guard let preset else { return "" }
        let taken = SessionLaunch.liveNames(in: model.sessions(on: computer)?.sessions ?? [])
        return SessionLaunch.suggestName(preset: preset, folder: folder.trimmingCharacters(in: .whitespaces), taken: taken)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            VStack(alignment: .leading, spacing: 4) {
                Text("Nova sessão no \(computer.name)").font(.title2.bold())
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
                LabeledContent("Pasta") {
                    HStack {
                        TextField("", text: $folder, prompt: Text(computer == .mac ? "/caminho/do/projeto" : #"C:\caminho\do\projeto"#))
                            .textFieldStyle(.roundedBorder)
                            .font(.callout.monospaced())
                        if computer == .mac {
                            Button("Escolher…", action: chooseFolder)
                        }
                    }
                }
                LabeledContent("Nome") {
                    TextField("", text: $name, prompt: Text(suggested.isEmpty ? "automático" : "automático (\(suggested))"))
                        .textFieldStyle(.roundedBorder)
                        .frame(width: 260)
                }
                LabeledContent("Convite do canal") {
                    VStack(alignment: .leading, spacing: 4) {
                        TextEditor(text: $invite)
                            .font(.callout)
                            .frame(height: 84)
                            .overlay(RoundedRectangle(cornerRadius: 6).stroke(.quaternary))
                        Text("É a primeira coisa que a sessão lê. A Bridge não guarda o convite.")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                }
            }
            .formStyle(.columns)

            if needsTrust {
                VStack(alignment: .leading, spacing: 8) {
                    Label(
                        "O Claude Code ainda não conhece essa pasta no \(computer.name). Ele só abre em segundo plano depois que você aceitar a pasta uma vez.",
                        systemImage: "hand.raised.fill"
                    )
                    .foregroundStyle(.orange)
                    .fixedSize(horizontal: false, vertical: true)
                    Button(computer == .mac ? "Abrir no terminal pra aceitar" : "Copiar o comando pra colar no PowerShell do Windows") {
                        trustNote = model.openForTrust(folder: folder.trimmingCharacters(in: .whitespaces), on: computer)
                    }
                    .buttonStyle(.glass)
                    if let trustNote {
                        Text(trustNote).font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                    }
                }
            } else if let shown = presetProblem ?? problem {
                Label(shown, systemImage: "exclamationmark.triangle.fill")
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
                        Text(needsTrust ? "Tentar de novo" : "Abrir")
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
        }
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
        let typed = folder.trimmingCharacters(in: .whitespaces)
        let path = computer == .mac ? (typed as NSString).expandingTildeInPath : typed
        let chosen = name.trimmingCharacters(in: .whitespaces)
        let new = NewSession(device: device, preset: preset, folder: path, name: chosen.isEmpty ? suggested : chosen, invite: invite)
        starting = true
        problem = nil
        Task {
            let outcome = await model.startSession(new)
            starting = false
            switch outcome {
            case .started: dismiss()
            case .needsTrust: needsTrust = true
            case .refused(let why), .failed(let why):
                needsTrust = false
                problem = why
            }
        }
    }
}
