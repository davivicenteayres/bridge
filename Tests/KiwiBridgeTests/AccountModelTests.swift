import AppKit
import Foundation
import Synchronization
import Testing

@testable import BridgeCore
@testable import KiwiBridge

private actor AskedDesk: HostDesk {
    nonisolated let events: AsyncStream<HostEvent>
    private(set) var asked: [HostRequest] = []
    private(set) var typed: [String] = []
    private(set) var cancelled: [UInt64] = []
    private(set) var opened: [UInt64: HostPhoto?] = [:]
    private var unasked: HostUnasked?
    private let types: Bool
    private var last: UInt64 = 0

    init(unasked: HostUnasked? = nil, types: Bool = true) {
        self.unasked = unasked
        self.types = types
        (events, _) = AsyncStream.makeStream()
    }

    func start() {}
    func stop() {}
    func resume() {}
    func number() -> UInt64 {
        last += 1
        return last
    }
    func ask(_ request: HostRequest, as errand: UInt64) throws(HostUnasked) {
        asked.append(request)
        if let unasked { throw unasked }
    }
    func opens() { unasked = nil }
    func cancel(_ errand: UInt64) { cancelled.append(errand) }
    func typed(_ number: String, for errand: UInt64) -> Bool {
        typed.append(number)
        return types
    }
    func goesOn(_ errand: UInt64) {}
    func watch(_ isWatched: Bool) {}
    func openedPhoto(_ number: UInt64, _ pixels: HostPhoto?) { opened[number] = .some(pixels) }
}

private final class Someone: OwnerCheck {
    private let answer: OwnerAnswer
    private let said = Mutex<[String]>([])

    init(_ answer: OwnerAnswer) { self.answer = answer }

    var reasons: [String] { said.withLock { $0 } }
    var canAsk: Bool { answer != .unavailable }

    func confirm(reason: String) async -> OwnerAnswer {
        said.withLock { $0.append(reason) }
        return answer
    }
}

@MainActor @Suite("A conta, o login e o juntar, com o anfitrião")
struct AccountModelTests {
    private let ana = HostYou(machine: nil, name: "Ana", provider: .github, photo: nil, hasAccountPhoto: true, usesAccountPhoto: false)
    private let seen = HostAccount(hasNoOwner: false, deletesNow: true, mayCancel: false, deletion: nil, notDelivered: [], machines: [])
    private let met = HostMet(number: "482915", secondsLeft: 300, with: .init(number: 2, since: 5, saysItIs: .windows, enteredByCode: false))

    private func model(_ desk: AskedDesk, opens: Bool = true) -> AccountModel {
        let model = AccountModel(desk: desk, now: { .distantPast })
        model.openPage = { _ in opens }
        model.hear(.you(ana))
        return model
    }

    private func asked(_ desk: AskedDesk, _ count: Int) async throws {
        for _ in 0..<400 where await desk.asked.count < count { try await Task.sleep(for: .milliseconds(5)) }
        #expect(await desk.asked.count == count)
        try await Task.sleep(for: .milliseconds(5))
    }

    @Test("só a tela de entrar pergunta que entradas há, e até lá só há o GitHub")
    func logins() async throws {
        let desk = AskedDesk()
        let model = model(desk)
        var times = 0
        model.asksLogins = {
            times += 1
            return AsyncStream {
                $0.yield([.github, .google]); $0.finish()
            }
        }
        model.look()
        try await asked(desk, 1)
        #expect(times == 0 && model.offered == [.github] && model.closedLine == nil)
        await model.seeLogins()
        #expect(times == 1 && model.offered == [.github, .google])
    }

    @Test("entrar passa pelo navegador e lê a conta")
    func entering() async throws {
        let desk = AskedDesk()
        let model = model(desk)
        var fronts = 0
        model.comeToFront = { fronts += 1 }
        model.enter(.github)
        #expect(model.login == .asking(.github))
        try await asked(desk, 1)
        model.hear(.opens(errand: 1, URL(filePath: "/")))
        #expect(model.login == .browser(.github))
        model.hear(.news(errand: 1, .ended(.entered(name: "Ana"))))
        #expect(model.login == nil)
        try await asked(desk, 2)
        #expect(await desk.asked == [.login(with: .github), .account])
        model.hear(.news(errand: 2, .ended(.account(seen))))
        #expect(model.isIn == true && model.account == seen)
        #expect(fronts == 1)
    }

