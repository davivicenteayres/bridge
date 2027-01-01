import BridgeCore
import SwiftUI

enum FirstOpenTexts {
    static let name = "Bridge"
    static let line = "Todos os seus agentes,\nde onde você estiver."
    static let github = "Entrar com GitHub"
    static let google = "Entrar com Google"
    static let noLogin = "Entrar ainda não funciona nesta versão."
    static let failed = "Não deu pra entrar. Tente de novo."
    static let sealed = "Cifrado de ponta a ponta."
    static let sealedMore = "Nem nós conseguimos ler o que passa entre as suas máquinas."
    static let how = "Como funciona"
    static let howMore =
        "Ao parear, as duas máquinas trocam chaves, e você digita em cada uma o número que aparece na outra. Depois disso, só elas abrem o que passa pela ponte."
    static let skip = "Pular"
    static let welcome = "Boas-vindas à Bridge"
    static let linked = "Suas máquinas estão ligadas. Pode começar."
    static let notLinked = "Pode começar."
    static let start = "Começar"
    static let filmLabel = "Como parear outra máquina"
    static let filmTold =
        "Na outra máquina, abra a Bridge e entre com a mesma conta. Digite em cada uma o número que aparece na outra e confirme com o Touch ID no Mac e o Windows Hello no Windows. Depois, a outra máquina aparece na aba Ponte, e abrir um agente nela é igual a abrir nesta."
}

struct FirstOpenView: View {
    let linked: Bool
    let door: LoginDoor?
    var account: FirstAccount?
    var at: Double?
    var choice: ThemeChoice?
    var book: FirstOpenBook
    let onDone: () -> Void
    @State private var part: FirstOpenAsked.Part
    @State private var jumped = false
    private var chosenColors = ChosenColors()
    @Environment(\.stillMotion) private var still

    init(
        asked: FirstOpenAsked, linked: Bool, door: LoginDoor?, account: FirstAccount? = nil, choice: ThemeChoice? = nil,
        book: FirstOpenBook = FirstOpenColors.book,
        onDone: @escaping () -> Void
    ) {
        self.linked = linked
        self.door = door
        self.account = account
        self.at = asked.at
        self.choice = choice
        self.book = book
        self.onDone = onDone
        _part = State(initialValue: asked.part)
    }

    private var colors: FirstOpenColors { chosenColors.colors(choice, book: book) }

    var body: some View {
        let colors = colors
        ZStack {
            FirstOpenBackdrop(colors: colors)
            switch account?.hasEntered == true ? .film : part {
            case .login:
                FirstOpenPlayer(at: at, still: FirstOpen.loop.lowerBound) { t in
                    FirstOpenLogin(t: t, calm: still, colors: colors, door: door, account: account) { part = .film }
                }
                .task { await account?.model.seeLogins() }
            case .film:
                FirstOpenPlayer(at: at, still: jumped ? 5 : FirstOpen.welcomeAt + 5) { t in
                    FirstOpenFilm(t: jumped ? t + FirstOpen.welcomeAt : t, calm: still, linked: linked, colors: colors, onDone: onDone) {
                        jumped = true
                    }
                }
                .id(jumped)
            }
        }
        .foregroundStyle(colors[.ink])
        .tint(colors[.live])
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .toolbar(removing: .title)
        .toolbarBackgroundVisibility(.hidden, for: .windowToolbar)
    }
}

struct FirstOpenBackdrop: View {
    let colors: FirstOpenColors

    var body: some View {
        EllipticalGradient(
            colors: [colors[.backdropTop], colors[.backdropBottom]], center: UnitPoint(x: 0.5, y: 0.3), startRadiusFraction: 0, endRadiusFraction: 0.8
        )
        .ignoresSafeArea()
    }
}

struct FirstOpenPlayer<Content: View>: View {
    let at: Double?
    let still: Double
    @ViewBuilder let content: (Double) -> Content
    @State private var clock = FirstOpenClock()
    @Environment(\.appearsActive) private var inFront

    var body: some View {
        if let at {
            content(at)
        } else {
            TimelineView(AnimationTimelineSchedule(minimumInterval: 1 / FirstOpenCanvas.framesPerSecond, paused: !inFront)) { moment in
                content(clock.elapsed == 0 && !inFront ? still : clock.elapsed)
                    .onChange(of: moment.date) { _, now in
                        if inFront { clock.tick(now) }
                    }
            }
            .onChange(of: inFront) { _, front in
                if !front { clock.pause() }
            }
        }
    }
}

