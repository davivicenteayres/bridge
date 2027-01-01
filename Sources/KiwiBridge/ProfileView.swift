import BridgeCore
import SwiftUI

struct ProfileActs {
    var rename: (String) -> Void
    var leave: () -> Void
    var change: (() -> Void)?
    var photo = PhotoActs()
    var remove: (UInt64) -> Void
    var delete: (HostProvider) -> Void
    var keep: () -> Void
    var openSite: (HostProvider) -> Void
}

enum ProfileAsk: Identifiable {
    case leave, change, delete, removed
    var id: Self { self }
}

struct PhotoActs {
    var choose: (HostPhoto) -> Void = { _ in }
    var useAccount: () -> Void = {}
    var remove: () -> Void = {}
}

private struct PhotoButtons: View {
    let owner: AccountOwner
    let acts: PhotoActs
    @State private var isChoosing = false
    @State private var problem: HostPhoto.Problem?

    var body: some View {
        VStack(alignment: .trailing, spacing: 6) {
            GrowingButton("Trocar foto…") { isChoosing = true }
            if owner.hasAccountPhoto, !owner.usesAccountPhoto { GrowingButton("Usar a da conta", action: acts.useAccount) }
            if owner.photo != nil { GrowingButton("Tirar a foto", action: acts.remove) }
            if let problem { Text(problem.line).foregroundStyle(.decideText) }
        }
        .buttonStyle(.bordered)
        .fileImporter(isPresented: $isChoosing, allowedContentTypes: [.image]) { chosen in
            guard case .success(let file) = chosen else { return }
            Task { await read(file) }
        }
    }

    private func read(_ file: URL) async {
        let result = await Task.detached { () -> Result<HostPhoto, HostPhoto.Problem> in
            let isOpen = file.startAccessingSecurityScopedResource()
            defer { if isOpen { file.stopAccessingSecurityScopedResource() } }
            do throws(HostPhoto.Problem) { return .success(try HostPhoto(file: file)) } catch { return .failure(error) }
        }.value
        switch result {
        case .success(let photo):
            problem = nil
            acts.choose(photo)
        case .failure(let why): problem = why
        }
    }
}

struct Face: View {
    @Environment(\.palette) private var palette
    @Environment(\.textScale) private var scale
    @Environment(\.colorScheme) private var scheme
    let letter: String
    var photo: HostPhoto?
    var size = 18.0

    var body: some View {
        if let image = photo?.image {
            Image(decorative: image, scale: 1)
                .resizable()
                .interpolation(.high)
                .frame(width: size * scale, height: size * scale)
                .clipShape(.circle)
        } else {
            initial
        }
    }

    private var initial: some View {
        Group { if letter.isEmpty { Image(systemName: "person.fill") } else { Text(letter) } }
            .font(.system(size: size * 0.55 * scale, weight: .bold))
            .foregroundStyle(palette.tones.map { Color($0.onAccent) } ?? (scheme == .dark ? .black : .white))
            .frame(width: size * scale, height: size * scale)
            .background(letter.isEmpty ? .secondary : palette.accent ?? .accentColor, in: .circle)
            .accessibilityHidden(true)
    }
}

struct ProfileView: View {
    let profile: AccountProfile
    let acts: ProfileActs
    var problem: String?
    var busy: String?
    @State private var ask: ProfileAsk?
    private static let deleting =
        "Tira do nosso servidor tudo o que ele guarda da sua conta."
        + " Fica só um número sem nome, por 30 dias, para avisar os seus computadores."

