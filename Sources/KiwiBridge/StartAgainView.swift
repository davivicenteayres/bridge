import BridgeCore
import SwiftUI

struct StartAgainView: View {
    let name: String?
    let isAll: Bool
    var mayStart = true
    var by: String?
    var confirms: [String] = []
    var problem: String?
    var isBusy = false
    let forget: () -> Void
    let start: () -> Void
    let close: () -> Void

    private var it: String { name.map { "“\($0)”" } ?? "o outro" }

    private var title: String {
        if isAll { return "Todos os seus computadores esqueceram este" }
        if !mayStart, let by { return "“\(by)” tirou este Mac de \(name.map { "“\($0)”" } ?? "outro computador seu")" }
        return name == nil ? "Outro computador seu esqueceu este" : "\(it) esqueceu este computador"
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            VStack(alignment: .leading, spacing: 4) {
                Button(action: close) { Label("Ponte", systemImage: "chevron.left").scaledFont(.callout) }
                    .buttonStyle(.plain)
                    .foregroundStyle(.quietText)
                Text("Juntar computador").scaledFont(.largeTitle) { $0.bold() }
            }
            VStack(spacing: 12) {
                Text(title).scaledFont(.title2) { $0.bold() }
                if mayStart {
                    Text("Para juntar de novo, ele começa do zero: as pontes daqui caem e você entra na conta de novo. Os agentes continuam.")
                    Text(
                        isAll
                            ? "Se não foi você, esqueça \(it) primeiro. Depois, comece do zero."
                            : "Se não foi você, esqueça \(it). Continuam as pontes com quem ainda não esqueceu este computador.")
                } else {
                    Text("Ele só recebe agentes, por isso este computador continua na sua conta. Esqueça \(it) aqui também.")
                    Text("Para juntar os dois de novo, rode nele `bridge-host start-over` e depois `bridge-host join`.")
                }
                ForEach(confirms, id: \.self) { Text($0) }
                if let problem { Text(problem).foregroundStyle(.decideText) }
                HStack(spacing: 8) {
                    GrowingButton("Esquecer \(it)", action: forget).buttonStyle(.bordered)
                    if mayStart { GrowingButton("Começar do zero", action: start).buttonStyle(.bordered) }
                }
                .disabled(isBusy)
            }
            .multilineTextAlignment(.center)
            .fixedSize(horizontal: false, vertical: true)
            .padding(24)
            .frame(maxWidth: 620, minHeight: 280)
            .cardGlass(in: .rect(cornerRadius: 18))
            .frame(maxWidth: .infinity)
        }
        .preference(key: QuietFooter.self, value: true)
    }
}
