import BridgeCore
import SwiftUI

struct AutoAcceptSheet: View {
    let answer: (Bool) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Label(AutoAccept.question, systemImage: "hand.raised.fill")
                .font(.title2.bold())
            Text(AutoAccept.explanation)
                .fixedSize(horizontal: false, vertical: true)
            Text(AutoAccept.changeLater)
                .font(.callout)
                .foregroundStyle(.secondary)
            HStack {
                Spacer()
                Button("Não, eu decido a cada pasta") { answer(false) }
                    .buttonStyle(.glass)
                Button("Sim, pode confiar sozinha") { answer(true) }
                    .buttonStyle(.glassProminent)
            }
        }
        .padding(24)
        .frame(width: 540)
    }
}
