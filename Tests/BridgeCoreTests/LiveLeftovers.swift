import Foundation

@testable import BridgeCore

enum LiveLeftovers {
    static func script(for folder: String) -> String? {
        let allowed = Set("abcdefghijklmnopqrstuvwxyz0123456789-./")
        guard folder.hasPrefix(".kiwibridge/live-"), !folder.contains(".."), folder.allSatisfy(allowed.contains) else { return nil }
        let path = folder.replacingOccurrences(of: "/", with: "\\")
        return """
            $m = Join-Path $env:USERPROFILE '\(path)'
            $k = Join-Path $env:USERPROFILE '.kiwibridge'
            try { [System.IO.Directory]::Delete($k, $false) } catch { }
            'left=' + (Test-Path -LiteralPath $m)
            """
    }

    static func left(_ folder: String, on bridge: WindowsBridge) async -> String? {
        guard let script = script(for: folder) else { return nil }
        let result = await bridge.ssh(bridge.config.windowsHost, PowerShell.commandLine(script), timeout: .seconds(30))
        return PowerShell.keyValues(result.stdout)["left"]
    }
}