    init(profile: AccountProfile, acts: ProfileActs, problem: String? = nil, busy: String? = nil, ask: ProfileAsk? = nil) {
        self.profile = profile
        self.acts = acts
        self.problem = problem
        self.busy = busy
        _ask = State(initialValue: ask)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            VStack(alignment: .leading, spacing: 4) {
                Text("Perfil").scaledFont(.largeTitle) { $0.bold() }
                if let problem { Text(problem).foregroundStyle(.decideText).fixedSize(horizontal: false, vertical: true) }
                if problem == nil, let busy { Text(busy).foregroundStyle(.quietText) }
            }
            if let marked = profile.marked {
                alert(marked.title, [marked.who, marked.cancel].compactMap(\.self)) {
                    if profile.account.mayCancel {
                        GrowingButton("Não apagar", action: acts.keep).buttonStyle(.glassProminent).tint(Tone.live)
                    }
                }
            }
            if profile.account.hasNoOwner { blocked }
            NicknameCard(owner: profile.owner, photo: acts.photo, rename: acts.rename)
            line(
                profile.owner.provider.map { "Entrou com o \($0.site)" } ?? "A sua conta",
                "Ligue a verificação em duas etapas \(profile.owner.sites("no")), se ainda não ligou."
            ) {
                if acts.change != nil { GrowingButton("Trocar de conta…") { ask = .change }.buttonStyle(.bordered) }
                GrowingButton("Sair…") { ask = .leave }.buttonStyle(.bordered)
            }
            SettingsCard("Computadores nesta conta") { ForEach(profile.rows) { row($0) } }
            if profile.marked == nil, !profile.account.hasNoOwner {
                line("Apagar a conta", Self.deleting) { delete("Apagar…") }
            }
        }
        .preference(key: QuietFooter.self, value: true)
        .sheet(item: $ask) { ProfileSheet(ask: $0, profile: profile, acts: acts) { ask = .delete } }
    }

    private var blocked: some View {
        let then = profile.marked == nil ? " e peça para apagar a conta: em 7 dias ela recomeça limpa." : "."
        return alert(
            "Esta conta está bloqueada",
            ["Dois computadores se esqueceram um ao outro. Troque a senha \(profile.owner.sites("do"))\(then) Os que não foram esquecidos continuam ligados."]
        ) {
            ForEach(profile.owner.providers, id: \.self) { one in GrowingButton("Abrir o \(one.site)") { acts.openSite(one) }.buttonStyle(.bordered) }
            if profile.marked == nil { delete("Apagar a conta…") }
        }
    }

    private func delete(_ title: String) -> some View {
        GrowingButton(title) { ask = .delete }.buttonStyle(.bordered).foregroundStyle(.alertText)
    }

    private func alert(_ title: String, _ lines: [String], @ViewBuilder buttons: () -> some View) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(title).scaledFont(.headline)
            ForEach(lines, id: \.self) { Text($0).fixedSize(horizontal: false, vertical: true) }
            HStack(spacing: 8) { buttons() }
        }
        .padding(.horizontal, 18)
        .padding(.vertical, 14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .toneGlass(.decide, 0.14, in: .rect(cornerRadius: 20))
    }

    private func line(_ title: String, _ says: String, @ViewBuilder button: () -> some View) -> some View {
        HStack(spacing: 16) {
            VStack(alignment: .leading, spacing: 2) {
                Text(title).scaledFont(.headline)
                Text(says).scaledFont(.callout).foregroundStyle(.quietText).fixedSize(horizontal: false, vertical: true)
            }
            Spacer(minLength: 0)
            button()
        }
        .padding(.horizontal, 18)
        .padding(.vertical, 14)
        .cardGlass(in: .rect(cornerRadius: 20))
    }

    private func row(_ row: AccountProfile.Row) -> some View {
        HStack(spacing: 12) {
            Image(systemName: Self.symbol(row.system)).font(.system(size: 20)).frame(width: 30).foregroundStyle(.quietText).accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text(row.name).bold()
                Text(row.line).scaledFont(.callout).foregroundStyle(.quietText).fixedSize(horizontal: false, vertical: true)
            }
            Spacer(minLength: 0)
            Text(row.tag)
                .scaledFont(.caption) { $0.bold() }
                .foregroundStyle(row.isGood ? AnyShapeStyle(.liveText) : AnyShapeStyle(.quietText))
                .padding(.horizontal, 9)
                .padding(.vertical, 3)
                .background(row.isGood ? AnyShapeStyle(Tone.live.opacity(0.15)) : AnyShapeStyle(.quaternary), in: .capsule)
                .fixedSize()
            if row.mayRemove { GrowingButton("Não fui eu") { acts.remove(row.id) }.buttonStyle(.bordered).fixedSize() }
        }
    }

    private static func symbol(_ system: HostAccount.System) -> String {
        switch system {
        case .mac: "laptopcomputer"
        case .windows: "pc"
        case .linux: "server.rack"
        case .unknown: "desktopcomputer"
        }
    }
}

