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
        .accessibilityLabel("Enviar mensagem ao agente \(session.label)")
        .help(session.messageProblem ?? "Escreve uma mensagem pra este agente, sem abrir o terminal")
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
            Text("Mensagem pra \(session.label)").scaledFont(.headline)
            TextEditor(text: $draft.text)
                .scaledFont(.body)
                .focused($focused)
                .disabled(draft.sending)
                .frame(height: 110 * scale)
                .accessibilityLabel("Mensagem")
            if let line {
                Text(line.text)
                    .scaledFont(.callout)
                    .foregroundStyle(line.color)
                    .fixedSize(horizontal: false, vertical: true)
            }
            HStack(spacing: 10) {
                if draft.outcome?.needsAnswer == true {
                    Button(computer == .mac ? "Ir pro terminal" : "Copiar o comando que abre o agente") {
                        model.openSession(session, on: computer)
                        close()
                    }
                    .buttonStyle(.glass)
                }
                Spacer(minLength: 0)
                if draft.sending { ProgressView().controlSize(.small) }
                Button("Enviar", action: send)
                    .buttonStyle(.glassProminent)
                    .keyboardShortcut(.return, modifiers: .command)
                    .disabled(!draft.canSend)
                    .help("Envia a mensagem (⌘↩)")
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
        return draft.sending ? ("Enviando…", AnyShapeStyle(.secondary)) : nil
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
