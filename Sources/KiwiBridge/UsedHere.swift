import BridgeCore
import SwiftUI

struct UsedLine: View {
    let used: HostUsed
    let name: String
    var opensNow = false
    @State private var isOpen = false

    var body: some View {
        if !used.isEmpty {
            TimelineView(.periodic(from: .now, by: 20)) { context in
                Button {
                    isOpen = true
                } label: {
                    HStack(alignment: .firstTextBaseline, spacing: 6) {
                        Text(used.line { Format.ago($0, now: context.date) } ?? "")
                            .multilineTextAlignment(.leading)
                            .fixedSize(horizontal: false, vertical: true)
                        Image(systemName: "chevron.right").imageScale(.small).accessibilityHidden(true)
                    }
                    .foregroundStyle(.quietText)
                    .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .help(Words.UsedLines.see)
                .accessibilityHint(Words.UsedLines.see)
            }
            .transformPreference(PanelAsks.self) { [isOpen] in $0 = $0 || isOpen }
            .task { if opensNow { isOpen = true } }
            .sheet(isPresented: $isOpen) { UsedSheet(used: used, name: name) }
        }
    }
}

struct UsedByGone: View {
    let used: HostUsed
    let name: String

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(name).bold().lineLimit(1)
            Text(Words.UsedLines.noLonger).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            UsedLine(used: used, name: name)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(14)
        .cardGlass(in: .rect(cornerRadius: 14))
    }
}

struct UsedSheet: View {
    @Environment(\.dismiss) private var dismiss
    let used: HostUsed
    let name: String

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(Words.UsedLines.didHere(name: name)).scaledFont(.title2) { $0.bold() }.fixedSize(horizontal: false, vertical: true)
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 12) {
                    ForEach(used.holes { Format.ago($0) }, id: \.self) { hole in
                        Label(hole, systemImage: "exclamationmark.triangle.fill")
                            .foregroundStyle(.decideText)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    ForEach(Array(used.times.enumerated()), id: \.offset) { _, one in
                        VStack(alignment: .leading, spacing: 2) {
                            Text(one.title)
                            Text([Format.day(one.lastAt), one.road.line, one.went.line].joined(separator: " · ")).foregroundStyle(.secondary)
                        }
                        .fixedSize(horizontal: false, vertical: true)
                        .accessibilityElement(children: .combine)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .frame(maxHeight: 320)
            .fixedSize(horizontal: false, vertical: true)
            Text(Words.UsedLines.staysHere).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            HStack {
                Spacer(minLength: 0)
                GrowingButton(Words.Buttons.close) { dismiss() }.keyboardShortcut(.cancelAction)
            }
        }
        .padding(24)
        .frame(width: 480)
    }
}
