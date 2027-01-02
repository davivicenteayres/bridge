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
            PageHeader(title: Words.Tabs.settings, subtitle: Words.SettingsPage.subtitle)

            AppearanceCard()

            if let opensWithMac { OpensWithMacCard(opens: opensWithMac) }

            SettingsCard(Words.Tabs.agents) {
                SettingsToggle(Words.SettingsPage.accept, isOn: $acceptsAlone, disabled: model.isDemo) {
                    Text(Words.SettingsPage.acceptSays)
                    Button(Words.SettingsPage.learnMore) { showsAutoAccept = true }
                        .buttonStyle(.link)
                        .foregroundStyle(.tint)
                }
            }
            DefaultFolderSection().id("default-folder")
            SettingsCard(Words.Tabs.ponte) {
                SettingsToggle(
                    Words.SettingsPage.live, isOn: model.isDemo ? .constant(DemoService.story.liveCrossing) : $liveCrossing,
                    disabled: model.isDemo
                ) {
                    Text(model.isDemo ? Words.SettingsPage.liveDemo : Words.SettingsPage.liveSays)
                }
            }
            if host?.answersOthers == true {
                SettingsCard(Words.SettingsPage.others, note: Words.SettingsPage.leavesOthers) { EmptyView() }
            }
            StayHereSection()
            ProjectFoldersSection()
            SettingsCard(Words.SettingsPage.connection, note: Words.SettingsPage.connectionSays) {
                if model.isHomeClosed {
                    HomeClosedCard()
                } else {
                    Text("ssh \(config.windowsHost)")
                        .scaledFont(.body) { $0.monospaced() }
                        .textSelection(.enabled)
                }
            }
            SettingsCard(Words.SettingsMac.link) {
                SettingsToggle(Words.SettingsMac.linkOn, isOn: $elo, disabled: model.isDemo) {
                    Text(Words.SettingsMac.linkSays)
                    if elo { Text(EloSwitch.says(model.eloState)) }
                }
                EloKeysRows(removing: $removingKey)
            }
            .alert(
                Words.SettingsMac.removeAsk(name: removingKey?.name ?? ""),
                isPresented: Binding(get: { removingKey != nil }, set: { if !$0 { removingKey = nil } })
            ) {
                Button(Words.SettingsMac.remove, role: .destructive) {
                    if let key = removingKey { model.removeKey(key) }
                }
                Button(Words.Buttons.cancel, role: .cancel) {}
            } message: {
                Text(Words.SettingsMac.removeSays)
            }
            .onChange(of: elo) { _, on in model.setElo(on) }
            SettingsCard(Words.SettingsPage.terminal) {
                withCommands(Words.SettingsPage.terminalSays)
                    .scaledFont(.callout)
                    .foregroundStyle(.quietText)
                    .fixedSize(horizontal: false, vertical: true)
            }
            SettingsCard(Words.SettingsPage.log, note: Words.SettingsPage.logSays) {
                HStack(spacing: 12) {
                    Text(Format.homeRelative(LogFile.standardFolder.path))
                        .scaledFont(.body) { $0.monospaced() }
                        .textSelection(.enabled)
                    Spacer(minLength: 0)
                    Button(Words.ProfilePage.openLog, action: openLog)
                        .buttonStyle(.glass)
                }
            }
            EraseSection().id("erase")
            Text(BridgeVersion.line(BridgeVersion.ours)).scaledFont(.callout).foregroundStyle(.pageText).textSelection(.enabled)
        }
        .sheet(isPresented: $showsAutoAccept) {
            AutoAcceptDetails { showsAutoAccept = false }
        }
    }
}

struct OpensWithMacCard: View {
    let opens: OpensWithMac

    var body: some View {
        SettingsCard(Words.SettingsMac.atStart) {
            SettingsToggle(Words.SettingsMac.open, isOn: Binding(get: { opens.isOn }, set: { opens.set($0) }), disabled: false) {
                Text(Words.SettingsMac.openSays)
                if opens.state == .waitsForThePerson {
                    Text(Words.SettingsMac.openWaits)
                    Button(Words.SettingsMac.systemSettings) { SMAppService.openSystemSettingsLoginItems() }
                        .buttonStyle(.link)
                        .foregroundStyle(.tint)
                }
                if opens.hasFailed { Text(Words.SettingsMac.openFailed) }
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
                    .foregroundStyle(.quietText)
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
                    .foregroundStyle(.quietText)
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
                Button(Words.Buttons.close, action: close)
                    .buttonStyle(.filled(.accent))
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
            Text(Words.SettingsMac.noKeys)
                .scaledFont(.callout)
                .foregroundStyle(.quietText)
                .fixedSize(horizontal: false, vertical: true)
        }
        ForEach(model.registeredKeys, id: \.name) { key in
            HStack(spacing: 10) {
                Image(systemName: "key.fill").foregroundStyle(.live).accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 1) {
                    Text(key.name).scaledFont(.body) { $0.monospaced() }
                    Text(Words.SettingsMac.keyAdded(ago: Format.ago(key.addedAt)))
                        .scaledFont(.caption).foregroundStyle(.quietText)
                }
                Spacer()
                Button(Words.SettingsMac.remove) { removing = key }
                    .buttonStyle(.borderless)
                    .accessibilityLabel(Words.SettingsMac.removeKey(name: key.name))
            }
        }
        if let notice = model.eloNotice, model.pairCard == nil {
            Text(notice).scaledFont(.callout).foregroundStyle(.quietText)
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
