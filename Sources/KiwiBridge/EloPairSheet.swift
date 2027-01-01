import BridgeCore
import SwiftUI

struct EloPairCardView: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        switch model.pairCard {
        case .asking(let request): EloPairSheet(request: request).id(request.id)
        case .clash, nil: EloPairClashSheet()
        }
    }
}

struct EloPairSheet: View {
    @Environment(AppModel.self) private var model
    let request: EloPairRequest
    @State private var working = false

    private var spelled: String { request.code.map(String.init).joined(separator: " ") }

    private func day(_ date: Date) -> String { date.formatted(.dateTime.day().month(.wide).year().locale(Format.locale)) }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Label(Words.SettingsMac.pairTitle, systemImage: "touchid")
                .scaledFont(.title2) { $0.bold() }
            Text(Words.SettingsMac.pairSays)
                .scaledFont(.callout)
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
            VStack(spacing: 6) {
                Text(EloPairCode.shown(request.code))
                    .font(.system(size: 44, weight: .semibold, design: .rounded))
                    .monospacedDigit()
                    .textSelection(.enabled)
                    .accessibilityLabel(Words.SettingsPair.code(code: spelled))
                Text(Words.SettingsPair.key(name: request.key))
                    .scaledFont(.caption)
                    .foregroundStyle(.secondary)
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 14)
            .toneGlass(.decide, 0.18, in: .rect(cornerRadius: 16))
            if let replaces = request.replaces {
                Text(
                    Words.SettingsPair.replaces(name: request.key, day: day(replaces), clock: Language.clock(replaces))
                )
                .scaledFont(.callout)
                .foregroundStyle(.secondary)
            }
            Label(Words.SettingsMac.pairCheck, systemImage: "exclamationmark.triangle.fill")
                .scaledFont(.callout)
                .foregroundStyle(.decideText)
                .fixedSize(horizontal: false, vertical: true)
            if let notice = model.eloNotice {
                Text(notice).scaledFont(.callout).foregroundStyle(.secondary)
            }
            HStack {
                Text(Words.SettingsPair.lasts).scaledFont(.caption).foregroundStyle(.tertiary)
                Spacer()
                Button(Words.SettingsPair.refuse) {
                    Task { await model.declinePairing(request) }
                }
                .buttonStyle(.glass)
                .keyboardShortcut(.cancelAction)
                Button {
                    working = true
                    Task {
                        await model.acceptPairing(request)
                        working = false
                    }
                } label: {
                    Label(Words.SettingsPair.accept, systemImage: "touchid")
                }
                .buttonStyle(.glassProminent)
            }
            .controlSize(.large)
            .disabled(working)
        }
        .padding(28)
        .frame(width: 520)
    }
}

struct EloPairClashSheet: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Label(Words.SettingsMac.pairTitle, systemImage: "exclamationmark.triangle.fill")
                .scaledFont(.title2) { $0.bold() }
                .foregroundStyle(.decideText)
            Text(Words.SettingsMac.pairClash)
                .scaledFont(.callout)
                .fixedSize(horizontal: false, vertical: true)
            HStack {
                Spacer()
                Button(Words.Buttons.close) { Task { await model.closeClash() } }
                    .buttonStyle(.glassProminent)
                    .keyboardShortcut(.defaultAction)
            }
            .controlSize(.large)
        }
        .padding(28)
        .frame(width: 520)
    }
}
