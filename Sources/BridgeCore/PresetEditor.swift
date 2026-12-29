import Foundation

public struct PresetEditor: Sendable, Equatable {
    public private(set) var presets: [Preset]
    public private(set) var selectedID: String
    public var draft: Preset

    public init(presets: [Preset], selecting id: String? = nil) {
        let list = presets.isEmpty ? Preset.builtIns : presets
        self.presets = list
        let chosen = list.first { $0.id == id } ?? list[0]
        selectedID = chosen.id
        draft = chosen
    }

    public var saved: Preset { presets.first { $0.id == selectedID } ?? draft }

    public var hasChanges: Bool { draft != saved }

    public var canSave: Bool { hasChanges && draft.problem == nil }

    public var differsFromCcd: Bool {
        guard let original = Preset.builtIns.first(where: { $0.id == selectedID }) else { return false }
        return draft != original || saved != original
    }

    public mutating func select(_ id: String) {
        guard let preset = presets.first(where: { $0.id == id }) else { return }
        selectedID = id
        draft = preset
    }

    public mutating func reload(_ list: [Preset], selecting id: String? = nil) {
        presets = list.isEmpty ? Preset.builtIns : list
        let target = id ?? selectedID
        let chosen = presets.first { $0.id == target } ?? presets[0]
        selectedID = chosen.id
        draft = chosen
    }

    public mutating func refresh(_ list: [Preset]) {
        guard hasChanges, list.contains(where: { $0.id == selectedID }) else { return reload(list) }
        presets = list
    }

    public mutating func discard() { draft = saved }

    public func needsConfirmation(skipPermissions on: Bool) -> Bool {
        on && !draft.skipPermissions
    }
}
