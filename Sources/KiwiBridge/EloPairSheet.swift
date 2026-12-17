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
                .font(.title2.bold())
            Text(SettingsTexts.eloPair)
                .font(.callout)
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
            VStack(spacing: 6) {
                Text(EloPairCode.shown(request.code))
                    .font(.system(size: 44, weight: .semibold, design: .rounded))
                    .monospacedDigit()
                    .textSelection(.enabled)
                    .accessibilityLabel("Código \(request.code.map(String.init).joined(separator: " "))")
                Text("chave \"\(request.key)\"")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 14)
            .glassEffect(.regular.tint(.orange.opacity(0.18)), in: .rect(cornerRadius: 16))
            if let replaces = request.replaces {
                Text(
                    "Substitui a chave \"\(request.key)\" registrada em \(replaces.formatted(.dateTime.day().month(.wide).year().hour().minute().locale(Format.locale)))."
                )
                .font(.callout)
                .foregroundStyle(.secondary)
            }
            Label(SettingsTexts.eloPairCheck, systemImage: "exclamationmark.triangle.fill")
                .font(.callout)
                .foregroundStyle(.orange)
                .fixedSize(horizontal: false, vertical: true)
            if let notice = model.eloNotice {
                Text(notice).font(.callout).foregroundStyle(.secondary)
            }
            HStack {
                Text("Vale por 5 minutos.").font(.caption).foregroundStyle(.tertiary)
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
                .font(.title2.bold())
                .foregroundStyle(.orange)
            Text(SettingsTexts.eloPairClash)
                .font(.callout)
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