    @Test("uma página que não abre para o login, conta a falha e volta a ler a conta")
    func aPageThatDoesNotOpen() async throws {
        let desk = AskedDesk()
        let model = model(desk, opens: false)
        model.enter(.google)
        try await asked(desk, 1)
        model.hear(.opens(errand: 1, URL(filePath: "/")))
        #expect(model.login == .failed(.google, LoginFailure(why: .noPage, times: 1)))
        try await asked(desk, 2)
        #expect(await desk.cancelled == [1])
        #expect(await desk.asked.last == .account)
    }

    @Test("só um sim, ou um Mac sem senha, pede para apagar a conta", arguments: [OwnerAnswer.approved, .unavailable, .cancelled, .failed])
    func deletingAsksWhoIsThere(answer: OwnerAnswer) async throws {
        let desk = AskedDesk()
        let model = model(desk)
        let someone = Someone(answer)
        model.presence = someone
        model.act(.deleteAccount(with: .github))
        #expect(model.isConfirming && model.doing == .deleteAccount(with: .github))
        #expect(await desk.asked.isEmpty)
        let goes = answer == .approved || answer == .unavailable
        try await asked(desk, goes ? 1 : 0)
        for _ in 0..<400 where model.isConfirming { try await Task.sleep(for: .milliseconds(5)) }
        #expect(await desk.asked == (goes ? [.deleteAccount(with: .github)] : []))
        #expect(someone.reasons == ["apagar a sua conta da Bridge"])
        #expect(!model.isConfirming && (model.doing != nil) == goes)
        #expect(model.problem?.line == (answer == .failed ? "Não deu para confirmar que é você. Nada foi apagado." : nil))
    }

    @Test("desistir de apagar, sair e trocar de conta não perguntam quem está ali", arguments: [HostRequest.cancelDeletion, .logout, .switchAccount])
    func nothingElseAsksWhoIsThere(request: HostRequest) async throws {
        let desk = AskedDesk()
        let model = model(desk)
        let someone = Someone(.cancelled)
        model.presence = someone
        model.act(request)
        try await asked(desk, 1)
        #expect(await desk.asked == [request] && someone.reasons.isEmpty)
    }

    @Test("a folha diz quem confirma, e quando este Mac não tem como")
    func whoConfirmsTheDeletion() {
        let model = model(AskedDesk())
        model.presence = Someone(.approved)
        #expect(model.deleteProof == "Antes, este Mac confirma que é você, com o Touch ID ou a senha dele.")
        model.presence = Someone(.unavailable)
        #expect(model.deleteProof == "Este Mac não tem senha nem Touch ID. Só entrar de novo na conta confirma que é você.")
    }

    @Test("sem lista de computadores ninguém entrou, e um servidor calado não muda nada")
    func whoIsIn() async throws {
        let closed = AskedDesk(unasked: .nothingKept)
        let out = model(closed)
        out.look()
        try await asked(closed, 1)
        #expect(out.isIn == false)

        let desk = AskedDesk()
        let model = model(desk)
        model.look()
        try await asked(desk, 1)
        model.hear(.news(errand: 1, .ended(.account(seen))))
        model.look()
        try await asked(desk, 2)
        model.hear(.news(errand: 2, .ended(.notDone(.noAnswer))))
        #expect(model.isIn == true && model.account == seen)
    }

    @Test("abrir com o servidor calado não pede para entrar, e a conta volta quando ele responde")
    func openingWithASilentServer() async throws {
        let desk = AskedDesk()
        let model = model(desk)
        for (at, why) in [HostAccountWhy.noAnswer, .failed].enumerated() {
            model.look()
            try await asked(desk, at + 1)
            #expect(model.isLooking)
            model.hear(.news(errand: UInt64(at + 1), .ended(.notDone(why))))
            #expect(model.isIn == nil && model.account == nil && model.silent == .server && !model.isLooking)
            #expect(model.owner.name == "Ana")
        }
        model.look()
        try await asked(desk, 3)
        #expect(model.silent == .server && model.isLooking)
        model.hear(.news(errand: 3, .ended(.account(seen))))
        #expect(model.isIn == true && model.account == seen && model.silent == nil)
    }

