import Testing
@testable import BridgeCore

@Suite struct MessageTextsTests {
    @Test func onlyWhatArrivedLosesTheTextInTheBalloon() {
        #expect(!MessageOutcome.delivered.keepsText && !MessageOutcome.queued.keepsText)
        #expect(MessageOutcome.needsAnswer.keepsText && MessageOutcome.notDelivered("x").keepsText && MessageOutcome.unsure("x").keepsText)
    }

    @Test func eachOutcomeSaysADifferentThing() {
        #expect(MessageOutcome.delivered.says == "Entregue.")
        #expect(MessageOutcome.queued.says == "Na fila: ele lê quando terminar.")
        #expect(
            MessageOutcome.queuedBehindPermission.says
                == "Na fila: ele está esperando resposta a um pedido de permissão. Abra o agente para responder.")
        #expect(MessageOutcome.queuedBehindPermission.needsAnswer && !MessageOutcome.queuedBehindPermission.keepsText)
        #expect(MessageOutcome.needsAnswer.says == "Não entregue. Ele está esperando uma resposta tua.")
        #expect(MessageOutcome.notDelivered("caiu.").says == "Não entregue: caiu.")
        #expect(MessageOutcome.unsure("caiu.").says.hasPrefix("Não sei se chegou: caiu."))
    }
}
