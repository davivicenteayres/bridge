import BuildGate
import Foundation
import Testing

@testable import KiwiBridge

@MainActor @Suite("Pedidos sem o Channels")
struct RequestsWithoutChannelsTests {
    @Test("sem o gate.json, a tela diz que ninguém pede e mostra o cartão opcional")
    func missingConfig() {
        let gone = FileManager.default.temporaryDirectory.appending(path: "sem-gate-\(UUID().uuidString).json")
        #expect(GateModel.stateWithout(Result { try GateConfig.load(from: gone) }) == GateModel.nobodyAsks)
        #expect(GateModel.stateWithout(.success(GateConfig(channels: []))) == GateModel.nobodyAsks)
        #expect(SetupCard.title.contains("opcional"))
        #expect(SetupCard.why.contains("Só pra quem usa o Kiwi Channels"))
    }

    @Test("a demonstração sem o Channels não inventa pedido")
    func demoWithoutChannels() {
        let gate = GateModel(demo: true, channels: false)
        #expect(gate.state == GateModel.nobodyAsks)
        #expect(gate.records.isEmpty)
        #expect(gate.current == nil)
        #expect(gate.setup.allSatisfy { !$0.done })
    }
}
