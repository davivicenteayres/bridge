import BridgeCore
import SwiftUI

/// The Presets tab: what each kind of agent starts with. Read-only for now; editing, duplicating
/// and creating (`docs/design/bridge2/presets.html`) come with the screen's own task.
struct PresetsView: View {
    @Environment(AppModel.self) private var model
    @State private var presets: [Preset] = []
    @State private var problem: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 20) {
            PageHeader(title: "Presets", subtitle: "Com o que cada tipo de agente começa: modelo, esforço e janela de contexto")
            if let problem {
                ProblemsBox(problems: [problem])
            }
            VStack(spacing: 0) {
                ForEach(presets) { preset in
                    if preset.id != presets.first?.id { Divider() }
                    PresetRow(preset: preset)
                }
            }
            .glassEffect(in: .rect(cornerRadius: 18))
        }
        .task { load() }
    }

    private func load() {
        // The demo shows the six from `ccd`, never the presets saved on this Mac.
        guard !model.isDemo else { presets = Preset.builtIns; return }
        do {
            presets = try PresetStore().load()
            problem = nil
        } catch {
            presets = Preset.builtIns
            problem = error.description
        }
    }
}

struct PresetRow: View {
    let preset: Preset

    var body: some View {
        HStack(spacing: 14) {
            AgentAvatar(role: preset.role, size: 34)
            VStack(alignment: .leading, spacing: 1) {
                HStack(spacing: 6) {
                    Text(preset.name).bold()
                    if preset.skipPermissions {
                        Image(systemName: "bolt.fill")
                            .font(.caption)
                            .foregroundStyle(.orange)
                            .help("Age sem pedir confirmação")
                            .accessibilityLabel("Age sem pedir confirmação")
                    }
                }
                Text(preset.builtIn ? "do ccd" : "criado por você").font(.caption).foregroundStyle(.secondary)
            }
            .frame(width: 170, alignment: .leading)
            Text(preset.shortcut.isEmpty ? "–" : preset.shortcut)
                .font(.callout.monospaced()).foregroundStyle(.secondary)
                .frame(width: 60, alignment: .leading)
                .help("O atalho deste preset")
            Text(preset.model.label)
                .frame(width: 90, alignment: .leading)
            Text("esforço \(preset.effort.label)").foregroundStyle(.secondary)
                .frame(maxWidth: .infinity, alignment: .leading)
            Text("\(preset.contextWindow / 1000) mil").monospacedDigit().foregroundStyle(.secondary)
                .help("Janela de contexto, em tokens")
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 10)
    }
}

extension Preset {
    /// The role whose character it wears: its Channels personality. A preset of your own without
    /// one wears the chat bubble.
    var role: AgentRole? { channelsRole.flatMap(AgentRole.init(rawValue:)) }
}
