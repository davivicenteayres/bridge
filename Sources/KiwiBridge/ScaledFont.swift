import AppKit
import BridgeCore
import SwiftUI

extension EnvironmentValues {
    @Entry var textScale: Double = 1
}

extension Font.TextStyle {
    var appKit: NSFont.TextStyle {
        switch self {
        case .largeTitle: .largeTitle
        case .title: .title1
        case .title2: .title2
        case .title3: .title3
        case .headline: .headline
        case .subheadline: .subheadline
        case .body: .body
        case .callout: .callout
        case .footnote: .footnote
        case .caption: .caption1
        case .caption2: .caption2
        @unknown default: .body
        }
    }
}

struct ScaledFont: ViewModifier {
    @Environment(\.textScale) private var scale

    let style: Font.TextStyle
    let change: @Sendable (Font) -> Font

    func body(content: Content) -> some View {
        content.font(change(Self.font(style, scale: scale)))
    }

    static func font(_ style: Font.TextStyle, scale: Double) -> Font {
        guard scale != 1 else { return plain(style) }
        let base = NSFont.preferredFont(forTextStyle: style.appKit)
        return Font(base.withSize(base.pointSize * scale))
    }

    static func plain(_ style: Font.TextStyle) -> Font {
        switch style {
        case .largeTitle: .largeTitle
        case .title: .title
        case .title2: .title2
        case .title3: .title3
        case .headline: .headline
        case .subheadline: .subheadline
        case .body: .body
        case .callout: .callout
        case .footnote: .footnote
        case .caption: .caption
        case .caption2: .caption2
        @unknown default: .body
        }
    }
}

struct DefaultFont: ViewModifier {
    let scale: Double

    func body(content: Content) -> some View {
        if scale == 1 {
            content
        } else {
            content.font(ScaledFont.font(.body, scale: scale))
        }
    }
}

extension View {
    func scaledFont(_ style: Font.TextStyle, _ change: @escaping @Sendable (Font) -> Font = { $0 }) -> some View {
        modifier(ScaledFont(style: style, change: change))
    }
}
