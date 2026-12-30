import BridgeCore
import SwiftUI

struct QuietFooter: PreferenceKey {
    static let defaultValue = false
    static func reduce(value: inout Bool, nextValue: () -> Bool) { value = value || nextValue() }
}

struct JoinActs {
    var send: (String) -> Void
    var again: () -> Void
    var close: () -> Void
    var account: () -> Void
    var openAgent: () -> Void
    var rename: ((String) -> Void)?
}

struct JoinView: View {
    let joining: Joining
    let name: String?
    let acts: JoinActs
    var place: ([HostMachine]) -> String = { Vouching.place($0, names: [:], among: []) }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            VStack(alignment: .leading, spacing: 4) {
                Button(action: acts.close) { Label("Ponte", systemImage: "chevron.left").scaledFont(.callout) }
                    .buttonStyle(.plain)
                    .foregroundStyle(.quietText)
                Text("Juntar computador").scaledFont(.largeTitle) { $0.bold() }
            }
            VStack(spacing: 14) {
                VStack(spacing: 8) { step }
                    .multilineTextAlignment(.center)
                    .padding(.horizontal, 24)
                    .padding(.vertical, 16)
                    .frame(maxWidth: 620, minHeight: 280)
                    .cardGlass(in: .rect(cornerRadius: 18))
                JoinSteps(joining: joining)
            }
            .frame(maxWidth: .infinity)
        }
        .preference(key: QuietFooter.self, value: true)
    }

    private static let onLinux = "Num Linux, escreva bridge-host join no terminal dele."

    @ViewBuilder private var step: some View {
        switch joining {
        case .calling:
            icons("laptopcomputer", "pc")
            title("Falando com o servidor…")
            cancel(until: nil)
        case .waiting:
            icons("laptopcomputer", "pc")
            title("Abra “Juntar computador” no outro também")
            line("Nele, entre na Bridge com a mesma conta e deixe esta tela aberta nos dois.")
            WithCommand(Self.onLinux).fixedSize(horizontal: false, vertical: true).scaledFont(.callout)
            CopyCommand(Self.onLinux)
            cancel(until: nil)
        case .numbers(let meeting): JoinNumbers(meeting: meeting, acts: acts)
        case .confirming(let meeting, let typed):
            icons("touchid")
            title("Confirme com o Touch ID")
            line(Text("O Touch ID vai mostrar o número que você digitou: \(Text(Joining.spaced(typed)).bold())."))
            hint("Sem a confirmação, nada fica ligado.")
            cancel(until: meeting.endsAt)
        case .theirs(let meeting):
            icons("laptopcomputer", "pc")
            title("Falta confirmar no outro computador")
            line("Este já está pronto. Digite lá o número daqui e confirme.")
            JoinDigits(number: meeting.met.number, isMine: true)
            hint("Se ele não confirmar, nada passa entre os dois.")
            cancel(until: meeting.endsAt)
        case .vouch(let meeting, let by):
            icons("laptopcomputer", "pc")
            title("Falta o sim de um computador seu")
            line(place(by))
            JoinDigits(number: meeting.met.number, isMine: true)
            hint("Sem esse sim, nada fica ligado.")
            cancel(until: meeting.endsAt)
        case .joined: JoinedStep(name: name, acts: acts)
        case .unsure:
            mark("questionmark.circle.fill", .decide)
            title("Não sei se o outro terminou")
            line("Junte os dois de novo.")
            HStack(spacing: 8) {
                GrowingButton("Fechar", action: acts.close).buttonStyle(.bordered)
                GrowingButton("Juntar de novo", action: acts.again).buttonStyle(.glassProminent).tint(Tone.live)
            }
        case .failed(let why, _):
            mark("xmark.circle.fill", .alert)
            title(why.title)
            ForEach(why.lines, id: \.self) { line($0) }
            HStack(spacing: 8) {
                if let second = why.second { after(second).buttonStyle(.bordered) }
                if why.first == .close {
                    after(.close).buttonStyle(PlainStrong())
                } else {
                    after(why.first).buttonStyle(.glassProminent).tint(Tone.live)
                }
            }
        }
    }

    private func icons(_ names: String...) -> some View {
        HStack(spacing: 10) { ForEach(names, id: \.self) { Image(systemName: $0) } }.font(.system(size: 34)).accessibilityHidden(true)
    }

    private func mark(_ name: String, _ tone: Tone) -> some View {
        Image(systemName: name).font(.system(size: 40)).foregroundStyle(tone).accessibilityHidden(true)
    }

    private func title(_ words: String) -> some View { Text(words).scaledFont(.title2) { $0.bold() }.fixedSize(horizontal: false, vertical: true) }

    private func line(_ words: String) -> some View { line(Text(words)) }

    private func line(_ words: Text) -> some View { words.fixedSize(horizontal: false, vertical: true) }

    private func hint(_ words: String) -> some View { line(words).scaledFont(.callout) }

    private func after(_ after: Joining.After) -> some View {
        switch after {
        case .again: GrowingButton("Tentar de novo", action: acts.again)
        case .account: GrowingButton("Ver a conta", action: acts.account)
        case .close: GrowingButton("Fechar", action: acts.close)
        }
    }

    private func cancel(until end: Date?) -> some View {
        HStack(spacing: 10) {
            GrowingButton("Cancelar", action: acts.close).buttonStyle(.bordered)
            if let end { JoinLeft(end: end) }
        }
    }
}

