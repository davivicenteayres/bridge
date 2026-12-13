import BridgeCore
import SwiftUI

/// The character an agent wears, drawn like the Channels does: the body in the role's color, with
/// the two eyes cut out of it (`docs/design/bridge2/README.md`).
struct CharacterFace: View {
    var role: AgentRole?
    /// Eyes shut: the agent is resting or parked.
    var asleep = false
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        let character = AgentCharacter.of(role)
        let color = RoleStyle.color(role, scheme)
        Canvas { context, size in
            let scale = min(size.width, size.height) / 100
            let fit = CGAffineTransform(translationX: (size.width - 100 * scale) / 2, y: (size.height - 100 * scale) / 2)
                .scaledBy(x: scale, y: scale)
            context.drawLayer { layer in
                layer.fill(Path(svg: character.body).applying(fit), with: .color(color))
                layer.blendMode = .destinationOut
                let eyes = character.eyeCenters
                let k = character.eyes.scale
                for center in [eyes.left, eyes.right] {
                    if asleep {
                        var lid = Path()
                        lid.move(to: CGPoint(x: center.x - 4.8 * k, y: center.y - 1 * k))
                        lid.addQuadCurve(
                            to: CGPoint(x: center.x + 4.8 * k, y: center.y - 1 * k),
                            control: CGPoint(x: center.x, y: center.y + 3.8 * k))
                        layer.stroke(lid.applying(fit), with: .color(.black), style: StrokeStyle(lineWidth: 2.8 * k * scale, lineCap: .round))
                    } else {
                        let r = AgentCharacter.eyeRadius
                        let eye = Path(ellipseIn: CGRect(x: center.x - r.x * k, y: center.y - r.y * k, width: 2 * r.x * k, height: 2 * r.y * k))
                        layer.fill(eye.applying(fit), with: .color(.black))
                    }
                }
            }
        }
        .aspectRatio(1, contentMode: .fit)
        .accessibilityHidden(true)
    }
}

/// The character on its tinted tile: 28 pt in lists, bigger where the design says.
struct AgentAvatar: View {
    var role: AgentRole?
    var asleep = false
    /// The amber "!" beside it: it waits on a person.
    var alert = false
    var size: CGFloat = 28
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        CharacterFace(role: role, asleep: asleep)
            .padding(size * 0.11)
            .frame(width: size, height: size)
            .background(RoleStyle.color(role, scheme).opacity(0.14), in: .rect(cornerRadius: size * 0.25))
            .opacity(asleep ? 0.6 : 1)
            .overlay(alignment: .topTrailing) {
                if alert {
                    Text("!")
                        .font(.system(size: size * 0.46, weight: .heavy, design: .rounded))
                        .foregroundStyle(.orange)
                        .offset(x: size * 0.16, y: -size * 0.14)
                }
            }
    }
}

/// The colors of the Channels' theme (`ui/src/styles/tokens.css`), dark and light.
enum RoleStyle {
    static func color(_ role: AgentRole?, _ scheme: ColorScheme) -> Color {
        let dark = scheme == .dark
        return switch role {
        case .lead: dark ? Color(hex: 0xFFD43B) : Color(hex: 0x9A7400)
        case .builder: dark ? Color(hex: 0xFF9F43) : Color(hex: 0xC75A00)
        case .reviewer: dark ? Color(hex: 0xB48CFF) : Color(hex: 0x7A4FD6)
        case .bugHunter: dark ? Color(hex: 0xFF6B6B) : Color(hex: 0xD1342A)
        case .explorer: dark ? Color(hex: 0x5B9BFF) : Color(hex: 0x2F6FE4)
        case .releaser: dark ? Color(hex: 0x38D9A9) : Color(hex: 0x0F8A78)
        case nil: dark ? Color(hex: 0xA6ADBB) : Color(hex: 0x6B7280)
        }
    }
}

extension Color {
    init(hex: UInt32) {
        self.init(red: Double((hex >> 16) & 0xFF) / 255, green: Double((hex >> 8) & 0xFF) / 255, blue: Double(hex & 0xFF) / 255)
    }
}

extension Path {
    /// A path from the `d` of an SVG path. Empty when the text can't be read.
    init(svg d: String) {
        self.init()
        guard let segments = try? SVGPath.parse(d) else { return }
        for segment in segments {
            switch segment {
            case .move(let p): move(to: CGPoint(x: p.x, y: p.y))
            case .line(let p): addLine(to: CGPoint(x: p.x, y: p.y))
            case .cubic(let c1, let c2, let to):
                addCurve(to: CGPoint(x: to.x, y: to.y), control1: CGPoint(x: c1.x, y: c1.y), control2: CGPoint(x: c2.x, y: c2.y))
            case .close: closeSubpath()
            }
        }
    }
}
