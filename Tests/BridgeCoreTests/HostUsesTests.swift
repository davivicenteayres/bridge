import Foundation
import Testing

@testable import BridgeCore

@Suite("Quem usou este computador")
struct HostUsesTests {
    private let machine: HostMachine
    private let opened = Date(timeIntervalSince1970: 1_798_000_000)

    init() throws { machine = try #require(HostMachine(String(repeating: "02", count: 32))) }

    private func used(_ times: [HostUsed.Times], cut: UInt64? = nil, owes: Bool = true) -> HostUsed {
        HostUsed(machine: machine, name: "Sala", times: times, cut: cut, owesNotice: owes)
    }

    private func once(_ what: HostUsed.What, _ went: HostUsed.Went, _ at: UInt64) -> HostUsed.Times {
        .init(what, .direct, went, first: at, last: at)
    }

    private func ago(_ date: Date) -> String { "@\(Int(date.timeIntervalSince1970))" }

    @Test("a linha diz quando foi usado, e não chama uso a um pedido recusado")
    func theLineSaysWhenItWasUsed() {
        let refused = once(.opened, .refused, 30)
        #expect(used([refused, once(.wrote, .done, 20)]).line(ago: ago) == Words.UsedLines.usedAgo(when: "@20"))
        #expect(used([refused, once(.wrote, .unknown, 20)]).line(ago: ago) == Words.UsedLines.usedAgo(when: "@20"))
        #expect(used([refused]).line(ago: ago) == Words.UsedLines.triedAgo(when: "@30"))
        #expect(used([], cut: 9).line(ago: ago) == Words.UsedHoles.cut)
        #expect(used([]).isEmpty && used([]).line(ago: ago) == nil)
    }

    @Test("com a Bridge à frente só avisa do que aconteceu antes de ela abrir")
    func inFrontItOnlyTellsWhatCameBefore() {
        let before = used([once(.wrote, .done, 1_797_999_000)])
        let now = used([once(.sawCode, .done, 1_798_000_020), once(.wrote, .done, 1_798_000_010), once(.opened, .done, 1_797_999_000)])
        #expect(before.tells(isInFront: true, openedAt: opened) && before.tells(isInFront: false, openedAt: opened))
        #expect(!now.tells(isInFront: true, openedAt: opened) && now.tells(isInFront: false, openedAt: opened))
        #expect(!used([once(.wrote, .done, 1)], owes: false).tells(isInFront: false, openedAt: opened))
    }
}
