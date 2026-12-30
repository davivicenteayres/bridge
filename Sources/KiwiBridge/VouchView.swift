import BridgeCore
import SwiftUI

struct VouchView: View {
    let vouching: Vouching
    let names: [HostMachine: String]
    let answer: (String?) -> Void
    var types: (Bool) -> Void = { _ in }
    var retry: () -> Void = {}
    let close: () -> Void

    private var server: String { names[vouching.asked.on] ?? "um computador seu" }

    private var title: String {
        switch vouching.step {
        case .over(let said), .failed(let said): said.title
        case .asking, .confirming: "Autorizar mais um computador em “\(server)”?"
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(title).scaledFont(.title3) { $0.bold() }.fixedSize(horizontal: false, vertical: true)
            switch vouching.step {
            case .asking:
                who
                VouchNumber(endsAt: vouching.asked.endsAt, answer: answer, types: types).id(vouching.asked.request)
            case .confirming(let typed):
                who
                line(Text("Confirme com o Touch ID o número que você digitou: \(Text(Joining.spaced(typed)).bold())."))
                line("Sem a confirmação, nada fica ligado.").scaledFont(.callout)
            case .over(let said):
                ForEach(said.lines, id: \.self) { line($0) }
                GrowingButton("Fechar", action: close).buttonStyle(.bordered)
            case .failed(let said):
                ForEach(said.lines, id: \.self) { line($0) }
                HStack(spacing: 10) {
                    GrowingButton("Não autorizar") { answer(nil) }.buttonStyle(.bordered)
                    GrowingButton("Tentar de novo", action: retry).buttonStyle(.glassProminent).tint(Tone.live)
                }
            }
        }
        .padding(20)
        .frame(width: 420, alignment: .leading)
        .background(Color(nsColor: .windowBackgroundColor), in: .rect(cornerRadius: 18))
        .overlay { RoundedRectangle(cornerRadius: 18).stroke(.quaternary) }
        .shadow(radius: 18, y: 6)
        .padding(24)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(title)
    }

    private var who: some View {
        let known = vouching.asked.joins.flatMap { names[$0] }.map { "“\($0)”" }
        return line("\(known ?? "O computador novo") vai poder abrir e parar agentes em “\(server)”.")
    }

    private func line(_ words: String) -> some View { line(Text(words)) }

    private func line(_ words: Text) -> some View { words.fixedSize(horizontal: false, vertical: true) }
}

private struct VouchNumber: View {
    let endsAt: Date
    let answer: (String?) -> Void
    let types: (Bool) -> Void
    @State private var typed = ""
    @FocusState private var isTyping: Bool

    var body: some View {
        VStack(spacing: 10) {
            Text("Digite o número que aparece no computador novo").scaledFont(.callout) { $0.bold() }.accessibilityHidden(true)
            JoinTyping(label: "Digite o número que aparece no computador novo", typed: $typed, isTyping: $isTyping, send: send)
            Text("Digite só um número que você está vendo num computador seu.").scaledFont(.callout)
            Text("Se não foi você que pediu, escolha Não autorizar.").scaledFont(.callout)
            HStack(spacing: 10) {
                GrowingButton("Não autorizar") { answer(nil) }.buttonStyle(.bordered)
                GrowingButton("Autorizar", action: send)
                    .buttonStyle(.glassProminent)
                    .tint(Tone.live)
                    .disabled(!Joining.isWhole(typed))
                JoinLeft(end: endsAt)
            }
        }
        .multilineTextAlignment(.center)
        .fixedSize(horizontal: false, vertical: true)
        .frame(maxWidth: .infinity)
        .onChange(of: typed.isEmpty) { types(!typed.isEmpty) }
        .task {
            try? await Task.sleep(for: .milliseconds(50))
            isTyping = false
        }
    }

    private func send() {
        if Joining.isWhole(typed) { answer(typed) }
    }
}

struct LiveVouch: View {
    let host: HostModel
    let account: AccountModel

    private var isInSight: Bool { NSApplication.shared.occlusionState.contains(.visible) }

    var body: some View {
        ZStack {
            if let vouching = account.vouching {
                VouchView(
                    vouching: vouching, names: account.names, answer: account.vouch, types: account.typesVouch, retry: account.retryVouch,
                    close: account.closeVouch)
            }
        }
        .task {
            for await _ in NotificationCenter.default.notifications(named: NSApplication.didChangeOcclusionStateNotification).map({ _ in }) {
                host.seeAll(isInSight)
            }
        }
        .onAppear { host.seeAll(isInSight) }
        .onDisappear { host.seeAll(false) }
    }
}

struct VouchDemo: View {
    static var asked: DemoVouch? {
        let args = CommandLine.arguments
        return args.firstIndex(of: "--demo-computer").flatMap { args.dropFirst($0 + 1).first }.flatMap(DemoVouch.init)
    }

    @State private var vouching: Vouching?

    init(_ demo: DemoVouch) { _vouching = State(initialValue: demo.opening()) }

    var body: some View {
        if let vouching {
            VouchView(
                vouching: vouching, names: DemoVouch.server.map { [$0: "Servidor"] } ?? [:],
                answer: { typed in self.vouching = typed.map { Vouching(vouching.asked, .confirming(typed: $0)) } }, close: { self.vouching = nil })
        }
    }
}
