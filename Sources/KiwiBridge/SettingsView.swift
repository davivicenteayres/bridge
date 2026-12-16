import BridgeCore
import SwiftUI

struct SettingsView: View {
    @Environment(AppModel.self) private var model
    @AppStorage(LiveCrossingSwitch.key) private var liveCrossing = false
    @AppStorage(AutoAccept.key) private var acceptsAlone = false
    private let config = BridgeConfig()

    var body: some View {
        VStack(alignment: .leading, spacing: 24) {
            PageHeader(title: "Ajustes", subtitle: "Como o app chega no Windows, e o que nunca sai deste Mac")

            Form {
                Section("Conexões (as mesmas da função win)") {
                    LabeledContent("Windows", value: "ssh \(config.windowsHost)")
                }
                Section {
                    Toggle("Ponte ao vivo (em teste)", isOn: $liveCrossing)
                        .disabled(model.isDemo)
                    Text(
                        model.isDemo
                            ? "Na demonstração a Ponte funciona sempre, com um motor falso: nada sai de nenhum computador."
                            : "Desligado, \"Trazer pra cá\" e \"Mandar pro Windows\" não fazem nada: \(LiveCrossingSwitch.offReason). "
                                + "Ligado, esses botões movem os agentes de verdade entre o Windows e o Mac. "
                                + "\"Só liberar o Windows\" e \"Desligar tudo\" funcionam dos dois jeitos."
                    )
                    .font(.callout)
                    .foregroundStyle(.secondary)
                } header: {
                    Text("Ponte")
                }
                Section {
                    Toggle("Aceitar sozinha os avisos do Claude Code", isOn: $acceptsAlone)
                        .disabled(model.isDemo)
                    Text(AutoAccept.explanation.dropFirst().joined(separator: " "))
                        .font(.callout)
                        .foregroundStyle(.secondary)
                } header: {
                    Text("Sessões")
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