    @Test("o que está guardado aqui e não abre não é razão para pedir para entrar")
    func whatIsKeptAndDoesNotOpen() async throws {
        let desk = AskedDesk(unasked: .notOpen)
        let model = model(desk)
        model.look()
        try await asked(desk, 1)
        #expect(model.isIn == nil && model.silent == .here && !model.isLooking)
        await desk.opens()
        model.look()
        try await asked(desk, 2)
        model.hear(.news(errand: 2, .ended(.account(seen))))
        #expect(model.isIn == true && model.account == seen && model.silent == nil)
    }

    @Test("desistir logo depois de pedir não pede nada")
    func givingUpAtOnce() async throws {
        let desk = AskedDesk()
        let model = model(desk)
        model.enter(.github)
        model.giveUpLogin()
        try await asked(desk, 1)
        #expect(await desk.asked == [.account] && model.login == nil)
    }

    @Test("o número digitado vai uma vez, e se não chegar volta à caixa", arguments: [true, false])
    func typing(arrives: Bool) async throws {
        let desk = AskedDesk(types: arrives)
        let model = model(desk)
        model.join()
        #expect(model.joining == .calling)
        try await asked(desk, 1)
        model.hear(.news(errand: 1, .waitsForOther))
        #expect(model.joining == .waiting)
        model.hear(.news(errand: 1, .met(met)))
        model.type("730264")
        model.type("730264")
        #expect(model.joining?.step == 3)
        for _ in 0..<400 where await desk.typed.isEmpty { try await Task.sleep(for: .milliseconds(5)) }
        try await Task.sleep(for: .milliseconds(20))
        #expect(await desk.typed == ["730264"])
        #expect(model.joining?.step == (arrives ? 3 : 2))
    }

    @Test("se o programa fecha a meio, só há dúvida depois de o número seguir", arguments: [true, false])
    func closingInTheMiddle(isSent: Bool) async throws {
        let desk = AskedDesk()
        let model = model(desk)
        model.join()
        try await asked(desk, 1)
        model.hear(.news(errand: 1, .met(met)))
        if isSent { model.type("730264") }
        model.hear(.closed(.hostGone, left: [1]))
        #expect((model.joining == .unsure) == isSent && model.joining?.isBad == true)
    }

    @Test("sair guarda quem é a pessoa; uma recusa não muda nada e diz porquê")
    func leaving() async throws {
        let desk = AskedDesk()
        let model = model(desk)
        model.act(.logout)
        try await asked(desk, 1)
        model.hear(.news(errand: 1, .ended(.notDone(.moving))))
        #expect(model.problem == .refused(.moving) && model.doing == nil && model.owner == AccountOwner(ana))
        try await asked(desk, 2)
        model.act(.logout)
        try await asked(desk, 3)
        #expect(model.problem == nil)
        model.hear(.news(errand: 3, .ended(.leftAccount)))
        #expect(model.isIn == false && model.owner == AccountOwner(ana))
    }

    @Test("o apelido novo aparece logo, e volta o antigo se não ficou guardado")
    func renaming() async throws {
        let desk = AskedDesk()
        let model = model(desk)
        model.act(.logout)
        try await asked(desk, 1)
        model.rename("Bia")
        #expect(model.owner.name == "Bia" && model.doing == .logout)
        try await asked(desk, 2)
        model.hear(.news(errand: 2, .ended(.notDone(.failed))))
        #expect(model.owner == AccountOwner(ana) && model.problem == .refused(.failed) && model.doing == .logout)
        model.change(.useAccountPhoto)
        try await asked(desk, 3)
        model.hear(.news(errand: 3, .ended(.notDone(.notThere))))
        #expect(model.problem == .noAccountPhoto)
        model.rename("Bia")
        try await asked(desk, 4)
        model.hear(.you(HostYou(machine: nil, name: "Bia", provider: nil, photo: nil, hasAccountPhoto: false, usesAccountPhoto: false)))
        model.hear(.news(errand: 4, .ended(.youChanged)))
        #expect(model.owner.name == "Bia" && model.problem == nil && model.owner.sites { Words.ProfilePage.inSite(site: $0.site) } == "no GitHub ou no Google")
        #expect(await desk.asked == [.logout, .renameMe("Bia"), .useAccountPhoto, .renameMe("Bia")])
    }

