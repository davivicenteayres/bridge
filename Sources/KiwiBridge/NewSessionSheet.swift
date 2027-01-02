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
                Text(Words.NewAgent.title(there: computer.name)).scaledFont(.title2) { $0.bold() }
                Text(Words.NewAgent.about).foregroundStyle(.quietText)
            }

            Form {
                Picker(Words.NewAgent.preset, selection: $presetID) {
                    ForEach(presets) { p in
                        Text(p.skipPermissions ? "\(p.name)  ⚡" : p.name).tag(p.id)
                    }
                }
                if let preset {
                    LabeledContent(Words.NewAgent.startsWith) {
                        Text(Words.NewAgent.startsWithLine(model: modelLabel(preset), effort: preset.effort.label, window: Format.tokens(preset.contextWindow)))
                            .foregroundStyle(.quietText)
                    }
                    if preset.skipPermissions {
                        LabeledContent("") {
                            Label(Words.NewAgent.noConfirmation, systemImage: "bolt.fill")
                                .scaledFont(.callout)
                                .foregroundStyle(.decideText)
                        }
                    }
                }
                LabeledContent(Words.NewAgent.folder) {
                    VStack(alignment: .leading, spacing: 6) {
                        Picker(Words.NewAgent.folder, selection: $place) {
                            Text(choices?.standard.map { Words.NewAgent.standardAt(path: shown($0)) } ?? Words.NewAgent.standard).tag(Place.standard)
                            if let used = choices?.used, !used.isEmpty {
                                Section(Words.NewAgent.used(there: computer.name)) {
                                    ForEach(used, id: \.self) { Text(shown($0)).tag(Place.used($0)) }
                                }
                            }
                            Divider()
                            Text(Words.NewAgent.other).tag(Place.other)
                        }
                        .labelsHidden()
                        if place == .other {
                            HStack {
                                TextField("", text: $folder, prompt: Text(computer == .mac ? Words.NewAgent.pathOnMac : Words.NewAgent.pathOnWindows))
                                    .textFieldStyle(.roundedBorder)
                                    .scaledFont(.callout) { $0.monospaced() }
                                    .accessibilityLabel(Words.NewAgent.path)
                                if computer == .mac {
                                    Button(Words.NewAgentOnMac.choose, action: chooseFolder)
                                }
                            }
                        }
                        if let unread = choices?.problem {
                            Label(unread, systemImage: "exclamationmark.triangle.fill")
                                .scaledFont(.callout)
                                .foregroundStyle(.decideText)
                                .fixedSize(horizontal: false, vertical: true)
                        }
                    }
                }
                LabeledContent(Words.NewAgent.name) {
                    TextField("", text: $name, prompt: Text(suggested.isEmpty ? Words.NewAgent.automatic : Words.NewAgent.automaticAs(name: suggested)))
                        .textFieldStyle(.roundedBorder)
                        .frame(width: 260)
                }
                LabeledContent(Words.NewAgent.message) {
                    VStack(alignment: .leading, spacing: 4) {
                        TextEditor(text: $message)
                            .accessibilityLabel(Words.NewAgentOnMac.messageOptional)
                            .scaledFont(.callout)
                            .frame(height: 84)
                            .overlay(RoundedRectangle(cornerRadius: 6).stroke(.quaternary))
                        Text(Words.NewAgent.messageNote)
                            .scaledFont(.caption)
                            .foregroundStyle(.quietText)
                    }
                }
            }
            .formStyle(.columns)

            if let step, !triedHere {
                VStack(alignment: .leading, spacing: 8) {
                    Label(step.acceptWhy(on: device), systemImage: "hand.raised.fill")
                        .foregroundStyle(.decideText)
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
                        .foregroundStyle(.decideText)
                        .fixedSize(horizontal: false, vertical: true)
                    Button(step.button(on: device)) {
                        stepNote = model.open(step, folder: askedFolder, on: computer)
                    }
                    .buttonStyle(.glass)
                    if let stepNote {
                        Text(stepNote).scaledFont(.callout).foregroundStyle(.quietText).fixedSize(horizontal: false, vertical: true)
                    }
                }
            } else if let shown = presetProblem ?? problem {
                Label(shown, systemImage: "exclamationmark.triangle.fill")
                    .foregroundStyle(.decideText)
                    .fixedSize(horizontal: false, vertical: true)
            }

            HStack {
                Spacer()
                Button(Words.AgentList.cancel, role: .cancel) { dismiss() }
                    .keyboardShortcut(.cancelAction)
                Button {
                    start()
                } label: {
                    if starting {
                        ProgressView().controlSize(.small).padding(.horizontal, 12)
                    } else {
                        Text(step == nil ? Words.NewAgent.open : Words.NewAgent.again)
                    }
                }
                .buttonStyle(.filled(.accent))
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
            await model.refreshModels()
        }
        .task(id: model.runningFolders(on: computer)) {
            let read = await model.folderChoices(on: computer)
            guard !Task.isCancelled else { return }
            choices = if case .used(let chosen) = place { read.keeping(chosen) } else { read }
        }
    }

    private func shown(_ path: String) -> String { computer == .mac ? Format.homeRelative(path) : path }

    private func chooseFolder() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.allowsMultipleSelection = false
        panel.prompt = Words.NewAgentOnMac.chooseThis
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
