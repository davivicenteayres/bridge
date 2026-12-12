import Foundation

/// What the Presets tab is editing: the saved list, which one is selected, and the draft of it.
/// Plain values, so the rules (unsaved changes, back to `ccd`, the ⚡ needing a yes) are tested
/// here and the screen only draws them.
public struct PresetEditor: Sendable, Equatable {
    public private(set) var presets: [Preset]
    public private(set) var selectedID: String
    /// The selected preset as the person is changing it. Saved only by `PresetStore.save`.
    public var draft: Preset

    public init(presets: [Preset], selecting id: String? = nil) {
        let list = presets.isEmpty ? Preset.builtIns : presets
        self.presets = list
        let chosen = list.first { $0.id == id } ?? list[0]
        selectedID = chosen.id
        draft = chosen
    }

    /// The selected preset as saved.
    public var saved: Preset { presets.first { $0.id == selectedID } ?? draft }

    /// Something changed since the last save.
    public var hasChanges: Bool { draft != saved }

    public var canSave: Bool { hasChanges && draft.problem == nil }

    /// A built-in whose saved or edited values aren't `ccd`'s any more: "Voltar ao ccd" makes sense.
    public var differsFromCcd: Bool {
        guard let original = Preset.builtIns.first(where: { $0.id == selectedID }) else { return false }
        return draft != original || saved != original
    }

    /// Moves to another preset. The screen asks before dropping unsaved changes.
    public mutating func select(_ id: String) {
        guard let preset = presets.first(where: { $0.id == id }) else { return }
        selectedID = id
        draft = preset
    }

    /// After the store changed (saved, created, duplicated, reset, deleted): the new list, and
    /// which one to show. A selection that's gone falls back to the first preset.
    public mutating func reload(_ list: [Preset], selecting id: String? = nil) {
        presets = list.isEmpty ? Preset.builtIns : list
        let target = id ?? selectedID
        let chosen = presets.first { $0.id == target } ?? presets[0]
        selectedID = chosen.id
        draft = chosen
    }

    /// Turning the ⚡ on needs a yes from the person first; turning it off never does.
    public func needsConfirmation(skipPermissions on: Bool) -> Bool {
        on && !draft.skipPermissions
    }
}