    @Test("um computador só saiu quando o servidor o diz")
    func removing() async throws {
        let desk = AskedDesk()
        let model = model(desk)
        model.act(.wasNotMe(number: 4))
        #expect(!model.hasRemoved && model.doing != nil)
        try await asked(desk, 1)
        model.hear(.news(errand: 1, .ended(.accountChanged)))
        #expect(model.hasRemoved && model.doing == nil)
    }

    @Test("esquecer diz quem ainda não soube, e acaba quando todos sabem")
    func forgetting() async throws {
        let tower = try #require(HostMachine(String(repeating: "02", count: 32)))
        let server = try #require(HostMachine(String(repeating: "03", count: 32)))
        let desk = AskedDesk()
        let model = model(desk)
        let known = [(tower, "Torre"), (server, "Servidor")].map {
            HostComputer(machine: $0.0, name: $0.1, system: nil, controls: false, waiting: false)
        }
        model.hear(.computers(known))
        model.act(.forget(tower))
        try await asked(desk, 1)
        model.hear(.computers(Array(known.dropFirst())))
        model.hear(.forgotten([HostForgotten(machine: tower, notTold: [server])]))
        model.hear(.news(errand: 1, .ended(.forgot)))
        #expect(model.forgottenLines == ["“Torre” foi esquecido. Ainda não soube: Servidor."])
        model.hear(.forgotten([]))
        #expect(model.forgottenLines == ["“Torre” foi esquecido."])
    }

