import Foundation
import Testing

@testable import BridgeCore

@Suite("As entradas que o servidor tem")
struct HostLoginsTests {
    private struct Shared: Decodable {
        struct Case: Decodable {
            let body: String
            let means: [HostProvider]?
        }
        let logins: [Case]
    }

    @Test("só se lê uma linha com uma entrada conhecida, como no outro app")
    func reading() throws {
        let file = URL(filePath: #filePath).deletingLastPathComponent().appending(path: "../shared/accounts/cases.json")
        let shared = try JSONDecoder().decode(Shared.self, from: Data(contentsOf: file))
        #expect(shared.logins.count > 5)
        for one in shared.logins { #expect(HostLogins.read(one.body) == one.means, "\(one.body)") }
        #expect(HostLogins.read("bridge-host: argumento desconhecido.") == nil)
    }

    @Test("o programa de verdade é chamado uma vez, e cada linha chega")
    func asking() async throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let program = folder.appending(path: "told")
        try Data("#!/bin/sh\n[ \"$*\" = --logins ] || exit 2\necho '{\"logins\":[\"github\"]}'\necho '{\"logins\":[\"github\",\"google\"]}'\n".utf8).write(
            to: program)
        try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: program.path)
        var told: [[HostProvider]] = []
        for await logins in HostLogins.ask(program) { told.append(logins) }
        #expect(told == [[.github], [.github, .google]])
    }

    @Test("quem entrou por uma entrada que fechou fica a saber, só quando o servidor respondeu")
    func closed() {
        let ana = AccountOwner(name: "Ana", provider: .google)
        #expect(ana.closedLine([.github])?.hasPrefix("Da última vez você entrou com Google, e o servidor já não o aceita.") == true)
        #expect(ana.closedLine(nil) == nil)
        #expect(ana.closedLine([.github, .google]) == nil)
        #expect(AccountOwner.nobody.closedLine([.github]) == nil)
    }
}
