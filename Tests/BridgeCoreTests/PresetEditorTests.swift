import Foundation
import Testing
@testable import BridgeCore

@Suite struct PresetEditorTests {
    @Test func startsOnTheFirstOrTheOneAsked() {
        #expect(PresetEditor(presets: Preset.builtIns).selectedID == "lead")
        #expect(PresetEditor(presets: Preset.builtIns, selecting: "builder").draft == builtIn("builder"))
        #expect(PresetEditor(presets: Preset.builtIns, selecting: "gone").selectedID == "lead")
        #expect(PresetEditor(presets: []).presets == Preset.builtIns)
    }

    @Test func changesAndSaving() {
        var editor = PresetEditor(presets: Preset.builtIns, selecting: "builder")
        #expect(!editor.hasChanges && !editor.canSave && !editor.differsFromCcd)
        editor.draft.effort = .max
        #expect(editor.hasChanges && editor.canSave && editor.differsFromCcd)
        editor.draft.name = ""
        #expect(editor.hasChanges && !editor.canSave)
        editor.draft = builtIn("builder")
        #expect(!editor.hasChanges)
    }

    @Test func comingBackToTheTabKeepsWhatWasTyped() {
        var editor = PresetEditor(presets: Preset.builtIns, selecting: "builder")
        editor.draft.shortcut = "kb"
        editor.refresh(Preset.builtIns)
        #expect(editor.draft.shortcut == "kb" && editor.selectedID == "builder" && editor.hasChanges)
        editor.discard()
        #expect(!editor.hasChanges)
        var renamed = Preset.builtIns
        renamed[1].name = "Outro"
        editor.refresh(renamed)
        #expect(editor.draft.name == "Outro")
        editor.draft.shortcut = "kb"
        editor.refresh([renamed[0]])
        #expect(editor.selectedID == "lead" && !editor.hasChanges)
    }

    @Test func savedEditedBuiltInStillOffersCcd() {
        var edited = builtIn("reviewer")
        edited.contextWindow = 800_000
        let list = Preset.builtIns.map { $0.id == "reviewer" ? edited : $0 }
        let editor = PresetEditor(presets: list, selecting: "reviewer")
        #expect(!editor.hasChanges && editor.differsFromCcd)
    }

    @Test func createdPresetsNeverOfferCcd() {
        let mine = Preset.blank(id: "x", name: "Meu")
        var editor = PresetEditor(presets: Preset.builtIns + [mine], selecting: "x")
        editor.draft.effort = .max
        #expect(!editor.differsFromCcd)
    }

    @Test func selectDropsTheDraft() {
        var editor = PresetEditor(presets: Preset.builtIns, selecting: "builder")
        editor.draft.name = "Outro"
        editor.select("explorer")
        #expect(editor.draft == builtIn("explorer") && !editor.hasChanges)
        editor.select("missing")
        #expect(editor.selectedID == "explorer")
    }

    @Test func reloadKeepsOrMovesTheSelection() {
        let mine = Preset.blank(id: "x", name: "Meu")
        var editor = PresetEditor(presets: Preset.builtIns + [mine], selecting: "x")
        editor.reload(Preset.builtIns)
        #expect(editor.selectedID == "lead")
        editor.reload(Preset.builtIns + [mine], selecting: "x")
        #expect(editor.selectedID == "x" && editor.draft == mine)
    }

    @Test func onlyTurningOnAsks() {
        var editor = PresetEditor(presets: [Preset.blank(id: "x")])
        #expect(editor.needsConfirmation(skipPermissions: true))
        #expect(!editor.needsConfirmation(skipPermissions: false))
        editor.draft.skipPermissions = true
        #expect(!editor.needsConfirmation(skipPermissions: true))
    }
}