    @Test("esquecer sem a confirmação não esquece ninguém, e a caixa diz quem sai e de onde")
    func forgettingWithoutConfirming() async throws {
        let machines = try ["02", "03", "01"].map { try #require(HostMachine(String(repeating: $0, count: 32))) }
        let bridge = try #require(BridgeName(String(repeating: "ab", count: 16)))
        let desk = AskedDesk()
        let model = model(desk)
        let request = HostRequest.forget(machines[0])
        model.hear(
            .computers(
                [(machines[0], "Torre"), (machines[1], "Servidor")].map {
                    HostComputer(machine: $0.0, name: $0.1, system: nil, controls: $0.1 == "Torre", waiting: false)
                }))
        model.act(request)
        try await asked(desk, 1)
        let box = HostBox(errand: 1, request: request, shows: .leaves(machines[1]), bridge: bridge, text: "")
        #expect(model.shown(box) == HostShown(agent: "Torre", there: "Servidor"))
        model.hear(.news(errand: 1, .ended(.notConfirmed)))
        #expect(model.forgottenLines == ["Não foi confirmado. Ninguém foi esquecido."] && model.problem == nil)
        try await asked(desk, 2)
        model.act(request)
        try await asked(desk, 3)
        model.hear(.news(errand: 3, .ended(.boxFailed)))
        #expect(model.forgottenLines == ["Não deu para abrir a confirmação, e ninguém foi esquecido. Tente de novo."])
    }

    @Test("começar do zero esquece o dono e quem nos esqueceu; com um agente a mudar, nada muda")
    func startingAgain() async throws {
        let tower = try #require(HostMachine(String(repeating: "02", count: 32)))
        let desk = AskedDesk()
        let model = model(desk)
        let server = try #require(HostMachine(String(repeating: "03", count: 32)))
        let (byServer, byTower) = (HostForgotYou(machine: server, controls: false), HostForgotYou(machine: tower, controls: true))
        model.hear(.forgotYou(by: [byServer]))
        #expect(model.whoForgotYou == byServer)
        model.hear(.forgotYou(by: [byServer, byTower]))
        #expect(model.whoForgotYou == byTower)
        model.hear(.standing(.cut))
        #expect(model.standing == .cut)
        model.act(.startAgain)
        try await asked(desk, 1)
        model.hear(.news(errand: 1, .ended(.notDone(.moving))))
        #expect(model.problem == .refused(.moving) && model.forgotYou == [byServer, byTower] && model.owner == AccountOwner(ana))
        try await asked(desk, 2)
        model.act(.startAgain)
        try await asked(desk, 3)
        model.hear(.news(errand: 3, .ended(.startAgain)))
        #expect(model.isIn == false && model.forgotYou.isEmpty && model.owner == .nobody)
        #expect(Joining.calling.hearing(.ended(.notDone(.forgottenHere))).wasForgotten)
        #expect(!Joining.calling.hearing(.ended(.notDone(.wrongNumber))).wasForgotten)
    }

    @Test("trocar de conta sai da antiga e diz o que falta nos outros; com um agente a mudar, nada muda")
    func switchingAccount() async throws {
        let desk = AskedDesk()
        let model = model(desk)
        model.act(.switchAccount)
        try await asked(desk, 1)
        model.hear(.news(errand: 1, .ended(.notDone(.moving))))
        #expect(model.problem == .refused(.moving) && model.owner == AccountOwner(ana) && model.hasLeftOld == nil)
        try await asked(desk, 2)
        model.act(.switchAccount)
        try await asked(desk, 3)
        model.hear(.news(errand: 3, .ended(.switchedAccount(hasLeft: false))))
        #expect(model.isIn == false && model.hasLeftOld == false && model.owner == .nobody)
        #expect(EnterView.leftOld(false).hasPrefix("O servidor não respondeu") && EnterView.leftOld(true).hasPrefix("Nos seus outros"))
        model.enter(.google)
        try await asked(desk, 4)
        model.hear(.news(errand: 4, .ended(.entered(name: "Ana"))))
        #expect(model.hasLeftOld == nil && model.isIn == true)
        #expect(LoginFailure(why: .said(.notOpenYet), times: 2).lines(.github) == ["A Bridge ainda não está aberta a novas contas."])
    }

    @Test("o log só se oferece à segunda falha a abrir")
    func theLog() {
        #expect(!LoginFailure(why: .lost, times: 1).mayNeedTheLog && LoginFailure(why: .lost, times: 2).mayNeedTheLog)
        #expect(!LoginFailure(why: .said(.expired), times: 2).mayNeedTheLog)
        #expect(LoginFailure(why: .lost, times: 1).lines(.github) == ["A Bridge não conseguiu abrir o login. Tente de novo."])
        #expect(LoginFailure(why: .said(.saidNo), times: 1).lines(.google) == ["O Google não autorizou a entrada."])
    }

    @Test("na primeira abertura, o login diz onde vai e tem sempre uma saída; o filme só vem depois de entrar")
    func firstOpening() async throws {
        let desk = AskedDesk()
        let model = model(desk)
        var went: [String] = []
        let first = FirstAccount(model: model, onProfile: { went.append("perfil") }, onOpenLog: { went.append("log") })
        #expect(!first.hasEntered && !first.isGoing && first.says == nil && first.acts.isEmpty)

        model.enter(.google)
        #expect(first.isGoing && first.says == "Abrindo o Google…" && first.acts == [.giveUp])
        try await asked(desk, 1)
        first.run(.giveUp)
        #expect(!first.isGoing && first.says == nil && first.acts == [.later])
        try await asked(desk, 2)

        model.enter(.google)
        try await asked(desk, 3)
        model.hear(.news(errand: 3, .ended(.notDone(.inAnotherAccount))))
        #expect(!first.isGoing && first.acts == [.change])
        first.run(.change)
        #expect(went == ["perfil"])
    }

    @Test("sem resposta, a entrada di-lo e deixa seguir; seguir sem conta para a tentativa de vez")
    func aSilentServer() async throws {
        let desk = AskedDesk()
        let model = AccountModel(desk: desk, now: { .distantPast }, patience: .milliseconds(30))
        var (pages, wentOn) = (0, 0)
        model.openPage = { _ in
            pages += 1
            return true
        }
        let first = FirstAccount(model: model, onProfile: {}, onLater: { wentOn += 1 })
        model.enter(.github)
        #expect(first.acts == [.giveUp])
        try await asked(desk, 1)
        for _ in 0..<100 where first.acts == [.giveUp] { try await Task.sleep(for: .milliseconds(10)) }
        #expect(first.acts == [.giveUp, .later] && first.isGoing && first.says == "Sem resposta até agora. Ainda tentando…")
        first.run(.later)
        #expect(wentOn == 1 && !first.isGoing && model.login == nil)
        let page = try #require(URL(string: "https://bridge.example/go/x"))
        model.hear(.opens(errand: 1, page))
        #expect(pages == 0 && model.login == nil)
        model.enter(.github)
        #expect(first.acts == [.giveUp])
    }

    @Test("a porta é só de quem nunca usou a Bridge, e quem deixou para depois vê o filme ao entrar")
    func onlyTheNew() {
        func wanted(demo: Bool = false, answered: Bool = false, introduced: Bool = false, owed: Bool = false, isIn: Bool = false) -> Bool {
            FirstAccount.isWanted(isDemo: demo, hasAnswered: answered, isIntroduced: introduced, isOwed: owed, isIn: isIn)
        }
        #expect(wanted() && wanted(isIn: true))
        #expect(!wanted(answered: true) && !wanted(answered: true, isIn: true) && !wanted(introduced: true) && !wanted(demo: true))
        #expect(!wanted(owed: true) && !wanted(answered: true, owed: true))
        #expect(wanted(answered: true, introduced: true, owed: true, isIn: true) && !wanted(demo: true, owed: true, isIn: true))
    }

    @Test("Entrar depois só aparece quando a falha não é da pessoa")
    func mayEnterLater() {
        let ours: [HostAccountWhy] = [.noServer, .noAnswer, .notOpenYet, .providerBusy, .providerNoAnswer]
        for why in ours { #expect(LoginFailure(why: .said(why), times: 1).mayEnterLater) }
        for why in [HostAccountWhy.saidNo, .notAllowed, .expired, .inAnotherAccount, .providerClosed] {
            #expect(!LoginFailure(why: .said(why), times: 3).mayEnterLater)
        }
        #expect(!LoginFailure(why: .lost, times: 1).mayEnterLater && LoginFailure(why: .lost, times: 2).mayEnterLater)
    }

    @Test("a foto da conta é aberta aqui, e a resposta volta sempre, mesmo quando não abre")
    func opensThePhoto() async throws {
        let desk = AskedDesk()
        let model = model(desk)
        let png = try #require(DemoProfile.photo?.image.flatMap { NSBitmapImageRep(cgImage: $0).representation(using: .png, properties: [:]) })
        model.hear(.accountPhoto(HostUnopenedPhoto(number: 3, kind: .png, bytes: png)))
        model.hear(.accountPhoto(HostUnopenedPhoto(number: 4, kind: .jpeg, bytes: Data([0xff, 0xd8, 0xff]))))
        for _ in 0..<400 where await desk.opened.count < 2 { try await Task.sleep(for: .milliseconds(5)) }
        let opened = await desk.opened
        #expect(opened.count == 2 && opened[3]??.pixels.count == 49_152 && opened[4] == .some(nil))
        #expect(model.owner.name == "Ana" && model.owner.photo == nil)
    }

    @Test("o nome de um computador fica só neste, e um que não ficou diz-se")
    func namesAComputer() async throws {
        let desk = AskedDesk()
        let model = model(desk)
        let there = try #require(HostMachine(String(repeating: "02", count: 32)))
        model.name(there, "Sala")
        try await asked(desk, 1)
        #expect(await desk.asked == [.nameComputer(there, name: "Sala")])
        model.hear(.news(errand: 1, .ended(.computerNamed)))
        #expect(model.forgottenLines.isEmpty)
        model.name(there, "Sala")
        try await asked(desk, 2)
        model.hear(.news(errand: 2, .ended(.notDone(.failed))))
        #expect(model.forgottenLines == [AccountProfile.unsure] && model.owner.name == "Ana")
    }

    private func asks(_ request: UInt64, seconds: UInt64 = 240, answered: Bool = false) throws -> HostVouchAsked {
        HostVouchAsked(
            request: request, on: try #require(DemoVouch.server), secondsLeft: seconds, joins: nil, answered: answered)
    }

    @Test("o número sai uma vez, e o fim fica até a pessoa o fechar")
    func theNumberGoesOnce() async throws {
        let desk = AskedDesk()
        let model = model(desk)
        model.hear(.vouchAsked([try asks(1), try asks(2)]))
        let end = model.vouching?.asked.endsAt
        model.hear(.vouchAsked([try asks(1, seconds: 100), try asks(2)]))
        #expect(model.vouching?.asked.request == 1 && model.vouching?.asked.endsAt == end)
        model.vouch("730264")
        model.vouch("730264")
        try await asked(desk, 1)
        #expect(model.vouching?.step == .confirming(typed: "730264"))
        model.hear(.news(errand: 1, .ended(.notDone(.wrongNumber))))
        model.hear(.vouchAsked([try asks(2)]))
        #expect(model.vouching?.isOver == true && model.vouching?.asked.request == 1)
        model.closeVouch()
        #expect(model.vouching?.step == .asking && model.vouching?.asked.request == 2)
        #expect(await desk.asked == [.vouch(request: 1, typed: "730264")])
    }

    @Test("um não fecha a caixa, e o mesmo pedido não a abre de novo")
    func aNoClosesTheBox() async throws {
        let desk = AskedDesk()
        let model = model(desk)
        model.hear(.vouchAsked([try asks(1)]))
        model.vouch(nil)
        #expect(model.vouching == nil)
        model.hear(.vouchAsked([try asks(1)]))
        try await asked(desk, 1)
        model.hear(.news(errand: 1, .ended(.givenUp)))
        #expect(model.vouching == nil)
        #expect(await desk.asked == [.vouch(request: 1, typed: nil)])
    }

    @Test("o aviso de quem espera segue o pedido por responder, e para quando não há nenhum")
    func whoWaitsIsTold() throws {
        let model = model(AskedDesk())
        var told: [UInt64?] = []
        model.tellsWaiting = { told.append($0) }
        model.hear(.vouchAsked([try asks(1)]))
        model.vouch(nil)
        model.hear(.vouchAsked([try asks(1), try asks(2)]))
        model.hear(.vouchAsked([try asks(2, answered: true)]))
        model.hear(.vouchAsked([]))
        #expect(told == [1, 2, nil, nil])
    }

    @Test("respondido em outro computador diz-se; o que só acabou fecha calado")
    func answeredElsewhere() throws {
        let model = model(AskedDesk())
        model.hear(.vouchAsked([try asks(1)]))
        model.hear(.vouchAsked([try asks(1, answered: true), try asks(2)]))
        #expect(model.vouching?.step == Vouching.said(.notDone(.answeredElsewhere), on: "").map(Vouching.Step.over))
        model.closeVouch()
        #expect(model.vouching?.asked.request == 2)
        model.hear(.vouchAsked([]))
        #expect(model.vouching == nil)
    }

    @Test("um pedido que acaba com o número a meio diz porquê; sem nada digitado, fecha calado")
    func endingUnderHalfANumber() throws {
        for (seconds, title) in [(240, "Este pedido já acabou"), (1, "O tempo acabou")] {
            let model = model(AskedDesk())
            model.hear(.vouchAsked([try asks(1, seconds: UInt64(seconds))]))
            model.typesVouch(true)
            model.hear(.vouchAsked([]))
            guard case .over(let said) = model.vouching?.step else { return #expect(model.vouching != nil) }
            #expect(said.title == title)
            model.closeVouch()
            model.hear(.vouchAsked([try asks(2)]))
            model.typesVouch(true)
            model.typesVouch(false)
            model.hear(.vouchAsked([]))
            #expect(model.vouching == nil)
        }
    }

    @Test("uma caixa que falhou deixa tentar de novo o mesmo pedido, ou dizer que não")
    func aFailedBoxMayBeTriedAgain() async throws {
        let desk = AskedDesk()
        let model = model(desk)
        model.hear(.vouchAsked([try asks(1)]))
        model.vouch("730264")
        try await asked(desk, 1)
        model.hear(.news(errand: 1, .ended(.notDone(.failed))))
        guard case .failed(let said) = model.vouching?.step else { return #expect(model.vouching?.hasFailed == true) }
        #expect(said.title == "Não deu para abrir a confirmação" && said.lines == ["Nada foi ligado."])
        model.retryVouch()
        #expect(model.vouching?.step == .asking && model.vouching?.asked.request == 1)
        model.vouch("730264")
        try await asked(desk, 2)
        model.hear(.news(errand: 2, .ended(.notDone(.failed))))
        model.vouch(nil)
        #expect(model.vouching == nil)
        try await asked(desk, 3)
        #expect(await desk.asked.last == .vouch(request: 1, typed: nil))
    }

    @Test("com o pedido que falhou já acabado, só se pode fechar")
    func aFailedBoxOfAnEndedRequest() async throws {
        let desk = AskedDesk()
        let model = model(desk)
        model.hear(.vouchAsked([try asks(1)]))
        model.vouch("730264")
        try await asked(desk, 1)
        model.hear(.news(errand: 1, .ended(.notDone(.failed))))
        model.hear(.vouchAsked([]))
        #expect(model.vouching?.isOver == true && model.vouching?.hasFailed == false)
        model.retryVouch()
        #expect(model.vouching?.isOver == true)
    }
}
