import AppKit
import BridgeCore
import SwiftUI

extension ThemeMode {
    fileprivate var name: String {
        switch self {
        case .system: Words.SettingsLook.system
        case .dark: Words.SettingsLook.dark
        case .light: Words.SettingsLook.light
        }
    }
}

extension Motion {
    fileprivate var name: String {
        switch self {
        case .completo: Words.SettingsLook.full
        case .reduzido: Words.SettingsLook.reduced
        }
    }
}

extension TextSizeBook.Size {
    fileprivate var label: String {
        switch id {
        case "pequeno": Words.SettingsLook.small
        case "padrao": Words.SettingsLook.normal
        case "grande": Words.SettingsLook.large
        case "maior": Words.SettingsLook.larger
        case "maximo": Words.SettingsLook.largest
        default: name
        }
    }
}

struct AppearanceCard: View {
    @AppStorage(ThemeChoice.modeKey) private var mode = ThemeMode.system.rawValue
    @AppStorage(ThemeChoice.darkKey) private var dark = ThemeBook.bridgeID
    @AppStorage(ThemeChoice.lightKey) private var light = ThemeBook.bridgeID
    @AppStorage(TextChoice.sizeKey) private var size = Themed.sizes.default
    @AppStorage(TextChoice.motionKey) private var motion = Motion.completo.rawValue

    private var demo: ThemeChoice? { KiwiBridgeApp.demoColors }

    var body: some View {
        SettingsCard(Words.SettingsLook.title, note: Words.SettingsLook.onMac) {
            LanguageRow()
            HStack {
                Text(Words.SettingsLook.mode)
                Spacer()
                Picker(Words.SettingsLook.mode, selection: demo.map { .constant($0.mode.rawValue) } ?? $mode) {
                    ForEach([ThemeMode.system, .dark, .light], id: \.self) { item in
                        Text(item.name).tag(item.rawValue)
                    }
                }
                .pickerStyle(.segmented)
                .labelsHidden()
                .fixedSize()
                .themeAccent()
            }
            HStack {
                Text(Words.SettingsLook.textSize)
                Spacer()
                Picker(Words.SettingsLook.textSize, selection: demo == nil ? $size : .constant(KiwiBridgeApp.demoText.size)) {
                    ForEach(Themed.sizes.sizes, id: \.id) { item in
                        Text(item.label).tag(item.id)
                    }
                }
                .labelsHidden()
                .fixedSize()
                .themeAccent()
            }
            HStack(alignment: .top) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(Words.SettingsLook.motion)
                    Text(Words.SettingsLook.motionMac).scaledFont(.callout).foregroundStyle(.quietText)
                }
                Spacer()
                Picker(Words.SettingsLook.motion, selection: demo == nil ? $motion : .constant(KiwiBridgeApp.demoText.motion.rawValue)) {
                    ForEach([Motion.completo, .reduzido], id: \.self) { item in
                        Text(item.name).tag(item.rawValue)
                    }
                }
                .pickerStyle(.segmented)
                .labelsHidden()
                .fixedSize()
                .themeAccent()
            }
            ThemeGrid(title: Words.SettingsLook.darkTheme, side: .dark, selection: demo.map { .constant($0.dark) } ?? $dark)
                .id(ThemeGrid.scrollID(.dark))
            ThemeGrid(title: Words.SettingsLook.lightTheme, side: .light, selection: demo.map { .constant($0.light) } ?? $light)
                .id(ThemeGrid.scrollID(.light))
        }
        .onChange(of: mode) {
            NSApplication.shared.appearance = KiwiBridgeApp.appearance(ThemeMode(rawValue: mode) ?? .system)
        }
    }
}

struct ThemeGrid: View {
    static func scrollID(_ side: ThemeSide) -> String { "appearance-\(side.rawValue)" }

    let title: String
    let side: ThemeSide
    @Binding var selection: String
    @State private var search = ""

    private var themes: [ColorTheme] {
        let all = ThemeChoice.offered(in: Palette.book, side: side)
        let words = search.trimmingCharacters(in: .whitespaces)
        guard !words.isEmpty else { return all }
        return all.filter { $0.name.localizedStandardContains(words) }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Text(title)
                Spacer()
                TextField(Words.SettingsLook.search, text: $search, prompt: Text(Words.SettingsLook.search).foregroundStyle(.quietText))
                    .textFieldStyle(.roundedBorder)
                    .frame(maxWidth: 180)
            }
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 132), spacing: 10)], alignment: .leading, spacing: 10) {
                if search.isEmpty {
                    ThemeSwatch(
                        name: "Bridge", caption: Words.SettingsLook.usual, tones: nil, side: side,
                        chosen: selection == ThemeBook.bridgeID
                    ) { selection = ThemeBook.bridgeID }
                }
                ForEach(themes, id: \.id) { theme in
                    ThemeSwatch(name: theme.name, caption: nil, tones: ThemeTones(theme), side: side, chosen: selection == theme.id) {
                        selection = theme.id
                    }
                }
            }
        }
    }
}

struct ThemeSwatch: View {
    @Environment(\.palette) private var palette
    let name: String
    let caption: String?
    let tones: ThemeTones?
    let side: ThemeSide
    let chosen: Bool
    let choose: () -> Void

    var body: some View {
        Button(action: choose) {
            VStack(alignment: .leading, spacing: 6) {
                preview
                    .frame(height: 46)
                    .clipShape(.rect(cornerRadius: 8))
                Text(name).scaledFont(.callout) { [chosen] in $0.weight(chosen ? .semibold : .regular) }
                    .lineLimit(2).multilineTextAlignment(.leading).fixedSize(horizontal: false, vertical: true)
                if let caption {
                    Text(caption).scaledFont(.caption).foregroundStyle(.quietText).lineLimit(1)
                }
            }
            .padding(8)
            .frame(maxWidth: .infinity, alignment: .leading)
            .contentShape(.rect(cornerRadius: 12))
            .overlay {
                RoundedRectangle(cornerRadius: 12)
                    .strokeBorder(chosen ? (palette.accent.map { AnyShapeStyle($0) } ?? AnyShapeStyle(.tint)) : AnyShapeStyle(.clear), lineWidth: 2)
            }
        }
        .buttonStyle(.plain)
        .accessibilityLabel(name)
        .accessibilityAddTraits(chosen ? .isSelected : [])
    }

    @ViewBuilder private var preview: some View {
        if let tones {
            ZStack(alignment: .bottomLeading) {
                Color(tones.bg)
                RoundedRectangle(cornerRadius: 5).fill(Color(tones.card)).padding(6).padding(.trailing, 24)
                HStack(spacing: 4) {
                    Circle().fill(Color(tones.accent))
                    Circle().fill(Color(tones.live))
                    Circle().fill(Color(tones.decide))
                    Circle().fill(Color(tones.alert))
                }
                .frame(height: 9)
                .padding(10)
            }
        } else {
            ZStack(alignment: .bottomLeading) {
                Color(white: side == .dark ? 0.12 : 0.97)
                LinearGradient(
                    colors: [.blue.opacity(0.3), .purple.opacity(0.3), .pink.opacity(0.25)], startPoint: .topLeading,
                    endPoint: .bottomTrailing)
                RoundedRectangle(cornerRadius: 5).fill(Color(white: side == .dark ? 0.2 : 1).opacity(0.7)).padding(6).padding(.trailing, 24)
            }
        }
    }
}
