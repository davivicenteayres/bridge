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

    private var it: String { name.map { Words.StartAgain.named(name: $0) } ?? Words.StartAgain.theOther }

    private var title: String {
        if isAll { return Words.StartAgain.byAll }
        if !mayStart, let by { return Words.StartAgain.tookOut(by: by, here: Words.Places.thisMac, from: name == nil ? Words.StartAgain.anotherYours : it) }
        return name.map { Words.StartAgain.byNamed(name: $0) } ?? Words.StartAgain.byOther
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            VStack(alignment: .leading, spacing: 4) {
                Button(action: close) { Label(Words.Tabs.ponte, systemImage: "chevron.left").scaledFont(.callout) }
                    .buttonStyle(.plain)
                    .foregroundStyle(.quietText)
                Text(Words.Join.title).scaledFont(.largeTitle) { $0.bold() }
            }
            VStack(spacing: 12) {
                Text(title).scaledFont(.title2) { $0.bold() }
                if mayStart {
                    Text(Words.StartAgain.fromZero)
                    Text(
                        isAll
                            ? Words.StartAgain.notYouAll(it: it)
                            : Words.StartAgain.notYou(it: it))
                } else {
                    Text(Words.StartAgain.receivesOnly(it: it))
                    HostCommand.marked(Words.StartAgain.runThere)
                }
                ForEach(confirms, id: \.self) { Text($0) }
                if let problem { Text(problem).foregroundStyle(.decideText) }
                HStack(spacing: 8) {
                    GrowingButton(Words.StartAgain.forget(it: it), action: forget).buttonStyle(.bordered)
                    if mayStart { GrowingButton(Words.StartAgain.start, action: start).buttonStyle(.bordered) }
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
