import Foundation
import Testing

@testable import BridgeCore

@Suite("Apagar os dados da Bridge")
struct ErasingTests {
    private struct Answers: CommandRunner {
        let result: CommandResult
        func run(
            _ executable: String, _ arguments: [String], stdin: Data?, timeout: Duration, onLine: (@Sendable (String) -> Void)?
        ) async -> CommandResult {
            executable == "/usr/bin/env" && arguments == ["BRIDGE_LANGUAGE=pt", "/nowhere", "erase", "--yes"] ? result : CommandResult(exitCode: 2)
        }
    }

    @Test("só uma resposta conhecida, com palavras, conta como apagado")
    func answers() async {
        let lines = ["Uma.", "Outra."]
        for (result, told) in [
            (CommandResult(exitCode: 0, stdout: "Uma.\n\nOutra.\n"), Erasing.Told.erased(lines)),
            (CommandResult(exitCode: 6, stdout: "Uma.\nOutra.\n"), .erased(lines)),
            (CommandResult(exitCode: 7, stdout: "Uma.\nOutra.\n"), .stayed(lines)),
            (CommandResult(exitCode: 0), .stayed([Words.EraseTold.notOpened])),
            (CommandResult(exitCode: 3), .stayed([Words.EraseTold.notOpened])),
            (CommandResult(exitCode: 0, stdout: "Uma.", timedOut: true), .stayed([Words.EraseTold.notSure])),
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
