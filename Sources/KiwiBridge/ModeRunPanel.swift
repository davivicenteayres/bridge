import BridgeCore
import SwiftUI

struct ModeRunPanel: View {
    @Environment(AppModel.self) private var model
    let run: ModeRunState
    var compact = false

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                Text(run.target == .code ? Words.MenuBar.resuming : Words.MenuBar.freeing).scaledFont(.headline)
                Spacer()
                if run.isRunning {
                    ProgressView().controlSize(.small)
                } else {
                    Button(Words.Buttons.close, systemImage: "xmark") { model.modeRun = nil }
                        .labelStyle(.iconOnly)
                        .buttonStyle(.glass)
                        .controlSize(.small)
                }
            }

            ForEach(run.steps, id: \.self) { step in
                StepLine(
                    step: step, state: run.states[step], output: compact ? [] : run.output[step] ?? [],
                    seconds: run.durations[step])
            }

            ForEach(run.warnings, id: \.self) { warning in
                Label(warning, systemImage: "exclamationmark.triangle.fill")
                    .scaledFont(.callout) { $0.weight(.semibold) }
                    .foregroundStyle(.decideText)
                    .padding(10)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .toneGlass(.decide, 0.15, in: .rect(cornerRadius: 10))
            }

            if let question = run.question, !run.isRunning {
                Text(question.words(on: .windows)).scaledFont(.callout) { $0.weight(.semibold) }.foregroundStyle(.decideText)
                    .fixedSize(horizontal: false, vertical: true)
                StillWorkingButtons {
                    model.switchMode(to: .game(now: false))
                } stop: {
                    model.switchMode(to: .stopAnyway(knowing: question.sessionIDs))
                } keep: {
                    model.modeRun = nil
                }
                .disabled(!model.busy.canSwitchMode)
            } else if let result = run.result {
                let total = (run.finishedAt ?? Date()).timeIntervalSince(run.began)
                Label("\(result.message) · \(Self.seconds(total))", systemImage: result.ok ? "checkmark.circle.fill" : "xmark.octagon.fill")
                    .scaledFont(.callout) { $0.weight(.semibold) }
                    .foregroundStyle(result.ok ? .live : .alert)
            }
        }
        .padding(18)
        .frame(maxWidth: .infinity, alignment: .leading)
        .cardGlass(in: .rect(cornerRadius: 20))
    }
}

extension ModeRunPanel {
    static func seconds(_ t: TimeInterval) -> String {
        t < 10 ? String(format: "%.1f s", t).replacingOccurrences(of: ".", with: ",") : "\(Int(t.rounded())) s"
    }
}

struct StepLine: View {
    let step: ModeStep
    let state: StepState?
    let output: [String]
    var seconds: TimeInterval?

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 8) {
                icon.frame(width: 18)
                Text(step.title).foregroundStyle(state == nil ? .secondary : .primary)
                if let detail { Text("· \(detail)").foregroundStyle(.quietText) }
                Spacer(minLength: 8)
                if let seconds { Text(ModeRunPanel.seconds(seconds)).scaledFont(.callout) { $0.monospacedDigit() }.foregroundStyle(.quietText) }
            }
            if !output.isEmpty {
                Text(output.suffix(6).joined(separator: "\n"))
                    .scaledFont(.caption) { $0.monospaced() }
                    .foregroundStyle(.quietText)
                    .padding(.leading, 26)
                    .textSelection(.enabled)
            }
        }
    }

    @ViewBuilder private var icon: some View {
        switch state {
        case nil: Image(systemName: "circle").foregroundStyle(.tertiary)
        case .running: ProgressView().controlSize(.mini)
        case .done: Image(systemName: "checkmark.circle.fill").foregroundStyle(.live)
        case .skipped: Image(systemName: "minus.circle").foregroundStyle(.quietText)
        case .warning: Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(.decide)
        case .failed: Image(systemName: "xmark.circle.fill").foregroundStyle(.alert)
        }
    }

    private var detail: String? {
        switch state {
        case .done(let d): d
        case .skipped(let d), .warning(let d), .failed(let d): d
        default: nil
        }
    }
}
