import AppKit
import BridgeCore
import ServiceManagement
import SwiftUI

struct SettingsView: View {
    @Environment(AppModel.self) private var model
    @Environment(HostModel.self) private var host: HostModel?
    @Environment(OpensWithMac.self) private var opensWithMac: OpensWithMac?
    @AppStorage(LiveCrossingSwitch.key) private var liveCrossing = false
    @AppStorage(AutoAccept.key) private var acceptsAlone = false
    @AppStorage(EloSwitch.key) private var elo = false
    @State private var showsAutoAccept = false
    @State private var removingKey: EloKey?
    private let config = BridgeConfig()

    var body: some View {
        VStack(alignment: .leading, spacing: 24) {
            PageHeader(title: "Ajustes", subtitle: SettingsTexts.subtitle)

            AppearanceCard()

            if let opensWithMac { OpensWithMacCard(opens: opensWithMac) }

            SettingsCard("Agentes") {
                SettingsToggle("Aceitar sozinha os avisos do Claude Code", isOn: $acceptsAlone, disabled: model.isDemo) {
                    Text(SettingsTexts.sessions)
                    Button("Saiba mais") { showsAutoAccept = true }
                        .buttonStyle(.link)
                        .foregroundStyle(.tint)
                }
            }
            DefaultFolderSection().id("default-folder")
            SettingsCard("Ponte") {
                SettingsToggle(
                    "Ponte ao vivo (em teste)", isOn: model.isDemo ? .constant(DemoService.story.liveCrossing) : $liveCrossing,
                    disabled: model.isDemo
                ) {
                    Text(model.isDemo ? SettingsTexts.ponteDemo : SettingsTexts.ponte)
                }
            }
            if host?.answersOthers == true {
                SettingsCard("Os seus outros computadores", note: SettingsTexts.leavesOthers) { EmptyView() }
            }
            StayHereSection()
            ProjectFoldersSection()
            SettingsCard("Conexão com o Windows", note: SettingsTexts.connection) {
                if model.isHomeClosed {
                    HomeClosedCard()
                } else {
                    Text("ssh \(config.windowsHost)")
                        .scaledFont(.body) { $0.monospaced() }
                        .textSelection(.enabled)
                }
            }
            SettingsCard("Elo com o Windows") {
                SettingsToggle("A Bridge do Windows pode pedir coisas a este Mac", isOn: $elo, disabled: model.isDemo) {
                    Text(SettingsTexts.elo)
                    if elo { Text(EloSwitch.says(model.eloState)) }
                }
                EloKeysRows(removing: $removingKey)
            }
            .alert(
                "Tirar a chave \"\(removingKey?.name ?? "")\"?",
                isPresented: Binding(get: { removingKey != nil }, set: { if !$0 { removingKey = nil } })
            ) {
                Button("Tirar", role: .destructive) {
                    if let key = removingKey { model.removeKey(key) }
                }
                Button("Cancelar", role: .cancel) {}
            } message: {
                Text("A Bridge do Windows deixa de mudar coisas neste Mac até registrar uma chave de novo.")
            }
            .onChange(of: elo) { _, on in model.setElo(on) }
            SettingsCard("No terminal") {
                withCommands(SettingsTexts.terminal)
                    .scaledFont(.callout)
                    .foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
            }
            SettingsCard("Log", note: SettingsTexts.log) {
                HStack(spacing: 12) {
                    Text(Format.homeRelative(LogFile.standardFolder.path))
                        .scaledFont(.body) { $0.monospaced() }
                        .textSelection(.enabled)
                    Spacer(minLength: 0)
                    Button("Abrir o log", action: openLog)
                        .buttonStyle(.glass)
                }
            }
            EraseSection().id("erase")
            Text(BridgeVersion.line(BridgeVersion.ours)).scaledFont(.callout).foregroundStyle(.tertiary).textSelection(.enabled)
        }
        .sheet(isPresented: $showsAutoAccept) {
            AutoAcceptDetails { showsAutoAccept = false }
        }
    }
}

struct OpensWithMacCard: View {
    let opens: OpensWithMac

