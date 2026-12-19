import BridgeCore
import SwiftUI

struct AutoAcceptSheet: View {
    let answer: (Bool) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Label(AutoAccept.question, systemImage: "hand.raised.fill")
                .scaledFont(.title2) { $0.bold() }
            ForEach(AutoAccept.explanation, id: \.self) { paragraph in
                Text(paragraph)
                    .fixedSize(horizontal: false, vertical: true)
            }
            Text(AutoAccept.changeLater)
                .scaledFont(.callout)
                .foregroundStyle(.secondary)
            HStack {
                Spacer()
                Button("Não, eu decido a cada vez") { answer(false) }
                    .buttonStyle(.glass)
                Button("Sim, pode aceitar sozinha") { answer(true) }
                    .buttonStyle(.glassProminent)
            }
        }
        .padding(24)
        .frame(width: 540)
    }
}
