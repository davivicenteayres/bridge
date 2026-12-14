import Foundation
import Testing
@testable import BridgeCore

@Suite(.enabled(if: ProcessInfo.processInfo.environment["KIWIBRIDGE_LIVE"] == "1"), .serialized)
struct WindowsFilesLiveTests {
    let tag = String(UUID().uuidString.prefix(8)).lowercased()

    @Test func bytesGoThereAndBackUnchanged() async throws {
        let files = WindowsFiles(bridge: WindowsBridge())
        let folder = ".kiwibridge/live-\(tag)"
        let mac = NSTemporaryDirectory() + "kb-winfiles-live-\(tag)"
        try FileManager.default.createDirectory(atPath: mac, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(atPath: mac) }
        let data = WindowsFilesTests.bytes(5 << 20)
        #expect(FileManager.default.createFile(atPath: "\(mac)/out.bin", contents: data))
        let sha = try #require(WindowsFiles.sha256(ofFile: "\(mac)/out.bin"))
        var failure: (any Error)?
        do {
            #expect(await files.upload("\(mac)/out.bin", to: "\(folder)/a.jsonl", replace: false) == nil)
            #expect(try await files.info("\(folder)/a.jsonl").get() == WindowsFiles.RemoteFile(sha256: sha, size: data.count))
            let again = await files.upload("\(mac)/out.bin", to: "\(folder)/a.jsonl", replace: false)
            #expect(again == .exists("\(folder)/a.jsonl"), "\(String(describing: again))")
            #expect(try await files.download("\(folder)/a.jsonl", to: "\(mac)/back/a.jsonl", replace: false).get()?.sha256 == sha)
            #expect(FileManager.default.contents(atPath: "\(mac)/back/a.jsonl") == data)
            #expect(try await files.download("\(folder)/none.jsonl", to: "\(mac)/none", replace: false).get() == nil)
            #expect(await files.remove("\(folder)/a.jsonl") == nil)
            #expect(try await files.info("\(folder)/a.jsonl").get() == nil)
        } catch {
            failure = error
        }
        #expect(await files.removeFolder(folder) == nil)
        let left = await files.bridge.ssh(
            files.bridge.config.windowsHost,
            PowerShell.commandLine(
                "$k = Join-Path $env:USERPROFILE '.kiwibridge'; if ((Test-Path $k) -and -not (Get-ChildItem -Force $k)) { Remove-Item $k }; 'left=' + (Test-Path $k)"
            ),
            timeout: .seconds(30))
        #expect(PowerShell.keyValues(left.stdout)["left"] == "False")
        if let failure { throw failure }
    }
}
