import BridgeCore
import SwiftUI

struct EnterView: View {
    static let inBrowser = "Termine de entrar no navegador. Esta tela espera por você."

    let login: AccountModel.Login?
    var logins: [HostProvider] = [.github, .google]
    var closedLine: String?
    var hasLeftOld: Bool?
    var standing: String?
    let enter: (HostProvider) -> Void
    let giveUp: () -> Void
    let change: () -> Void
    let openLog: () -> Void
    @State private var isChanging = false

    static func leftOld(_ hasLeft: Bool) -> String {
        (hasLeft ? "" : "O servidor não respondeu, e ele ainda aparece na conta antiga. ")
            + "Nos seus outros computadores ele ainda aparece, sem ligação. Escolha Esquecer nele, em cada um, antes de juntar de novo."
    }

    private var failure: (HostProvider, LoginFailure)? {
        if case .failed(let provider, let failure) = login { (provider, failure) } else { nil }
    }

    static func says(_ login: AccountModel.Login) -> [String] {
        switch login {
        case .asking(let provider): ["Abrindo o \(provider.site)…"]
        case .browser: [inBrowser]
        case .failed(let provider, let failure): failure.lines(provider)
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text("Perfil").scaledFont(.largeTitle) { $0.bold() }
            if let hasLeftOld {
                card {
                    Text("Este computador saiu da conta antiga").scaledFont(.headline)
                    Text(Self.leftOld(hasLeftOld))
                }
            }
            card {
                Text("Entre com a mesma conta em todos os seus computadores, e eles se encontram.").scaledFont(.headline)
                if let standing { Text(standing) }
                Text("Sem entrar, a Bridge só chega aos outros computadores pela rede de casa.")
                if let closedLine { Text(closedLine) }
                ForEach(login.map(Self.says) ?? [], id: \.self) { Text($0) }
                HStack(spacing: 8) {
                    if login == nil || failure != nil {
                        ForEach(logins, id: \.self) { provider in GrowingButton("Entrar com \(provider.site)") { enter(provider) } }
                    } else {
                        GrowingButton("Cancelar", action: giveUp)
                    }
                    if failure?.1.why == .said(.inAnotherAccount) { GrowingButton("Trocar de conta…") { isChanging = true } }
                    if failure?.1.mayNeedTheLog == true { GrowingButton("Abrir o log", action: openLog) }
                }
                .buttonStyle(.bordered)
            }
        }
        .preference(key: QuietFooter.self, value: true)
        .sheet(isPresented: $isChanging) {
            ProfileSheet(
                ask: .change, profile: nil,
                acts: ProfileActs(rename: { _ in }, leave: {}, change: change, remove: { _ in }, delete: { _ in }, keep: {}, openSite: { _ in })
            ) {}
        }
    }

    private func card(@ViewBuilder _ content: () -> some View) -> some View {
        VStack(alignment: .leading, spacing: 10, content: content)
            .fixedSize(horizontal: false, vertical: true)
            .padding(.horizontal, 18)
            .padding(.vertical, 14)
            .frame(maxWidth: .infinity, alignment: .leading)
            .cardGlass(in: .rect(cornerRadius: 20))
    }
}

struct AwayView: View {
    let owner: AccountOwner
    let isLooking: Bool
    let look: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            PageHeader(title: "Perfil", subtitle: "Sem contato com o servidor. O que é deste computador continua funcionando.")
            HStack(spacing: 14) {
                Face(letter: owner.letter, photo: owner.photo, size: 58)
                Text(verbatim: owner.name.isEmpty ? "A sua conta" : owner.name).scaledFont(.title3) { $0.bold() }.lineLimit(1)
                Spacer(minLength: 0)
                GrowingButton("Tentar de novo", action: look).buttonStyle(.bordered).disabled(isLooking)
            }
            .padding(.horizontal, 18)
            .padding(.vertical, 14)
            .frame(maxWidth: .infinity, alignment: .leading)
            .cardGlass(in: .rect(cornerRadius: 20))
        }
        .preference(key: QuietFooter.self, value: true)
    }
}

struct LiveProfile: View {
    private static let looksAgain = Duration.seconds(15)
    let host: HostModel
    let account: AccountModel

    private var problem: String? {
        if let problem = account.problem { return problem.line }
        guard case .failed(let provider, let failure) = account.login else { return nil }
        return failure.lines(provider).joined(separator: " ")
    }

    private var busy: String? {
        account.isInBrowser ? EnterView.inBrowser : account.doing == nil ? nil : "Falando com o servidor…"
    }

    var body: some View {
        content
            .task { account.look() }
            .sheet(isPresented: Binding(get: { account.hasRemoved && account.account != nil }, set: { if !$0 { account.dismiss() } })) {
                if let seen = account.account {
                    ProfileSheet(ask: .removed, profile: profile(seen), acts: acts) {}
                }
            }
    }

