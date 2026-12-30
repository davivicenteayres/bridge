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

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Label(SettingsTexts.eloPairTitle, systemImage: "touchid")
                .scaledFont(.title2) { $0.bold() }
            Text(SettingsTexts.eloPair)
                .scaledFont(.callout)
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
            VStack(spacing: 6) {
                Text(EloPairCode.shown(request.code))
                    .font(.system(size: 44, weight: .semibold, design: .rounded))
                    .monospacedDigit()
                    .textSelection(.enabled)
                    .accessibilityLabel("Código \(request.code.map(String.init).joined(separator: " "))")
                Text("chave \"\(request.key)\"")
                    .scaledFont(.caption)
                    .foregroundStyle(.secondary)
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 14)
            .toneGlass(.decide, 0.18, in: .rect(cornerRadius: 16))
            if let replaces = request.replaces {
                Text(
                    "Substitui a chave \"\(request.key)\" registrada em \(replaces.formatted(.dateTime.day().month(.wide).year().hour().minute().locale(Format.locale)))."
                )
                .scaledFont(.callout)
                .foregroundStyle(.secondary)
            }
            Label(SettingsTexts.eloPairCheck, systemImage: "exclamationmark.triangle.fill")
                .scaledFont(.callout)
                .foregroundStyle(.decideText)
                .fixedSize(horizontal: false, vertical: true)
            if let notice = model.eloNotice {
                Text(notice).scaledFont(.callout).foregroundStyle(.secondary)
            }
            HStack {
                Text("Vale por 5 minutos.").scaledFont(.caption).foregroundStyle(.tertiary)
                Spacer()
                Button("Recusar") {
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
                    Label("Aceitar com Touch ID", systemImage: "touchid")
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
            Label(SettingsTexts.eloPairTitle, systemImage: "exclamationmark.triangle.fill")
                .scaledFont(.title2) { $0.bold() }
                .foregroundStyle(.decideText)
            Text(SettingsTexts.eloPairClash)
                .scaledFont(.callout)
                .fixedSize(horizontal: false, vertical: true)
            HStack {
                Spacer()
                Button("Fechar") { Task { await model.closeClash() } }
                    .buttonStyle(.glassProminent)
                    .keyboardShortcut(.defaultAction)
            }
            .controlSize(.large)
        }
        .padding(28)
        .frame(width: 520)
    }
}
