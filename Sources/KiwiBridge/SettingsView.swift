import BridgeCore
import SwiftUI

struct SettingsView: View {
    @Environment(AppModel.self) private var model
    private let config = BridgeConfig()

    var body: some View {
        VStack(alignment: .leading, spacing: 24) {
            PageHeader(title: "Ajustes", subtitle: "Como o app chega no Windows, e o que nunca sai deste Mac")

            Form {
                Section("Conexões (as mesmas da função win)") {
                    LabeledContent("Windows", value: "ssh \(config.windowsHost)")
                    LabeledContent("Linux do WSL", value: "ssh \(config.linuxHost)")
                    LabeledContent("Distro", value: config.distro)
                    LabeledContent("Agentes", value: config.pcAgentsPath)
                    LabeledContent("Rex", value: config.rexPath ?? "não achei")
                }
                StayHereSection()
                ProjectFoldersSection()
                Section("Plano B") {
                    Text("No terminal, `win up`, `win down`, `win status` e `win ls` continuam funcionando, e os atalhos do Windows também.")
                        .foregroundStyle(.secondary)
                }
                if model.isDemo {
                    Section("Demonstração") {
                        Text("Aberto com --demo: os dados são falsos e nenhum botão mexe no Windows.")
                            .foregroundStyle(.orange)
                    }
                }
            }
            .formStyle(.grouped)
            .scrollDisabled(true)
            .frame(maxWidth: 640)
        }
    }
}
