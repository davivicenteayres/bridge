import BridgeCore
import SwiftUI

extension Color {
    init(_ rgba: ThemeRGBA) {
        self.init(.sRGB, red: rgba.red, green: rgba.green, blue: rgba.blue, opacity: rgba.alpha)
    }
}

struct Palette: Equatable {
    static let book = ThemeBook.load(Bundle.main.url(forResource: ThemeBook.fileName, withExtension: "json"))
    static let cardTint = 0.55
    static let blue = Color(hex: 0x0068D6)

    var tones: ThemeTones?

    var accent: Color? { tones.map { Color($0.accent) } }
    var line: Color? { tones.map { Color($0.line) } }
    var base: AnyShapeStyle { tones.map { AnyShapeStyle(Color($0.bg)) } ?? AnyShapeStyle(.background) }
    var backdrop: [Color] { tones.map { $0.backdrop.map { Color($0) } } ?? [.blue, .purple, .pink] }
    var glow: Color { tones.map { Color($0.glow) } ?? .green }

    var glass: Glass {
        guard let tones else { return .regular }
        return .regular.tint(Color(tones.card).opacity(Self.cardTint))
    }

    subscript(_ tone: Tone.Name) -> Color {
        switch tone {
        case .live: tones.map { Color($0.live) } ?? .green
        case .decide: tones.map { Color($0.decide) } ?? .orange
        case .alert: tones.map { Color($0.alert) } ?? .red
        case .liveText: tones.map { Color($0.liveText) } ?? .green
        case .decideText: tones.map { Color($0.decideText) } ?? .orange
        case .alertText: tones.map { Color($0.alertText) } ?? .red
        }
    }

    init(tones: ThemeTones? = nil) {
        self.tones = tones
    }

    init(choice: ThemeChoice, scheme: ColorScheme, book: ThemeBook = Palette.book) {
        let side = choice.side(system: scheme == .dark ? .dark : .light)
        self.init(tones: choice.theme(in: book, side: side).flatMap(ThemeTones.init))
    }
}

extension EnvironmentValues {
    @Entry var palette = Palette()
}

struct Tone: ShapeStyle {
    enum Name: Sendable {
        case live, decide, alert, liveText, decideText, alertText
    }

    let name: Name

    func resolve(in environment: EnvironmentValues) -> Color {
        if name == .decideText, environment.colorScheme == .light {
            guard let text = environment.palette.tones?.decideText else { return Color(hex: 0x9A3F00) }
            return Color(ThemeRGBA(red: text.red * 0.86, green: text.green * 0.86, blue: text.blue * 0.86, alpha: text.alpha))
        }
        if environment.palette.tones == nil {
            let isLight = environment.colorScheme == .light
            if name == .liveText, isLight { return Color(hex: 0x17692C) }
            if name == .alertText { return Color(hex: isLight ? 0xB3261E : 0xFF9C9C) }
        }
        return environment.palette[name]
    }
}

struct QuietText: ShapeStyle {
    func resolve(in environment: EnvironmentValues) -> Color {
        environment.palette.tones.map { Color($0.ink2) } ?? Color.primary.opacity(0.78)
    }
}

struct PageText: ShapeStyle {
    func resolve(in environment: EnvironmentValues) -> Color {
        environment.palette.tones.map { Color($0.ink2).mix(with: Color($0.ink), by: 0.6) } ?? Color.primary.opacity(0.85)
    }
}

extension ShapeStyle where Self == QuietText {
    static var quietText: QuietText { QuietText() }
}

extension ShapeStyle where Self == PageText {
    static var pageText: PageText { PageText() }
}

extension ShapeStyle where Self == Tone {
    static var live: Tone { Tone(name: .live) }
    static var decide: Tone { Tone(name: .decide) }
    static var alert: Tone { Tone(name: .alert) }
    static var liveText: Tone { Tone(name: .liveText) }
    static var decideText: Tone { Tone(name: .decideText) }
    static var alertText: Tone { Tone(name: .alertText) }
}

struct Themed: ViewModifier {
    static let sizes = TextSizeBook.load(Bundle.main.url(forResource: TextSizeBook.fileName, withExtension: "json"))

    @AppStorage(ThemeChoice.modeKey) private var mode: String?
    @AppStorage(ThemeChoice.darkKey) private var dark: String?
    @AppStorage(ThemeChoice.lightKey) private var light: String?
    @AppStorage(TextChoice.sizeKey) private var size: String?
    @AppStorage(TextChoice.motionKey) private var motion: String?
    @Environment(\.colorScheme) private var scheme
    @Environment(\.accessibilityReduceMotion) private var systemReducesMotion

    let demo: ThemeChoice?

    func body(content: Content) -> some View {
        let palette = Palette(choice: demo ?? ThemeChoice(mode: mode, dark: dark, light: light), scheme: scheme)
        let text = demo == nil ? TextChoice(size: size, motion: motion, book: Self.sizes) : KiwiBridgeApp.demoText
        let still = text.reducesMotion(system: systemReducesMotion)
        let scale = Self.sizes.scale(text.size)
        let themed =
            content
            .modifier(DefaultFont(scale: scale))
            .environment(\.palette, palette)
            .environment(\.textScale, scale)
            .environment(\.stillMotion, still)
            .transaction {
                if still {
                    $0.animation = nil
                    $0.disablesAnimations = true
                }
            }
        if let tones = palette.tones {
            themed.foregroundStyle(Color(tones.ink), Color(tones.ink2), Color(tones.ink3))
        } else {
            themed
        }
    }
}

struct CardGlass<S: Shape>: ViewModifier {
    @Environment(\.palette) private var palette

    let shape: S

    func body(content: Content) -> some View {
        content.glassEffect(palette.glass, in: shape)
    }
}

struct ToneGlass<S: Shape>: ViewModifier {
    @Environment(\.palette) private var palette

    let tone: Tone.Name?
    let opacity: Double
    let shape: S

    func body(content: Content) -> some View {
        content.glassEffect(tone.map { .regular.tint(palette[$0].opacity(opacity)) } ?? palette.glass, in: shape)
    }
}

struct WarningPlate: ViewModifier {
    @Environment(\.palette) private var palette

    func body(content: Content) -> some View {
        content
            .padding(.horizontal, 10)
            .padding(.vertical, 6)
            .background(palette.base, in: .rect(cornerRadius: 10))
    }
}

extension View {
    func warningPlate() -> some View {
        modifier(WarningPlate())
    }

    func themed(demo: ThemeChoice?) -> some View {
        modifier(Themed(demo: demo))
    }

    func cardGlass(in shape: some Shape) -> some View {
        modifier(CardGlass(shape: shape))
    }

    func toneGlass(_ tone: Tone.Name?, _ opacity: Double, in shape: some Shape) -> some View {
        modifier(ToneGlass(tone: tone, opacity: opacity, shape: shape))
    }
}

struct ThemeAccent: ViewModifier {
    @Environment(\.palette) private var palette

    func body(content: Content) -> some View {
        content.tint(palette.accent ?? Palette.blue)
    }
}

struct ThemeLine: View {
    @Environment(\.palette) private var palette

    var body: some View {
        if let line = palette.line {
            Rectangle().fill(line).frame(height: 1)
        } else {
            Divider()
        }
    }
}

extension View {
    func themeAccent() -> some View {
        modifier(ThemeAccent())
    }
}
