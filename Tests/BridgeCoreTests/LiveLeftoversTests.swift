import Foundation
import Testing

@Suite struct LiveLeftoversTests {
    @Test func eachTestChecksOnlyItsOwnFolderAndNeverAssertsOnTheSharedOne() throws {
        let script = try #require(LiveLeftovers.script(for: ".kiwibridge/live-1a2b3c4d/repo"))
        #expect(script.contains("$m = Join-Path $env:USERPROFILE '.kiwibridge\\live-1a2b3c4d\\repo'"))
        #expect(script.contains("'left=' + (Test-Path -LiteralPath $m)"))
        #expect(script.contains("[System.IO.Directory]::Delete($k, $false)"))
        #expect(!script.contains("Remove-Item") && !script.contains("Recurse") && !script.contains("Test-Path $k"))
    }

    @Test func onlyALiveFolderUnderTheBridgeFolderIsAccepted() {
        #expect(LiveLeftovers.script(for: ".kiwibridge") == nil)
        #expect(LiveLeftovers.script(for: ".kiwibridge/other") == nil)
        #expect(LiveLeftovers.script(for: ".kiwibridge/live-x/../..") == nil)
        #expect(LiveLeftovers.script(for: ".kiwibridge/live-x'; rm") == nil)
        #expect(LiveLeftovers.script(for: "code/live-x") == nil)
    }
}