    @ViewBuilder private var content: some View {
        if let seen = account.account {
            ProfileView(profile: profile(seen), acts: acts, problem: problem ?? standing, busy: busy)
        } else if account.isIn == false {
            EnterView(
                login: account.login, logins: account.offered, closedLine: account.closedLine, hasLeftOld: account.hasLeftOld, standing: standing,
                enter: account.enter, giveUp: account.giveUpLogin,
                change: { account.act(.switchAccount) }, openLog: { LogFile().show() }
            )
            .task { await account.seeLogins() }
        } else if account.isSilent {
            AwayView(owner: account.owner, isLooking: account.isLooking, look: account.look)
                .task {
                    while (try? await Task.sleep(for: Self.looksAgain)) != nil {
                        if NSApplication.shared.occlusionState.contains(.visible) { account.look() }
                    }
                }
        } else {
            PageHeader(title: "Perfil", subtitle: "Falando com o servidor…")
        }
    }

    private var standing: String? { host.computers.isEmpty ? nil : ComputerHub.standingLine(account.standing) }

    private func profile(_ seen: HostAccount) -> AccountProfile {
        AccountProfile(account: seen, computers: host.computers, owner: account.owner)
    }

    private var acts: ProfileActs {
        ProfileActs(
            rename: account.rename, leave: { account.act(.logout) }, change: { account.act(.switchAccount) },
            photo: PhotoActs(
                choose: { account.change(.choosePhoto($0)) }, useAccount: { account.change(.useAccountPhoto) },
                remove: { account.change(.removePhoto) }), remove: { account.act(.wasNotMe(number: $0)) },
            delete: { account.act(.deleteAccount(with: $0)) }, keep: { account.act(.cancelDeletion) },
            openSite: { provider in
                let page = provider == .github ? "https://github.com/settings/security" : "https://myaccount.google.com/security"
                if let page = URL(string: page) { NSWorkspace.shared.open(page) }
            })
    }
}

struct LivePonte: View {
    let host: HostModel
    let account: AccountModel
    let profile: () -> Void
    @Environment(AppModel.self) private var app
    @State private var chosen = ComputerHub.home
    @State private var isAsking = false

    private var known: [HostComputer] { host.computers.filter { !$0.waiting } }

    var body: some View {
        if let by = account.whoForgotYou, isAsking || account.joining?.wasForgotten == true {
            let forgot = Set(account.forgotYou.map(\.machine))
            let isAll = by.controls && host.computers.allSatisfy { forgot.contains($0.machine) }
            StartAgainView(
                name: account.names[by.machine], isAll: isAll, mayStart: by.controls, by: by.by.flatMap { account.names[$0] },
                confirms: Vouching.confirms(by.machine, controls: by.controls, among: host.computers), problem: account.problem?.line ?? account.notForgotten,
                isBusy: account.doing != nil,
                forget: {
                    account.act(.forget(by.machine))
                    if !isAll { leave() }
                }, start: { account.act(.startAgain) }, close: leave)
        } else if let joining = account.joining {
            JoinView(
                joining: joining, name: name(joining), acts: acts(joining),
                place: { Vouching.place($0, names: account.names, among: account.account?.machines ?? []) })
        } else {
            BridgeView(
                hub: HubAround(
                    host: host, computers: host.computers, account: account.account?.machines ?? [], links: account.account?.links ?? [],
                    toldNames: account.toldNames, chosen: $chosen,
                    notices: account.forgottenLines
                        + ComputerHub.pontesLines(
                            account.standing, host.reach, among: host.computers, since: account.since),
                    forget: { account.act(.forget($0)) },
                    twin: app.isHomeClosed ? nil : ComputerHub.twin(app.homeMachine, ours: account.here, among: host.computers), standing: account.standing,
                    names: account.names,
                    enter: profile
                ) {
                    if !account.forgotYou.isEmpty {
                        isAsking = true
                    } else if account.isIn == true {
                        account.join()
                    } else {
                        profile()
                    }
                }
            )
            .task { account.look() }
            .task {
                for await _ in NotificationCenter.default.notifications(named: NSApplication.didChangeOcclusionStateNotification).map({ _ in }) {
                    host.watchAll(isInSight)
                }
            }
            .onAppear { host.watchAll(isInSight) }
            .onDisappear { host.watchAll(false) }
            .task(id: known.map(\.id)) { for computer in known { host.look(at: computer) } }
        }
    }

    private var isInSight: Bool { NSApplication.shared.occlusionState.contains(.visible) }

    private func leave() {
        isAsking = false
        account.closeJoining()
    }

    private func machine(_ joining: Joining) -> HostMachine? {
        if case .joined(let machine) = joining { machine } else { nil }
    }

    private func name(_ joining: Joining) -> String? {
        machine(joining).flatMap { machine in host.computers.first { $0.machine == machine } }.map(ComputerHub.name)
    }

    private func acts(_ joining: Joining) -> JoinActs {
        JoinActs(
            send: account.type,
            again: {
                account.closeJoining()
                account.join()
            }, close: account.closeJoining,
            account: {
                account.closeJoining()
                profile()
            },
            openAgent: {
                if let machine = machine(joining) { chosen = machine.text }
                account.closeJoining()
            },
            rename: { if let machine = machine(joining) { account.name(machine, $0) } })
    }
}
