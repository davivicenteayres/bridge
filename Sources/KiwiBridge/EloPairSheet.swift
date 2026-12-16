import BridgeCore
import SwiftUI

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
                Text(Self.spaced(request.code))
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

    static func spaced(_ code: String) -> String {
        "\(code.prefix(3)) \(code.dropFirst(3))"
    }
}
