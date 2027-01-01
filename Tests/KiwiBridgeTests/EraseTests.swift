import AppKit
@testable import BridgeCore
import SwiftUI
import Testing

@testable import KiwiBridge

private actor StoppingDesk: HostDesk {
    nonisolated let events: AsyncStream<HostEvent>
    private(set) var did: [String] = []
    init() { (events, _) = AsyncStream.makeStream() }
    func start() {}
    func stop() { did.append("stop") }
    func resume() { did.append("resume") }
    func erases() { did.append("erase") }
    func number() -> UInt64 { 1 }
    func ask(_ request: HostRequest, as errand: UInt64) async throws(HostUnasked) { throw .notOpen }
    func cancel(_ errand: UInt64) {}
    func typed(_ number: String, for errand: UInt64) -> Bool { false }
    func goesOn(_ errand: UInt64) {}
    func watch(_ isWatched: Bool) {}
}

@MainActor @Suite("Apagar os dados, nos Ajustes")
struct EraseTests {
    private func model(_ desk: StoppingDesk) throws -> HostModel {
        let resources = URL(filePath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent().appending(path: "Resources")
        return HostModel(desk: desk, phrases: try #require(HostPhrases.load(resources.appending(path: "\(HostPhrases.fileName).json"))))
    }

    @Test("o anfitrião fecha antes, e só volta a abrir quando nada foi apagado")
    func stopsFirst() async throws {
        for (told, did) in [
            (Erasing.Told.erased(["Uma."]), ["stop", "erase"]), (.stayed(["Outra."]), ["stop", "erase", "resume"]),
        ] {
            let desk = StoppingDesk()
            let model = try model(desk)
            model.erases = {
                await desk.erases()
                return told
            }
            #expect(await model.eraseHere() == told)
            #expect(await desk.did == did)
        }
    }

    @Test("sem programa para apagar, nada se fecha")
    func withoutAProgram() async throws {
        let desk = StoppingDesk()
        #expect(await (try model(desk)).eraseHere() == .stayed([EraseTexts.failed]))
        #expect(await desk.did.isEmpty)
    }

    @Test("a pergunta e a recusa cabem na folha")
    func fits() {
        for refused in [[], ["Há trabalho seu guardado aqui: /Users/ana/Library/Application Support/KiwiBridge/sobras", "Nada foi apagado."]] {
            let view = NSHostingView(rootView: EraseSheet(erase: { [] }, refused: refused))
            #expect(view.fittingSize.width == 480)
            #expect(view.fittingSize.height > 150 && view.fittingSize.height < 700)
        }
    }
}
