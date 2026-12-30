import BridgeCore
import SwiftUI

struct FirstOpenColors: Equatable {
    static let book = FirstOpenBook.load(Bundle.main.url(forResource: FirstOpenBook.fileName, withExtension: "json"))

    var side: ThemeSide
    var theme: ColorTheme?
    var book = Self.book

    subscript(_ tint: FirstOpen.Tint) -> Color {
        book.color(tint, side: side, theme: theme).map { Color($0) } ?? .primary
    }
}

struct FirstOpenCanvas: View {
    static let framesPerSecond = 30.0

    let layers: [FirstOpen.Layer]
    let view: CGRect
    let colors: FirstOpenColors

    var body: some View {
        Canvas { context, size in
            let scale = min(size.width / view.width, size.height / view.height)
            let place = CGAffineTransform(
                translationX: (size.width - view.width * scale) / 2 - view.minX * scale,
                y: (size.height - view.height * scale) / 2 - view.minY * scale
            ).scaledBy(x: scale, y: scale)
            for layer in layers where layer.alpha > 0 {
                var whole = context
                whole.opacity = layer.alpha
                whole.drawLayer { sheet in
                    sheet.concatenate(place)
                    for shape in layer.shapes { Self.draw(shape, in: sheet, colors) }
                }
            }
        }
        .accessibilityHidden(true)
    }

    static let cloud = Path(svg: FirstOpen.cloudPath)
    static let bodies = Dictionary(uniqueKeysWithValues: AgentRole.allCases.map { ($0, Path(svg: AgentCharacter.of($0).body)) })

    static func draw(_ shape: FirstOpen.Shape, in base: GraphicsContext, _ colors: FirstOpenColors) {
        var context = base
        switch shape.form {
        case .dots(let dots, let r):
            guard case .flat(let tint, _) = shape.fill else { return }
            let color = colors[tint]
            for dot in dots {
                context.opacity = dot.alpha
                context.fill(Path(ellipseIn: CGRect(x: dot.x - r, y: dot.y - r, width: 2 * r, height: 2 * r)), with: .color(color))
            }
        case .text(let words, let x, let y, let size, let weight, let centered, let mono):
            guard let fill = shape.fill, fill.alpha > 0, case .flat(let tint, _) = fill else { return }
            context.opacity = fill.alpha
            let font = Font.system(size: size, weight: Self.weight(weight), design: mono ? .monospaced : .default)
            let line = context.resolve(Text(verbatim: words).font(font).foregroundStyle(colors[tint]))
            let box = line.measure(in: CGSize(width: 2000, height: 200))
            context.draw(line, at: CGPoint(x: x, y: y - line.firstBaseline(in: box)), anchor: centered ? .top : .topLeading)
        default:
            let path = Self.path(shape.form)
            if let fill = shape.fill, fill.alpha > 0 {
                context.opacity = fill.alpha
                if case .plate = fill, case .ellipse(let x, let y, let rx, let ry) = shape.form {
                    var flat = context
                    flat.translateBy(x: x, y: y)
                    flat.scaleBy(x: rx, y: ry)
                    let gradient = Gradient(colors: [colors[.plateTop], colors[.plateBottom]])
                    let shading = GraphicsContext.Shading.radialGradient(
                        gradient, center: CGPoint(x: 0, y: -0.3), startRadius: 0, endRadius: 1.5)
                    flat.fill(Path(ellipseIn: CGRect(x: -1, y: -1, width: 2, height: 2)), with: shading)
                } else {
                    context.fill(path, with: Self.shading(fill, colors))
                }
            }
            if let stroke = shape.stroke, stroke.alpha > 0 {
                context.opacity = stroke.alpha
                let style = StrokeStyle(lineWidth: shape.width, lineCap: .round, lineJoin: .round, dash: shape.dash.map { CGFloat($0) })
                context.stroke(path, with: Self.shading(stroke, colors), style: style)
            }
        }
    }

    static func shading(_ paint: FirstOpen.Paint, _ colors: FirstOpenColors) -> GraphicsContext.Shading {
        switch paint {
        case .flat(let tint, _): .color(colors[tint])
        case .plate: .color(colors[.plateTop])
        case .line(let from, let to, let start, let end, _):
            .linearGradient(
                Gradient(colors: [colors[start], colors[end]]), startPoint: CGPoint(x: from.x, y: from.y), endPoint: CGPoint(x: to.x, y: to.y))
        }
    }

    static func weight(_ value: Int) -> Font.Weight {
        switch value {
        case 600: .semibold
        case 700: .bold
        case 800: .heavy
        default: .regular
        }
    }

    static func path(_ form: FirstOpen.Form) -> Path {
        switch form {
        case .poly(let points, let closed):
            Path { path in
                path.addLines(points.map { CGPoint(x: $0.x, y: $0.y) })
                if closed { path.closeSubpath() }
            }
        case .ellipse(let x, let y, let rx, let ry):
            Path(ellipseIn: CGRect(x: x - rx, y: y - ry, width: 2 * rx, height: 2 * ry))
        case .rect(let x, let y, let w, let h, let r):
            Path(roundedRect: CGRect(x: x, y: y, width: w, height: h), cornerRadius: min(r, w / 2, h / 2), style: .circular)
        case .arc(let x, let y, let r, let from, let sweep):
            Path { $0.addRelativeArc(center: CGPoint(x: x, y: y), radius: r, startAngle: .radians(from), delta: .radians(sweep)) }
        case .wall(let x, let y, let rx, let ry, let drop):
            Path { path in
                guard rx > 0, ry > 0 else { return }
                let squash = CGAffineTransform(scaleX: rx, y: ry)
                path.addRelativeArc(center: .zero, radius: 1, startAngle: .radians(.pi), delta: .radians(-.pi), transform: squash.translated(x, y))
                path.addRelativeArc(center: .zero, radius: 1, startAngle: .zero, delta: .radians(.pi), transform: squash.translated(x, y + drop))
                path.closeSubpath()
            }
        case .cloud(let x, let y, let scale):
            cloud.applying(CGAffineTransform(translationX: x, y: y).scaledBy(x: scale, y: scale))
        case .body(let role, let x, let y, let scale):
            (bodies[role] ?? Path())
                .applying(CGAffineTransform(translationX: x, y: y).scaledBy(x: scale, y: scale).translatedBy(x: -50, y: -88))
        case .dots, .text:
            Path()
        }
    }
}

extension CGAffineTransform {
    fileprivate func translated(_ x: Double, _ y: Double) -> CGAffineTransform {
        concatenating(CGAffineTransform(translationX: x, y: y))
    }
}