private struct PlainStrong: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .fontWeight(.semibold)
            .padding(.horizontal, 12)
            .padding(.vertical, 4)
            .foregroundStyle(Color(nsColor: .windowBackgroundColor))
            .background(Color(nsColor: .labelColor), in: .capsule)
            .opacity(configuration.isPressed ? 0.7 : 1)
            .contentShape(.capsule)
    }
}

struct JoinLeft: View {
    let end: Date

    var body: some View {
        TimelineView(.periodic(from: .now, by: 1)) { context in
            Text(Joining.left(until: end, now: context.date)).monospacedDigit().scaledFont(.callout).foregroundStyle(.quietText)
        }
    }
}

private struct JoinDigits: View {
    @Environment(\.textScale) private var scale
    let number: String
    var isMine = false
    var isActive = false

    var body: some View {
        let digits = Array(number)
        HStack(spacing: 6) {
            ForEach(0..<6, id: \.self) { at in
                Text(at < digits.count ? String(digits[at]) : " ")
                    .scaledFont(.title2) { $0.monospaced().bold() }
                    .frame(width: 34 * scale, height: 38 * scale)
                    .background(.quaternary, in: .rect(cornerRadius: 8))
                    .overlay {
                        if isActive, at == digits.count { RoundedRectangle(cornerRadius: 8).stroke(.primary, lineWidth: 2) }
                    }
                    .padding(.leading, at == 3 ? 10 : 0)
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("O número deste computador: \(digits.map(String.init).joined(separator: " "))")
        .accessibilityHidden(!isMine)
    }
}

struct JoinTyping: View {
    let label: String
    @Binding var typed: String
    let isTyping: FocusState<Bool>.Binding
    let send: () -> Void

    var body: some View {
        JoinDigits(number: typed, isActive: isTyping.wrappedValue)
            .overlay {
                TextField("", text: $typed)
                    .textFieldStyle(.plain)
                    .foregroundStyle(.clear)
                    .tint(.clear)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .contentShape(.rect)
                    .accessibilityLabel(label)
                    .focused(isTyping)
                    .onSubmit(send)
                    .onChange(of: typed) { typed = Joining.digits(typed) }
            }
    }
}

private struct JoinNumbers: View {
    let meeting: Joining.Meeting
    let acts: JoinActs
    @State private var typed = ""
    @State private var opened = Date()
    @FocusState private var isTyping: Bool

    private var isOwn: Bool { Joining.isOwn(typed, meeting.met) }

    var body: some View {
        Text("Achei um computador que diz ser um \(Text(Joining.system(of: meeting.met)).bold()) e \(Joining.entered(meeting.met, now: opened)).")
            .fixedSize(horizontal: false, vertical: true)
        Text("O número deste computador").scaledFont(.callout) { $0.bold() }
        JoinDigits(number: meeting.met.number, isMine: true)
        Text("Digite o número que aparece no outro").scaledFont(.callout) { $0.bold() }.accessibilityHidden(true)
        JoinTyping(label: "Digite o número que aparece no outro", typed: $typed, isTyping: $isTyping, send: send)
            .task { isTyping = true }
        Text(isOwn ? "Esse é o número daqui. Digite o que aparece no outro." : "Digite só um número que você está vendo num computador seu.")
            .scaledFont(.callout)
            .foregroundStyle(isOwn ? AnyShapeStyle(.decideText) : AnyShapeStyle(.primary))
            .fixedSize(horizontal: false, vertical: true)
        HStack(spacing: 10) {
            GrowingButton("Cancelar", action: acts.close).buttonStyle(.bordered)
            GrowingButton("Continuar", action: send)
                .buttonStyle(.glassProminent)
                .tint(Tone.live)
                .disabled(!Joining.isWhole(typed) || isOwn)
            JoinLeft(end: meeting.endsAt)
        }
    }

    private func send() {
        if Joining.isWhole(typed), !isOwn { acts.send(typed) }
    }
}

private struct JoinedStep: View {
    let name: String?
    let acts: JoinActs
    @State private var edited: String?

    private var mine: String { edited ?? name ?? "" }

    var body: some View {
        Image(systemName: "checkmark.circle.fill").font(.system(size: 40)).foregroundStyle(Tone.live).accessibilityHidden(true)
        Text("Os dois estão ligados").scaledFont(.title2) { $0.bold() }
        Text(
            (name.map { "O outro diz chamar-se “\($0)”." } ?? "Ele ainda não disse como se chama.")
                + (acts.rename == nil ? "" : " Você pode dar \(name == nil ? "um" : "outro") nome; ele muda só neste computador.")
        )
        .fixedSize(horizontal: false, vertical: true)
        if acts.rename != nil {
            TextField("Nome do outro computador", text: Binding(get: { mine }, set: { edited = $0 }))
                .textFieldStyle(.roundedBorder)
                .frame(maxWidth: 280)
                .onSubmit(keep)
        }
        HStack(spacing: 8) {
            GrowingButton("Ver na Ponte") {
                keep()
                acts.close()
            }
            .buttonStyle(.bordered)
            GrowingButton("Abrir um agente nele") {
                keep()
                acts.openAgent()
            }
            .buttonStyle(.glassProminent)
            .tint(Tone.live)
        }
    }

    private func keep() {
        let chosen = String(mine.trimmingCharacters(in: .whitespacesAndNewlines).prefix(64))
        if !chosen.isEmpty, chosen != name { acts.rename?(chosen) }
    }
}

private struct JoinSteps: View {
    let joining: Joining

    var body: some View {
        HStack(spacing: 20) {
            ForEach(Array(Joining.steps.enumerated()), id: \.offset) { at, words in
                let isDone = at < joining.step
                let isOpen = at == joining.step && joining == .unsure
                let isBad = at == joining.step && joining.isBad && !isOpen
                Label {
                    Text(words).scaledFont(.callout) { at <= joining.step ? $0.bold() : $0 }
                } icon: {
                    Image(systemName: isDone ? "checkmark.circle.fill" : isBad ? "xmark.circle.fill" : isOpen ? "questionmark.circle.fill" : "circle")
                        .foregroundStyle(
                            isDone
                                ? AnyShapeStyle(Tone.live) : isBad ? AnyShapeStyle(Tone.alert) : isOpen ? AnyShapeStyle(Tone.decide) : AnyShapeStyle(.quietText)
                        )
                }
                .foregroundStyle(at <= joining.step ? AnyShapeStyle(.primary) : AnyShapeStyle(.quietText))
                .accessibilityElement(children: .combine)
                .accessibilityValue(isDone ? "feito" : isBad ? "falhou" : isOpen ? "não se sabe" : at == joining.step ? "agora" : "por fazer")
            }
        }
    }
}

struct JoinDemo: View {
    let demo: DemoJoin
    let close: () -> Void
    @State private var joining: Joining

    static var asked: DemoJoin? {
        let args = CommandLine.arguments
        return args.firstIndex(of: "--demo-computer").flatMap { args.dropFirst($0 + 1).first }.flatMap(DemoJoin.init)
    }

    init(_ demo: DemoJoin, close: @escaping () -> Void) {
        self.demo = demo
        self.close = close
        _joining = State(initialValue: demo.opening())
    }

    var body: some View {
        JoinView(
            joining: joining, name: "Torre",
            acts: JoinActs(
                send: { joining = joining.sending($0) }, again: { joining = .waiting }, close: close, account: close, openAgent: close, rename: { _ in }),
            place: { by in Vouching.place(by, names: by.reduce(into: [:]) { $0[$1] = "Torre" }, among: []) }
        )
        .task(id: joining) {
            guard demo == .join, let news = DemoJoin.next(after: joining) else { return }
            guard (try? await Task.sleep(for: .seconds(2.5))) != nil else { return }
            joining = joining.hearing(news)
        }
    }
}
