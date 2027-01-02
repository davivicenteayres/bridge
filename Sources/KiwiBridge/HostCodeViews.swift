import BridgeCore
import SwiftUI

enum HostProject: Hashable {
    case standard
    case listed(String)
    case new(String)

    var isNew: Bool { if case .new = self { true } else { false } }

    static func first(for seen: HostCodeSeen?, named: String?, among projects: [String]) -> HostProject {
        if let named, projects.contains(named) { return .listed(named) }
        guard case .seen(let code) = seen else { return .standard }
        if let same = same(code.folder, among: projects) { return .listed(same) }
        return code.folder.isEmpty ? .standard : .new(code.folder)
    }

    static func toMake(_ seen: HostCodeSeen?, among projects: [String]) -> String? {
        guard case .seen(let code) = seen, !code.folder.isEmpty, same(code.folder, among: projects) == nil else { return nil }
        return code.folder
    }

    private static func same(_ folder: String, among projects: [String]) -> String? {
        projects.first { $0.lowercased() == folder.lowercased() }
    }
}

struct HostCodeRow: View {
    let seen: HostCodeSeen?
    let hasFolder: Bool
    let isComing: Bool
    let phrases: HostPhrases
    var also: [String] = []
    @Binding var takes: Bool

    var body: some View {
        LabeledContent(phrases.code(.title)) {
            VStack(alignment: .leading, spacing: 4) {
                if case .seen(let code) = seen, hasFolder {
                    Toggle(phrases.code(isComing ? .bring : .send), isOn: $takes)
                    if takes {
                        ForEach(also + phrases.code(code, isComing: isComing), id: \.self) { note($0) }
                    } else {
                        note(phrases.code(isComing ? .onlyTalkComes : .onlyTalk))
                    }
                } else {
                    note(line)
                }
            }
        }
    }

    private var line: String {
        switch seen {
        case .looking, nil: phrases.code(.looking)
        case .seen: phrases.code(isComing ? .needsFolderComes : .needsFolder)
        case .not(let why): why
        }
    }

    private func note(_ text: String) -> some View {
        Text(text).scaledFont(.caption).foregroundStyle(.quietText).fixedSize(horizontal: false, vertical: true)
    }
}

struct HostOrdersSheet: View {
    @Environment(\.dismiss) private var dismiss
    @Environment(\.textScale) private var scale
    let asked: HostOrdersAsked
    let since: Date
    let from: String
    let phrases: HostPhrases
    let accept: () -> Void
    let refuse: () -> Void
    @State private var isLast = false

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text(phrases.code(.ordersTitle)).scaledFont(.title2) { $0.bold() }
            Text(from + " " + phrases.code(.ordersNote)).foregroundStyle(.quietText).fixedSize(horizontal: false, vertical: true)
            ScrollView {
                VStack(alignment: .leading, spacing: 18) { ForEach(asked.changes, id: \.path) { HostOrdersChange(change: $0, phrases: phrases) } }
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            .frame(maxHeight: 420 * scale)
            Text(phrases.code(.refusing)).scaledFont(.callout).foregroundStyle(.quietText).fixedSize(horizontal: false, vertical: true)
            if isLast { Text(phrases.code(.lastMinute)).foregroundStyle(.decideText).fixedSize(horizontal: false, vertical: true) }
            HStack(spacing: 8) {
                Spacer(minLength: 0)
                GrowingButton(phrases.code(.refuse)) {
                    dismiss()
                    refuse()
                }
                GrowingButton(phrases.code(.accept)) {
                    dismiss()
                    accept()
                }
            }
            .buttonStyle(.glass)
        }
        .padding(24)
        .frame(width: 620 * scale)
        .task {
            let last = Self.lastMinute(asked, since)
            if last > .now { try? await Task.sleep(for: .seconds(last.timeIntervalSinceNow)) }
            if !Task.isCancelled { isLast = true }
        }
    }

    static func lastMinute(_ asked: HostOrdersAsked, _ since: Date) -> Date {
        since.addingTimeInterval(Double(asked.secondsLeft) - 60)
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
}

struct HostOrdersChange: View {
    let change: HostClaudeChange
    let phrases: HostPhrases

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(HostOrdersSheet.visible(change.path)).scaledFont(.callout) { $0.monospaced().bold() }
            Text(phrases.code(kind) + " · " + phrases.counts(change)).scaledFont(.caption).foregroundStyle(.quietText)
            if !change.lines.isEmpty {
                VStack(alignment: .leading, spacing: 2) { ForEach(change.lines.indices, id: \.self) { row(change.lines[$0]) } }
                    .padding(.vertical, 8)
                    .background(.quaternary.opacity(0.4), in: .rect(cornerRadius: 8))
            }
            if change.isCut { Text(phrases.code(.cut)).scaledFont(.caption).foregroundStyle(.decideText).fixedSize(horizontal: false, vertical: true) }
        }
    }

    private var kind: HostPhrases.Code {
        switch change.kind {
        case .added: .added
        case .removed: .removed
        case .edited: .edited
        }
    }

    private func row(_ line: HostClaudeChange.Line) -> some View {
        let isChange = line.sign == .comes || line.sign == .goes
        return HStack(alignment: .firstTextBaseline, spacing: 8) {
            Text(Self.mark(line.sign)).accessibilityLabel(said(line.sign))
            Text(line.sign == .skips ? phrases.code(.skips) : HostOrdersSheet.visible(line.text))
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .scaledFont(.caption) { isChange ? $0.monospaced().bold() : $0.monospaced() }
        .foregroundStyle(isChange ? .primary : .secondary)
        .padding(.horizontal, 10)
        .background { colour(line.sign) }
        .accessibilityElement(children: .combine)
    }

    @ViewBuilder private func colour(_ sign: HostClaudeChange.Sign) -> some View {
        switch sign {
        case .comes: Rectangle().fill(Tone.live.opacity(0.18))
        case .goes: Rectangle().fill(Tone.alert.opacity(0.18))
        case .stays, .skips: EmptyView()
        }
    }

    private static func mark(_ sign: HostClaudeChange.Sign) -> String {
        switch sign {
        case .comes: "+"
        case .goes: "−"
        case .stays: " "
        case .skips: "⋯"
        }
    }

    private func said(_ sign: HostClaudeChange.Sign) -> String {
        switch sign {
        case .comes: phrases.code(.comes)
        case .goes: phrases.code(.goes)
        case .stays, .skips: ""
        }
    }
}