struct FirstOpenButton: ButtonStyle {
    let colors: FirstOpenColors
    var height = 52.0
    @Environment(\.textScale) private var scale
    @Environment(\.isEnabled) private var enabled

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: 16.5 * scale, weight: .semibold))
            .foregroundStyle(colors[.onButton])
            .frame(maxWidth: .infinity, minHeight: height)
            .background(colors[.button].opacity(configuration.isPressed ? 0.85 : 1), in: .rect(cornerRadius: 13))
            .contentShape(.rect(cornerRadius: 13))
            .opacity(enabled ? 1 : 0.6)
    }
}

struct FirstOpenLogin: View {
    static let hub = CGRect(x: 0, y: 60, width: 850, height: 680)
    static let icon = CGRect(x: -70, y: -46, width: 140, height: 90)

    let t: Double
    let calm: Bool
    let colors: FirstOpenColors
    let door: LoginDoor?
    let account: FirstAccount?
    let onEntered: () -> Void
    @State private var entering = false
    @State private var problem: String?
    @State private var explains = false
    @Environment(\.textScale) private var scale
    @AccessibilityFocusState private var reads: Bool

    var body: some View {
        GeometryReader { proxy in
            let compact = proxy.size.height < 620
            let column = max(300, proxy.size.width * 430 / 1280)
            HStack(spacing: 0) {
                FirstOpenCanvas(layers: [.init(alpha: 1, shapes: FirstOpen.login(t, calm: calm))], view: Self.hub, colors: colors)
                ViewThatFits(in: .vertical) {
                    login(compact: compact).frame(width: 280)
                    ScrollView { login(compact: compact).frame(width: 280).frame(maxWidth: .infinity) }
                        .scrollEdgeEffectHidden()
                }
                .frame(width: column)
            }
        }
        .ignoresSafeArea()
    }

    func login(compact: Bool) -> some View {
        VStack(spacing: 0) {
            FirstOpenCanvas(layers: [.init(alpha: 1, shapes: FirstOpen.icon(t, calm: calm))], view: Self.icon, colors: colors)
                .frame(width: compact ? 84 : 140, height: compact ? 54 : 90)
            Text(FirstOpenTexts.name)
                .font(.system(size: (compact ? 26 : 40) * scale, weight: .heavy))
                .accessibilityAddTraits(.isHeader)
                .accessibilityFocused($reads)
                .padding(.top, compact ? 0 : 22)
            Text(FirstOpenTexts.line)
                .font(.system(size: (compact ? 15 : 18.5) * scale, weight: .medium))
                .multilineTextAlignment(.center)
                .lineSpacing(compact ? 1 : 3)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.top, compact ? 4 : 9)
                .padding(.bottom, compact ? 12 : 28)
            VStack(spacing: 12) {
                if offered.contains(.github) { Button(FirstOpenTexts.github) { enter(.github) } }
                if offered.contains(.google) { Button(FirstOpenTexts.google) { enter(.google) } }
            }
            .buttonStyle(FirstOpenButton(colors: colors, height: compact ? 42 : 52))
            .disabled(isGoing)
            Text(says ?? " ")
                .font(.system(size: 14.5 * scale))
                .multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityHidden(says == nil)
                .padding(.top, 12)
                .padding(.bottom, compact ? 4 : 9)
            if let account, !account.acts.isEmpty {
                HStack(spacing: 18) {
                    ForEach(account.acts, id: \.self) { act in
                        Button(act.rawValue) { account.run(act) }.buttonStyle(.plain).foregroundStyle(colors[.link])
                    }
                }
                .font(.system(size: 14 * scale))
                .padding(.bottom, compact ? 6 : 14)
            }
            sealed
        }
        .padding(.top, compact ? 0 : 32)
        .offset(x: compact ? 0 : -9)
        .onAppear { reads = true }
    }

    private var sealed: some View {
        HStack(alignment: .top, spacing: 10) {
            Image(systemName: "lock.fill")
                .font(.system(size: 18))
                .foregroundStyle(colors[.live])
                .frame(width: 16)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 5) {
                Text(FirstOpenTexts.sealed).font(.system(size: 14.5 * scale, weight: .semibold))
                Text(FirstOpenTexts.sealedMore).foregroundStyle(colors[.soft])
                Button(FirstOpenTexts.how) { explains.toggle() }
                    .buttonStyle(.plain)
                    .foregroundStyle(colors[.link])
                    .padding(.top, 4)
                if explains { Text(FirstOpenTexts.howMore).foregroundStyle(colors[.soft]) }
            }
            .lineSpacing(2)
            .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
        }
        .font(.system(size: 14 * scale))
    }

    private var offered: [HostProvider] { account?.model.offered ?? [.github, .google] }
    private var isGoing: Bool { account?.isGoing ?? entering }
    private var says: String? { account == nil ? problem : account?.says }

    private func enter(_ provider: LoginAccount) {
        if let account { return account.model.enter(provider == .github ? .github : .google) }
        guard let door else {
            problem = FirstOpenTexts.noLogin
            return
        }
        entering = true
        problem = nil
        Task {
            do {
                try await door.enter(provider)
                onEntered()
            } catch {
                entering = false
                problem = FirstOpenTexts.failed
            }
        }
    }
}

