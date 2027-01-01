import BridgeCore
import SwiftUI

struct MessageButton: View {
    @Environment(AppModel.self) private var model
    let session: BackgroundSession
    let computer: Computer
    @State private var writing = false
    @State private var draft = MessageDraft()

    var body: some View {
        Button {
            writing = true
        } label: {
            if draft.sending {
                ProgressView().controlSize(.small)
            } else {
                Image(systemName: "paperplane")
            }
        }
        .buttonStyle(.glass)
        .controlSize(.small)
        .disabled(session.messageProblem != nil)
        .accessibilityLabel(Words.Sending.sendTo(name: session.label))
        .help(session.messageProblem ?? Words.Sending.sendHelp)
        .popover(isPresented: $writing, arrowEdge: .bottom) {
            MessageBalloon(session: session, computer: computer, draft: draft) { writing = false }
        }
        .task {
            let args = CommandLine.arguments
            guard model.isDemo, let at = args.firstIndex(of: "--demo-message"), args.dropFirst(at + 1).first == session.label else { return }
            draft.text = "Confere o teste e me diz se passou."
            writing = true
        }
    }
}

@MainActor @Observable final class MessageDraft {
    var text = ""
    var sending = false
    var outcome: MessageOutcome?

    var problem: String? { text.isEmpty ? nil : Elo.messageProblem(text) }
    var canSend: Bool { !sending && !text.isEmpty && problem == nil }
}

struct MessageBalloon: View {
    @Environment(AppModel.self) private var model
    @Environment(\.palette) private var palette
    @Environment(\.textScale) private var scale
    let session: BackgroundSession
    let computer: Computer
    @Bindable var draft: MessageDraft
    let close: () -> Void
    @FocusState private var focused: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(Words.Sending.messageFor(name: session.label)).scaledFont(.headline)
            TextEditor(text: $draft.text)
                .scaledFont(.body)
                .focused($focused)
                .disabled(draft.sending)
                .frame(height: 110 * scale)
                .accessibilityLabel(Words.Sending.message)
            if let line {
                Text(line.text)
                    .scaledFont(.callout)
                    .foregroundStyle(line.color)
                    .fixedSize(horizontal: false, vertical: true)
            }
            HStack(spacing: 10) {
                if draft.outcome?.needsAnswer == true {
                    Button(computer == .mac ? Words.AgentList.goToTerminal : Words.Sending.copyOpenCommand) {
                        model.openSession(session, on: computer)
                        close()
                    }
                    .buttonStyle(.glass)
                }
                Spacer(minLength: 0)
                if draft.sending { ProgressView().controlSize(.small) }
                Button(Words.Sending.sendIt, action: send)
                    .buttonStyle(.glassProminent)
                    .keyboardShortcut(.return, modifiers: .command)
                    .disabled(!draft.canSend)
                    .help(Words.Sending.sendKeys)
            }
        }
        .padding(16)
        .frame(width: 360 * scale)
        .onAppear { focused = true }
        .onChange(of: draft.text) { _, text in
            if !text.isEmpty { draft.outcome = nil }
        }
    }

    private var line: (text: String, color: AnyShapeStyle)? {
        if let outcome = draft.outcome {
            let color =
                switch outcome.tone {
                case .good: AnyShapeStyle(palette[.live])
                case .waiting: AnyShapeStyle(.decideText)
                case .bad: AnyShapeStyle(palette[.alert])
                }
            return (outcome.says, color)
        }
        if let problem = draft.problem { return (problem, AnyShapeStyle(.decideText)) }
        return draft.sending ? (Words.Sending.sendingNow, AnyShapeStyle(.secondary)) : nil
    }

    private func send() {
        guard draft.canSend else { return }
        let text = draft.text
        draft.sending = true
        draft.outcome = nil
        Task {
            let outcome = await model.send(text, to: session, on: computer)
            draft.sending = false
            if !outcome.keepsText { draft.text = "" }
            draft.outcome = outcome
        }
    }
}
