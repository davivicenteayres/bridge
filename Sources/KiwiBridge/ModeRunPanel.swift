import BridgeCore
import SwiftUI

/// The mode switch as it happens: each step with its state and what its command printed.
struct ModeRunPanel: View {
    @Environment(AppModel.self) private var model
    let run: ModeRunState
    var compact = false

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                Text(run.target == .code ? "Religando o Windows" : "Liberando o Windows").font(.headline)
                Spacer()
                if run.isRunning {
                    ProgressView().controlSize(.small)
                } else {
                    Button("Fechar", systemImage: "xmark") { model.modeRun = nil }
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

            // Warnings stay in sight after the end: e.g. pc-agents down failed, but the WSL went down anyway (#400).
            ForEach(run.warnings, id: \.self) { warning in
                Label(warning, systemImage: "exclamationmark.triangle.fill")
                    .font(.callout.weight(.semibold))
                    .foregroundStyle(.orange)
                    .padding(10)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .glassEffect(.regular.tint(.orange.opacity(0.3)), in: .rect(cornerRadius: 10))
            }

            if let result = run.result {
                let total = (run.finishedAt ?? Date()).timeIntervalSince(run.began)
                Label("\(result.message) · \(Self.seconds(total))", systemImage: result.ok ? "checkmark.circle.fill" : "xmark.octagon.fill")
                    .font(.callout.weight(.semibold))
                    .foregroundStyle(result.ok ? .green : .red)
            }
        }
        .padding(18)
        .frame(maxWidth: .infinity, alignment: .leading)
        .glassEffect(in: .rect(cornerRadius: 20))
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
                if let detail { Text("· \(detail)").foregroundStyle(.secondary) }
                Spacer(minLength: 8)
                if let seconds { Text(ModeRunPanel.seconds(seconds)).font(.callout.monospacedDigit()).foregroundStyle(.secondary) }
            }
            if !output.isEmpty {
                Text(output.suffix(6).joined(separator: "\n"))
                    .font(.caption.monospaced())
                    .foregroundStyle(.secondary)
                    .padding(.leading, 26)
                    .textSelection(.enabled)
            }
        }
    }

    @ViewBuilder private var icon: some View {
        switch state {
        case nil: Image(systemName: "circle").foregroundStyle(.tertiary)
        case .running: ProgressView().controlSize(.mini)
        case .done: Image(systemName: "checkmark.circle.fill").foregroundStyle(.green)
        case .skipped: Image(systemName: "minus.circle").foregroundStyle(.secondary)
        case .warning: Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(.orange)
        case .failed: Image(systemName: "xmark.circle.fill").foregroundStyle(.red)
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