private struct NicknameCard: View {
    let owner: AccountOwner
    let photo: PhotoActs
    let rename: (String) -> Void
    @State private var edited: String?
    @FocusState private var isEditing: Bool

    var body: some View {
        HStack(spacing: 16) {
            Face(letter: AccountOwner(name: edited ?? owner.name, provider: owner.provider).letter, photo: owner.photo, size: 54)
            VStack(alignment: .leading, spacing: 4) {
                Text("Apelido").scaledFont(.callout)
                TextField("Apelido", text: Binding(get: { edited ?? owner.name }, set: { edited = String($0.prefix(40)) }))
                    .labelsHidden()
                    .textFieldStyle(.roundedBorder)
                    .frame(maxWidth: 300)
                    .focused($isEditing)
                    .onSubmit(keep)
                    .onChange(of: isEditing) { if !isEditing { keep() } }
                Text("É assim que os seus computadores mostram você.").scaledFont(.callout).foregroundStyle(.quietText)
            }
            Spacer(minLength: 0)
            PhotoButtons(owner: owner, acts: photo)
        }
        .padding(.horizontal, 18)
        .padding(.vertical, 14)
        .cardGlass(in: .rect(cornerRadius: 20))
        .task {
            try? await Task.sleep(for: .milliseconds(50))
            isEditing = false
        }
    }

    private func keep() {
        let name = (edited ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        if !name.isEmpty, name != owner.name { rename(name) }
        edited = nil
    }
}

struct ProfileSheet: View {
    @Environment(\.dismiss) private var dismiss
    let ask: ProfileAsk
    let profile: AccountProfile?
    let acts: ProfileActs
    let askToDelete: () -> Void

