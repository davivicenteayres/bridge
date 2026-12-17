import Foundation
import Testing
@testable import BridgeCore

@Suite struct ExitSignalsTests {
    static var probe: URL? {
        var info = Dl_info()
        guard dladdr(#dsohandle, &info) != 0, let image = info.dli_fname else { return nil }
        var folder = URL(fileURLWithPath: String(cString: image))
        while folder.pathComponents.count > 1, folder.pathExtension != "xctest" { folder.deleteLastPathComponent() }
        let probe = folder.deletingLastPathComponent().appending(path: "kb-signal-probe")
        return FileManager.default.isExecutableFile(atPath: probe.path) ? probe : nil
    }

    @Test func aSigtermLeavesItsClosingLineInTheLogAndTheMarker() async throws {
        let probe = try #require(Self.probe)
        let folder = FileManager.default.temporaryDirectory.appending(path: "bridge-signal-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }

        let ran = try await TestProcess.run(probe.path, [folder.path])

        #expect(ran.status == SIGTERM)
        let log = try String(contentsOf: folder.appending(path: "bridge.log"), encoding: .utf8)
        #expect(log.contains("error app: a Bridge recebeu SIGTERM e fecha agora"))
        let run = try #require(AppRunMarker(folder: folder).read())
        #expect(run.closedBy == "sinal SIGTERM, vindo de fora (um kill, por exemplo)")
        #expect(AppRunMarker.previousLine(run).contains("foi fechada por sinal SIGTERM"))
    }

    @Test func eachWatchedSignalHasItsName() {
        #expect(ExitSignals.watched.map(ExitSignals.name) == ["SIGTERM", "SIGINT", "SIGHUP"])
    }
}
