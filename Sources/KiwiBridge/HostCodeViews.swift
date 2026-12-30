import BridgeCore
import SwiftUI

struct HostCodeRow: View {
    let seen: HostCodeSeen?
    let hasFolder: Bool
    let isComing: Bool
    let phrases: HostPhrases
    @Binding var takes: Bool

    var body: some View {
        LabeledContent(phrases.code(.title)) {
            VStack(alignment: .leading, spacing: 4) {
                if case .seen(let code) = seen, hasFolder {
                    Toggle(phrases.code(isComing ? .bring : .send), isOn: $takes)
                    if takes {
                        ForEach(phrases.code(code), id: \.self) { note($0) }
                    } else {
                        note(phrases.code(.onlyTalk))
                    }
                } else {
                    note(Self.line(seen, phrases))
                }
            }
        }
    }

    static func line(_ seen: HostCodeSeen?, _ phrases: HostPhrases) -> String {
        switch seen {
        case .looking, nil: phrases.code(.looking)
        case .seen: phrases.code(.needsFolder)
        case .not(let why): why
        }
    }

    private func note(_ text: String) -> some View {
        Text(text).scaledFont(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
    }
}

struct HostOrdersSheet: View {
    @Environment(\.dismiss) private var dismiss
    @Environment(\.textScale) private var scale
    let changes: [HostClaudeChange]
    let phrases: HostPhrases
    let accept: () -> Void
    let refuse: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text(phrases.code(.ordersTitle)).scaledFont(.title2) { $0.bold() }
            Text(phrases.code(.ordersNote)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    ForEach(changes, id: \.path) { change in
                        VStack(alignment: .leading, spacing: 6) {
                            Text(Self.visible(change.path)).scaledFont(.callout) { $0.monospaced().bold() }
                            Text(phrases.code(Self.kind(change))).scaledFont(.caption).foregroundStyle(.secondary)
                            if let was = change.was { side(.was, was) }
                            if let now = change.now { side(.now, now) }
                        }
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .frame(maxHeight: 420 * scale)
            HStack(spacing: 8) {
                Spacer(minLength: 0)
                GrowingButton(phrases.code(.refuse), role: .cancel) {
                    dismiss()
                    refuse()
                }
                .buttonStyle(.glass)
                GrowingButton(phrases.code(.accept)) {
                    dismiss()
                    accept()
                }
                .buttonStyle(.glassProminent)
            }
        }
        .padding(24)
        .frame(width: 620 * scale)
    }

    static func kind(_ change: HostClaudeChange) -> HostPhrases.Code {
        change.was == nil ? .added : change.now == nil ? .removed : .edited
    }

    static func visible(_ text: String) -> String {
        var out = ""
        for scalar in text.unicodeScalars {
            let isPlain = scalar == "\n" || scalar == "\t" || !(scalar.properties.isDefaultIgnorableCodePoint || isHidden(scalar))
            if isPlain { out.unicodeScalars.append(scalar) } else { out += "⟨U+" + String(scalar.value, radix: 16, uppercase: true) + "⟩" }
        }
        return out
    }

    private static func isHidden(_ scalar: Unicode.Scalar) -> Bool {
        switch scalar.properties.generalCategory {
        case .control, .format, .surrogate, .privateUse, .unassigned, .lineSeparator, .paragraphSeparator: true
        default: false
        }
    }

    private func side(_ title: HostPhrases.Code, _ side: HostClaudeChange.Side) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(phrases.code(title)).scaledFont(.caption) { $0.bold() }
            Text(Self.visible(side.text)).scaledFont(.caption) { $0.monospaced() }
                .textSelection(.enabled)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(10)
                .background(.quaternary.opacity(0.5), in: .rect(cornerRadius: 8))
            if side.isCut {
                Text(phrases.code(.cut)).scaledFont(.caption).foregroundStyle(.decideText).fixedSize(horizontal: false, vertical: true)
            }
        }
    }
}