    private var owner: AccountOwner { profile?.owner ?? .nobody }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            switch ask {
            case .leave:
                title("Sair da conta?")
                text(
                    "Os seus outros computadores deixam de encontrar este até você entrar de novo. As pontes ficam guardadas, e os agentes abertos continuam.")
                buttons("Cancelar") { act("Sair", role: .destructive, acts.leave) }
            case .change:
                title("Trocar de conta?")
                text("As pontes deste computador caem, e você junta os outros de novo com a conta nova. Os agentes continuam.")
                if profile?.isAlone == true {
                    note("Este é o único computador da conta antiga. Ela fica vazia no nosso servidor.")
                    GrowingButton("Apagar a conta antiga…", action: askToDelete).buttonStyle(.link)
                }
                buttons("Cancelar") { act("Trocar de conta", role: .destructive) { acts.change?() } }
            case .delete:
                title("Apagar a conta?")
                text(
                    "O servidor apaga o que guarda dela. Sem a conta, os seus computadores deixam de se encontrar, mesmo em casa. As pontes ficam guardadas e voltam quando eles entrarem de novo nela."
                )
                if let notTold = profile?.notTold {
                    note(notTold)
                }
                if let deleting = profile?.deleting {
                    text(Text("\(Text(deleting.first).bold()) \(deleting.rest)"))
                    buttons("Cancelar") {
                        ForEach(owner.providers, id: \.self) { one in
                            act(owner.provider == nil ? deleting.yes.replacing("de novo", with: "com \(one.site)") : deleting.yes, role: .destructive) {
                                acts.delete(one)
                            }
                        }
                    }
                }
            case .removed:
                title("O computador saiu da sua conta")
                text("Ele não tem ponte com este computador nem com os que estão ligados a este.")
                text(Text("\(Text("Alguém entrou na sua conta \(owner.sites("do")).").bold()) Se você não trocar a senha, essa pessoa entra de novo."))
                text("1. Troque a senha \(owner.sites("do")).\n2. Lá, desconecte os aparelhos que não conhece.")
                buttons("Agora não") { ForEach(owner.providers, id: \.self) { one in act("Abrir o \(one.site)", role: nil) { acts.openSite(one) } } }
            }
        }
        .padding(24)
        .frame(width: 480)
    }

    private func title(_ words: String) -> some View { Text(words).scaledFont(.title2) { $0.bold() } }

    private func text(_ words: String) -> some View { text(Text(words)) }

    private func text(_ words: Text) -> some View { words.fixedSize(horizontal: false, vertical: true) }

    private func note(_ words: String) -> some View {
        text(words)
            .padding(12)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Tone.decide.opacity(0.15), in: .rect(cornerRadius: 10))
    }

    private func act(_ words: String, role: ButtonRole?, _ act: @escaping () -> Void) -> some View {
        GrowingButton(words, role: role) {
            dismiss()
            act()
        }
        .buttonStyle(.borderedProminent)
        .tint(role == .destructive ? Tone.alert : Tone.live)
    }

    private func buttons(_ stay: String, @ViewBuilder act: () -> some View) -> some View {
        HStack(spacing: 8) {
            Spacer(minLength: 0)
            GrowingButton(stay, role: .cancel) { dismiss() }.keyboardShortcut(.cancelAction)
            act()
        }
    }
}

struct ProfileDemo: View {
    let demo: DemoProfile
    @State private var owner: AccountOwner

    init(demo: DemoProfile) {
        self.demo = demo
        _owner = State(initialValue: demo.owner)
    }

    nonisolated static var asked: DemoProfile? {
        let args = CommandLine.arguments
        guard args.contains("--demo") else { return nil }
        return args.firstIndex(of: "--demo-computer").flatMap { args.dropFirst($0 + 1).first }.flatMap(DemoProfile.init)
    }

    private var ask: ProfileAsk? {
        switch demo {
        case .profileDelete: .delete
        case .profileRemoved: .removed
        case .profileSwitch: .change
        case .profile, .profileMarked, .profileElsewhere, .profileBlocked, .profilePhoto, .profileAway, .enter, .enterOther, .enterSwitched, .enterGithub: nil
        }
    }

    var body: some View {
        switch demo {
        case .enter: enter(nil)
        case .enterOther: enter(.failed(.github, LoginFailure(why: .said(.inAnotherAccount), times: 1)))
        case .enterSwitched: enter(nil, hasLeftOld: true)
        case .enterGithub: enter(nil, logins: [.github])
        case .profileAway: AwayView(owner: owner, silent: .server, isLooking: false) {}
        default: profile
        }
    }

    private func enter(_ login: AccountModel.Login?, logins: [HostProvider] = [.github, .google], hasLeftOld: Bool? = nil) -> some View {
        EnterView(login: login, logins: logins, hasLeftOld: hasLeftOld, enter: { _ in }, giveUp: {}, change: {}, openLog: {})
    }

    private var profile: some View {
        ProfileView(
            profile: demo.opening(owner: owner),
            acts: ProfileActs(
                rename: { owner.name = $0 }, leave: {}, change: {},
                photo: PhotoActs(choose: { owner.photo = $0 }, useAccount: { owner.photo = DemoProfile.photo }, remove: { owner.photo = nil }),
                remove: { _ in }, delete: { _ in }, keep: {}, openSite: { _ in }), ask: ask)
    }
}
