import Foundation
import Testing

@testable import BridgeCore

@Suite("Apagar os dados da Bridge")
struct ErasingTests {
    private struct Shared: Decodable {
        let title, about, button, question, goesTitle, staysTitle, warning, cancel, confirm, busy, close, again, failed, closes: String
        let goes, stays: [String]
    }

    private struct Answers: CommandRunner {
        let result: CommandResult
        func run(
            _ executable: String, _ arguments: [String], stdin: Data?, timeout: Duration, onLine: (@Sendable (String) -> Void)?
        ) async -> CommandResult {
            arguments == ["erase", "--yes"] ? result : CommandResult(exitCode: 2)
        }
    }

    @Test("as palavras são as do Windows")
    func words() throws {
        let file = URL(filePath: #filePath).deletingLastPathComponent().appending(path: "../shared/erasing.json")
        let shared = try JSONDecoder().decode(Shared.self, from: Data(contentsOf: file))
        #expect(shared.title == EraseTexts.title && shared.about == EraseTexts.about && shared.button == EraseTexts.button)
        #expect(shared.question == EraseTexts.question && shared.goesTitle == EraseTexts.goesTitle && shared.goes == EraseTexts.goes)
        #expect(shared.staysTitle == EraseTexts.staysTitle && shared.stays == EraseTexts.stays && shared.warning == EraseTexts.warning)
        #expect(shared.cancel == EraseTexts.cancel && shared.confirm == EraseTexts.confirm && shared.busy == EraseTexts.busy)
        #expect(shared.close == EraseTexts.close && shared.again == EraseTexts.again)
        #expect(shared.failed == EraseTexts.failed && shared.closes == EraseTexts.closes)
    }

    @Test("só uma resposta conhecida, com palavras, conta como apagado")
    func answers() async {
        let lines = ["Uma.", "Outra."]
        for (result, told) in [
            (CommandResult(exitCode: 0, stdout: "Uma.\n\nOutra.\n"), Erasing.Told.erased(lines)),
            (CommandResult(exitCode: 6, stdout: "Uma.\nOutra.\n"), .erased(lines)),
            (CommandResult(exitCode: 7, stdout: "Uma.\nOutra.\n"), .stayed(lines)),
            (CommandResult(exitCode: 0), .stayed([EraseTexts.failed])),
            (CommandResult(exitCode: 3), .stayed([EraseTexts.failed])),
            (CommandResult(exitCode: 0, stdout: "Uma.", timedOut: true), .stayed([Erasing.notSure])),
        ] {
            #expect(await Erasing.run(URL(filePath: "/nowhere"), runner: Answers(result: result)) == told)
        }
    }

    @Test("o que ficou a meio vê-se pelo nome, e a pasta em uso não é isso")
    func rest() throws {
        let data = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: data) }
        #expect(!Erasing.hasRest(in: data))
        for (name, isRest) in [
            ("KiwiBridge", false), ("KiwiBridge.de-lado-1", false), ("KiwiBridge.apagando-1", true), ("KiwiBridge.a-conferir", true),
        ] {
            let folder = data.appending(path: name)
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            #expect(Erasing.hasRest(in: data) == isRest, "\(name)")
            try FileManager.default.removeItem(at: folder)
        }
    }
}