struct FirstOpenFilm: View {
    static let stage = CGRect(x: 0, y: 0, width: 1280, height: 800)

    let t: Double
    let calm: Bool
    let linked: Bool
    let colors: FirstOpenColors
    let onDone: () -> Void
    let onSkip: () -> Void
    @Environment(\.textScale) private var scale

    var body: some View {
        GeometryReader { proxy in
            ZStack(alignment: .topTrailing) {
                FirstOpenCanvas(layers: FirstOpen.film(t, calm: calm, here: .mac), view: Self.stage, colors: colors)
                    .ignoresSafeArea()
                if t < FirstOpen.welcomeAt {
                    Color.clear
                        .accessibilityElement()
                        .accessibilityLabel(FirstOpenTexts.filmLabel)
                        .accessibilityValue(FirstOpenTexts.filmTold)
                    Button(FirstOpenTexts.skip, action: onSkip)
                        .buttonStyle(.plain)
                        .font(.system(size: 14.5 * scale, weight: .semibold))
                        .frame(minWidth: 92, minHeight: 36)
                        .background(colors[.control], in: .rect(cornerRadius: 11))
                        .overlay { RoundedRectangle(cornerRadius: 11).strokeBorder(colors[.ring], lineWidth: 1.5) }
                        .padding(.trailing, 38)
                        .padding(.top, max(0, 34 - proxy.safeAreaInsets.top))
                } else {
                    FirstOpenWelcome(
                        words: FirstOpen.welcomeWords(t - FirstOpen.welcomeAt, calm: calm), linked: linked, colors: colors, onStart: onDone
                    )
                    .ignoresSafeArea()
                }
            }
        }
    }
}

struct FirstOpenWelcome: View {
    let words: FirstOpen.WelcomeWords
    let linked: Bool
    let colors: FirstOpenColors
    let onStart: () -> Void
    @Environment(\.textScale) private var scale

    var body: some View {
        GeometryReader { proxy in
            let place = FirstOpen.WelcomePlace(width: proxy.size.width, height: proxy.size.height, textScale: scale)
            ZStack {
                VStack(spacing: FirstOpen.WelcomePlace.gap) {
                    Text(FirstOpenTexts.welcome)
                        .font(.system(size: FirstOpen.WelcomePlace.title * place.words, weight: .heavy))
                        .opacity(words.title)
                        .offset(y: words.rise)
                        .accessibilityAddTraits(.isHeader)
                    Text(linked ? FirstOpenTexts.linked : FirstOpenTexts.notLinked)
                        .font(.system(size: FirstOpen.WelcomePlace.line * place.words))
                        .foregroundStyle(colors[.soft])
                        .opacity(words.line)
                        .offset(y: words.rise)
                }
                .fixedSize()
                .position(x: proxy.size.width / 2, y: place.wordsY)
                Button(FirstOpenTexts.start, action: onStart)
                    .buttonStyle(FirstOpenButton(colors: colors, height: 50))
                    .keyboardShortcut(.defaultAction)
                    .frame(width: 190)
                    .opacity(words.button)
                    .disabled(words.button <= 0)
                    .position(x: proxy.size.width / 2, y: place.buttonY)
            }
        }
    }
}
