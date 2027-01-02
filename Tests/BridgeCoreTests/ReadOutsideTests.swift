import Foundation
import Testing

@testable import BridgeCore

@Suite("Consultar arquivos fora da pasta") struct ReadOutsideTests {
    static func preset(reads: Bool, skips: Bool = false) -> Preset {
        var preset = Preset.blank(id: "docs", name: "Docs")
        preset.readOutside = reads
        preset.skipPermissions = skips
        return preset
    }

    struct Settings: Decodable {
        struct Hook: Decodable, Equatable {
            var type: String
            var `if`: String
            var command: String
            var shell: String
            var onFailure: String
        }
        struct Group: Decodable, Equatable {
            var matcher: String
            var hooks: [Hook]
        }
        struct Permissions: Decodable {}
        var autoCompactWindow: Int
        var permissions: Permissions?
        var hooks: [String: [Group]]?
    }

    struct Said: Decodable {
        struct Output: Decodable {
            var hookEventName: String
            var permissionDecision: String
        }
        var hookSpecificOutput: Output
    }

    static func settings(_ options: [String]) throws -> Settings {
        #expect(options.filter { $0 == "--settings" }.count == 1)
        let at = try #require(options.firstIndex(of: "--settings"))
        return try JSONDecoder().decode(Settings.self, from: Data(options[at + 1].utf8))
    }

    @Test(arguments: [(SessionDevice.mac, "bash"), (.windows, "powershell")])
    func onItApprovesOnlyTheReadToolInTheUserFolder(device: SessionDevice, shell: String) throws {
        let settings = try Self.settings(SessionLaunch.options(for: Self.preset(reads: true), mcpConfig: nil, models: .inCode, on: device))
        #expect(settings.autoCompactWindow == 200_000 && settings.permissions == nil)
        let said = #"{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"allow"}}"#
        let hook = Settings.Hook(type: "command", if: "Read(~/**)", command: "echo '\(said)'", shell: shell, onFailure: "continue")
        #expect(settings.hooks == ["PreToolUse": [Settings.Group(matcher: "Read", hooks: [hook])]])
        let output = try JSONDecoder().decode(Said.self, from: Data(said.utf8)).hookSpecificOutput
        #expect(output.hookEventName == "PreToolUse" && output.permissionDecision == "allow")
    }

    @Test func theHookIsTheOneProvenWithTheRealClaudeCode() throws {
        let file = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().appending(path: "shared/read-hook.json")
        let shared = try JSONDecoder().decode([String: String].self, from: Data(contentsOf: file))
        #expect(shared == ["mac": Preset.readHook(on: .mac), "windows": Preset.readHook(on: .windows)])
    }

    @Test func offOrWithTheBoltNothingIsAdded() throws {
        for preset in [Self.preset(reads: false), Self.preset(reads: true, skips: true), Self.preset(reads: false, skips: true)] {
            #expect(try Self.settings(preset.arguments(models: .inCode)).hooks == nil)
        }
        #expect(Preset.builtIns.allSatisfy { !$0.readOutside } && !Preset.blank().readOutside)
    }

    @Test func noAgentIsOpenedOrResumedWithHooksOffOrAnExtraFolder() {
        for preset in Preset.builtIns + [Self.preset(reads: true), Self.preset(reads: false)] {
            for device in [SessionDevice.mac, .windows] {
                let options = SessionLaunch.options(for: preset, mcpConfig: nil, models: .inCode, on: device)
                #expect(BackgroundSessions.optionsProblem(options) == nil)
                let resumed = SessionResume(sessionID: "s-1", folder: "/Users/dev/code/a", message: "oi", options: options, name: "a").options
                for word in options + resumed {
                    #expect(!word.contains("disableAllHooks") && !word.hasPrefix("--add-dir"))
                }
                #expect(resumed == options)
            }
        }
    }

    @Test func theFieldIsSavedAnOldFileOpensOffAndACopyNeverInheritsIt() throws {
        let store = tempPresetStore()
        try store.save(Self.preset(reads: true))
        #expect(try store.load().first { $0.id == "docs" }?.readOutside == true)
        #expect(try !store.duplicate(id: "docs").readOutside)
        let old = try String(contentsOf: store.url, encoding: .utf8).replacing(/\s*"readOutside" : (true|false),/, with: "")
        #expect(!old.contains("readOutside"))
        try old.write(to: store.url, atomically: true, encoding: .utf8)
        #expect(try store.load().allSatisfy { !$0.readOutside })
    }

    @Test func theScreenSaysWhatItReachesAndWhenTheBoltAlreadyDoesMore() {
        #expect(ReadOutsideTexts.says(Self.preset(reads: true)).contains("chaves também"))
        #expect(ReadOutsideTexts.says(Self.preset(reads: true)).contains("um hook sozinho não vê atalhos"))
        #expect(ReadOutsideTexts.says(Self.preset(reads: false)) == ReadOutsideTexts.off)
        #expect(ReadOutsideTexts.says(Self.preset(reads: true, skips: true)) == ReadOutsideTexts.locked)
    }
}
