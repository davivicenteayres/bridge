import Testing

@testable import KiwiBridge

@MainActor @Suite("O Perfil aberto pergunta pela ponte")
struct LiveProfileTests {
    @Test("com um servidor que nunca acerta, pergunta umas vezes e para; escondido, não pergunta")
    func itAsksAFewTimesAndStops() async {
        var (looks, turns) = (0, 0)
        await LiveProfile.looks(
            atMost: 8, every: .zero,
            isShown: {
                turns += 1
                return turns > 3
            }
        ) { looks += 1 }
        #expect(looks == 8 && turns == 11)
    }

    @Test("ao fechar o Perfil, deixa de perguntar")
    func itStopsWhenTheProfileCloses() async {
        var looks = 0
        let asking = Task { await LiveProfile.looks(atMost: 8, every: .seconds(60), isShown: { true }) { looks += 1 } }
        asking.cancel()
        await asking.value
        #expect(looks == 0)
    }
}