    var body: some View {
        SettingsCard("Ao ligar o Mac") {
            SettingsToggle("Abrir a Bridge com o Mac", isOn: Binding(get: { opens.isOn }, set: { opens.set($0) }), disabled: false) {
                Text(SettingsTexts.opensWithMac)
                if opens.state == .waitsForThePerson {
                    Text(SettingsTexts.opensWithMacWaits)
                    Button("Abrir os Ajustes do Sistema") { SMAppService.openSystemSettingsLoginItems() }
                        .buttonStyle(.link)
                        .foregroundStyle(.tint)
                }
                if opens.hasFailed { Text(SettingsTexts.opensWithMacFailed) }
            }
        }
        .onAppear { opens.read() }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in opens.read() }
    }
}

extension SettingsView {
    private func openLog() { LogFile().show() }
}

struct SettingsCard<Content: View>: View {
    let title: String
    let note: String?
    @ViewBuilder let content: Content

    init(_ title: String, note: String? = nil, @ViewBuilder content: () -> Content) {
        self.title = title
        self.note = note
        self.content = content()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(title).scaledFont(.headline)
            if let note {
                Text(note)
                    .scaledFont(.callout)
                    .foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.top, 4)
            }
            Group(subviews: content) { rows in
                ForEach(rows) { row in
                    if row.id != rows.first?.id { ThemeLine() }
                    row
                        .padding(.vertical, 10)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
            .padding(.top, 6)
        }
        .padding(.horizontal, 18)
        .padding(.top, 16)
        .padding(.bottom, 8)
        .frame(maxWidth: .infinity, alignment: .leading)
        .cardGlass(in: .rect(cornerRadius: 20))
    }
}

struct SettingsToggle<Detail: View>: View {
    let title: String
    @Binding var isOn: Bool
    let disabled: Bool
    @ViewBuilder let detail: Detail

    init(_ title: String, isOn: Binding<Bool>, disabled: Bool, @ViewBuilder detail: () -> Detail) {
        self.title = title
        self._isOn = isOn
        self.disabled = disabled
        self.detail = detail()
    }

    var body: some View {
        HStack(alignment: .top, spacing: 16) {
            VStack(alignment: .leading, spacing: 4) {
                Text(title)
                VStack(alignment: .leading, spacing: 2) { detail }
                    .scaledFont(.callout)
                    .foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
            }
            Spacer(minLength: 0)
            Toggle(title, isOn: $isOn)
                .labelsHidden()
                .toggleStyle(.switch)
                .themeAccent()
                .disabled(disabled)
        }
    }
}

struct AutoAcceptDetails: View {
    let close: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Label(AutoAccept.question, systemImage: "hand.raised.fill")
                .scaledFont(.title2) { $0.bold() }
            ForEach(AutoAccept.explanation, id: \.self) { paragraph in
                Text(paragraph)
                    .fixedSize(horizontal: false, vertical: true)
            }
            HStack {
                Spacer()
                Button("Fechar", action: close)
                    .buttonStyle(.glassProminent)
                    .keyboardShortcut(.defaultAction)
            }
        }
        .padding(24)
        .frame(width: 540)
    }
}

struct EloKeysRows: View {
    @Environment(AppModel.self) private var model
    @Binding var removing: EloKey?

    var body: some View {
        if model.registeredKeys.isEmpty {
            Text(SettingsTexts.eloKeysEmpty)
                .scaledFont(.callout)
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
        }
        ForEach(model.registeredKeys, id: \.name) { key in
            HStack(spacing: 10) {
                Image(systemName: "key.fill").foregroundStyle(.live).accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 1) {
                    Text(key.name).scaledFont(.body) { $0.monospaced() }
                    Text("chave do Windows Hello, registrada \(Format.ago(key.addedAt))")
                        .scaledFont(.caption).foregroundStyle(.secondary)
                }
                Spacer()
                Button("Tirar") { removing = key }
                    .buttonStyle(.borderless)
                    .accessibilityLabel("Tirar a chave \(key.name)")
            }
        }
        if let notice = model.eloNotice, model.pairCard == nil {
            Text(notice).scaledFont(.callout).foregroundStyle(.secondary)
        }
    }
}

extension LogFile {
    @MainActor func show() {
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        if FileManager.default.fileExists(atPath: url.path) {
            NSWorkspace.shared.activateFileViewerSelecting([url])
        } else {
            NSWorkspace.shared.open(folder)
        }
    }
}

private func withCommands(_ words: String) -> Text {
    words.split(separator: "`", omittingEmptySubsequences: false).enumerated().reduce(Text(verbatim: "")) { before, part in
        let words = Text(verbatim: String(part.element))
        return Text("\(before)\(part.offset.isMultiple(of: 2) ? words : words.monospaced())")
    }
}
