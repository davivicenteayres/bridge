import BridgeCore
import SwiftUI

struct HomeClosedCard: View {
    @Environment(AppModel.self) private var model
    var isJoined = false
    @State private var isAsking = false

    var body: some View {
        HStack(spacing: 16) {
            VStack(alignment: .leading, spacing: 4) {
                Text(HomeClosed.told(model.homeKept) ?? HomeRoad.closedLine)
                if let notice = model.homeNotice { Text(notice).foregroundStyle(.decideText) }
            }
            .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
            GrowingButton(HomeClosed.button(isJoined: isJoined)) {
                isAsking = true
                Task {
                    await model.useHomeAgain()
                    isAsking = false
                }
            }
            .buttonStyle(.bordered)
            .disabled(isAsking)
            if HomeClosed.told(model.homeKept) != nil { GrowingButton(Words.Buttons.ok) { model.stopTellingOfHome() }.buttonStyle(.bordered) }
        }
    }
}
