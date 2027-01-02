import Foundation
import Testing

@testable import BridgeCore

@Suite("O perfil e a conta")
struct AccountProfileTests {
    private var calendar: Calendar {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = .gmt
        return calendar
    }

    private func at(_ year: Int, _ month: Int, _ day: Int, _ hour: Int, _ minute: Int) throws -> Date {
        try #require(calendar.date(from: DateComponents(year: year, month: month, day: day, hour: hour, minute: minute)))
    }

    private func one(
        _ number: UInt64, _ system: HostAccount.System = .mac, isYou: Bool = false, isLinked: Bool = false, isLoose: Bool = false,
        isForgotten: Bool = false, isMet: Bool = true, today: Bool = false, byCode: Bool = false
    ) throws -> HostAccount.Computer {
        let since = try today ? at(2026, 12, 30, 14, 20) : at(2026, 12, 12, 9, 0)
        return HostAccount.Computer(
            number: number, since: UInt64(since.timeIntervalSince1970), saysItIs: system, machine: isMet ? try machine(number) : nil, isYou: isYou,
            isLinkedToYou: isLinked, isLoose: isLoose, isForgotten: isForgotten, enteredByCode: byCode)
    }

    private func machine(_ number: UInt64) throws -> HostMachine {
        try #require(HostMachine(String(repeating: "0\(number)", count: 32)))
    }

    private func profile(
        _ machines: [HostAccount.Computer]? = nil, hasNoOwner: Bool = false, deletesNow: Bool = false, mayCancel: Bool = false,
        deletion: HostAccount.Deletion? = nil, notDelivered: [UInt64] = [], controls: Bool = true, waiting: Bool = false
    ) throws -> AccountProfile {
        let usual = [try one(1, isYou: true, isLinked: true), try one(2, isLinked: true), try one(9, isMet: false, today: true)]
        return AccountProfile(
            account: HostAccount(
                hasNoOwner: hasNoOwner, deletesNow: deletesNow, mayCancel: mayCancel, deletion: deletion, notDelivered: notDelivered,
                machines: machines ?? usual),
            computers: [HostComputer(machine: try machine(2), name: "Torre", system: .windows, controls: controls, waiting: waiting)],
            owner: AccountOwner(name: "Ana", provider: .github), now: try at(2026, 12, 30, 15, 0), calendar: calendar)
    }

    @Test("cada computador diz como está, e só um estranho pode sair")
    func onlyAStrangerIsTakenOut() throws {
        let rows = try profile().rows
        #expect(rows.map(\.name) == ["Este Mac", "Torre", "Outro computador"])
        #expect(rows.map(\.tag) == ["você está aqui", "com ponte", "sem ponte"])
        #expect(rows.map(\.mayRemove) == [false, false, true])
        #expect(rows.last?.line == "Diz ser um Mac. Entrou hoje, 14:20")
    }

    @Test("a conta só está atrasada quando falta lá uma ponte daqui, e há um estranho que pode ser ela")
    func theAccountIsBehindOnlyWhileABridgeIsMissing() throws {
        let (you, stranger) = (try one(1, isYou: true), try one(9, isMet: false))
        #expect(try profile([you, stranger]).isBehind)
        #expect(try !profile().isBehind)
        #expect(try !profile([you]).isBehind)
        #expect(try !profile([you, stranger], waiting: true).isBehind)
        #expect(try !profile([you, one(9, isForgotten: true, isMet: false)]).isBehind)
    }

    @Test("um tipo de computador que ainda não conhecemos aparece, e pode sair")
    func anUnknownKindIsShown() throws {
        let row = try #require(try profile([one(1, isYou: true), one(9, .unknown, isMet: false)]).rows.last)
        #expect(row.name == "Outro computador" && !row.line.contains("Diz ser") && row.line.hasPrefix("Entrou"))
        #expect(row.mayRemove)
    }

    @Test("ligado só através de outro: não diz que tem ponte, e não sai")
    func linkedThroughAnother() throws {
        let row = try #require(try profile([one(1, isYou: true), one(3, .linux, isLinked: true, isMet: false)]).rows.last)
        #expect(row.tag == "ligado a outro seu")
        #expect(!row.isGood && !row.mayRemove)
        #expect(row.line.hasPrefix("Diz ser um Linux."))
    }

    @Test("quem não tem voz na conta não oferece tirar ninguém")
    func aLooseOneTakesNobodyOut() throws {
        let stranger = try one(9, isMet: false)
        #expect(try !profile([one(1, isYou: true, isLoose: true), stranger]).rows.contains(where: \.mayRemove))
        #expect(try !profile(hasNoOwner: true).rows.contains(where: \.mayRemove))
    }

    @Test("a conta marcada diz quem pediu e onde cancelar")
    func markedSaysWhoAndWhere() throws {
        let deletion = HostAccount.Deletion(at: UInt64(try at(2027, 1, 6, 14, 32).timeIntervalSince1970), askedBy: 9)
        #expect(
            try profile(deletion: deletion).marked
                == .init(
                    title: "A conta será apagada em 6 de janeiro, 14:32",
                    who: "Quem pediu foi o computador que entrou hoje, 14:20. Se não foi você, cancele e troque a senha do GitHub.",
                    cancel: "Para cancelar, abra a Bridge em “Torre”."))
        #expect(try profile(mayCancel: true, deletion: deletion).marked?.cancel == nil)
        #expect(try profile(deletion: .init(at: 0, askedBy: 1)).marked?.who == "Você pediu neste computador.")
        #expect(try profile(hasNoOwner: true, deletion: deletion).marked?.who.contains("cancele") == false)
        #expect(try profile().marked == nil)
    }

    @Test("quem só recebe, ou entrou por código, nunca é onde se cancela")
    func onlyOneThatControlsCancels() throws {
        let deletion = HostAccount.Deletion(at: 9, askedBy: 9)
        let you = try one(1, isYou: true)
        func cancel(_ other: HostAccount.Computer, controls: Bool = true) throws -> String? {
            try profile([you, other], deletion: deletion, controls: controls).marked?.cancel
        }
        #expect(try cancel(one(2, isLinked: true)) == "Para cancelar, abra a Bridge em “Torre”.")
        #expect(try cancel(one(2, isLinked: true), controls: false) == "Daqui não dá para cancelar.")
        #expect(try cancel(one(2, isLinked: true, byCode: true)) == "Daqui não dá para cancelar.")
    }

    @Test("apagar diz quem ainda não soube que foi esquecido, e quanto demora daqui")
    func deletingSaysWhoDoesNotKnow() throws {
        #expect(try profile().notTold == nil)
        #expect(try profile(notDelivered: [1]).notTold == nil)
        #expect(
            try profile(notDelivered: [2]).notTold
                == "“Torre” ainda não soube que foi esquecido. Se apagar agora, só vai saber ao entrar de novo na mesma conta.")
        #expect(try profile(notDelivered: [2, 9]).notTold?.hasPrefix("“Torre” e outro computador ainda não souberam que foram esquecidos.") == true)
        #expect(try profile(deletesNow: true).deleting.yes == "Entrar de novo e apagar")
        #expect(try profile().deleting.first == "Daqui, leva 7 dias.")
        #expect(try !profile(hasNoOwner: true).deleting.rest.contains("cancelar"))
    }
}
