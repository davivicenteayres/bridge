import SwiftUI

struct FilledColors: Equatable {
    let fill: Color
    let ink: Color

    init(_ tone: FilledButton.Tone, palette: Palette, scheme: ColorScheme) {
        let isDark = scheme == .dark
        switch (tone, palette.tones) {
        case (.live, let tones?): (fill, ink) = (Color(tones.live), Color(tones.onLive))
        case (.alert, let tones?): (fill, ink) = (Color(tones.alert), Color(tones.onAlert))
        case (.accent, let tones?): (fill, ink) = (Color(tones.accent), Color(tones.onAccent))
        case (.accent, nil): (fill, ink) = (Palette.blue, .white)
        case (.live, nil): (fill, ink) = isDark ? (Color(hex: 0x30D158), Color(hex: 0x07140A)) : (Color(hex: 0x1A7F37), .white)
        case (.alert, nil): (fill, ink) = isDark ? (Color(hex: 0xFF6B6B), Color(hex: 0x1A0505)) : (Color(hex: 0xD1342A), .white)
        }
    }
}

struct FilledButton: ButtonStyle {
    enum Tone: CaseIterable { case accent, live, alert }

    let tone: Tone
    @Environment(\.palette) private var palette
    @Environment(\.colorScheme) private var scheme
    @Environment(\.isEnabled) private var isEnabled
    @Environment(\.controlSize) private var size

    private var room: (side: Double, height: Double) {
        switch size {
        case .mini, .small: (9, 20)
        case .large: (14, 28)
        case .extraLarge: (18, 36)
        default: (12, 24)
        }
    }

    func makeBody(configuration: Configuration) -> some View {
        let colors = FilledColors(tone, palette: palette, scheme: scheme)
        configuration.label
            .fontWeight(.semibold)
            .foregroundStyle(isEnabled ? AnyShapeStyle(colors.ink) : AnyShapeStyle(.quietText))
            .padding(.horizontal, room.side)
            .padding(.vertical, 2)
            .frame(minHeight: room.height)
            .background(isEnabled ? AnyShapeStyle(colors.fill) : AnyShapeStyle(.quaternary), in: .capsule)
            .scaleEffect(configuration.isPressed ? 0.97 : 1)
            .contentShape(.capsule)
            .contentShape(.focusEffect, .capsule)
    }
}

extension ButtonStyle where Self == FilledButton {
    static func filled(_ tone: FilledButton.Tone) -> FilledButton { FilledButton(tone: tone) }
}
