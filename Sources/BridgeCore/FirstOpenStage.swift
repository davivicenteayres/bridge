import Foundation

extension FirstOpen {
    struct Span {
        var from: SVGPoint
        var to: SVGPoint
        var along: SVGPoint
        var length: Double

        init(_ a: SVGPoint, _ b: SVGPoint, _ ra: Double, _ rb: Double) {
            let dx = b.x - a.x, dy = b.y - a.y
            let whole = hypot(dx, dy)
            along = SVGPoint(dx / whole, dy / whole)
            from = SVGPoint(a.x + along.x * ra, a.y + along.y * ra)
            to = SVGPoint(b.x - along.x * rb, b.y - along.y * rb)
            length = whole - ra - rb
        }
    }

    struct Standing {
        var x: Double
        var y: Double
        var z = 0.0
        var size: Double
    }

    static let tilt = 0.56

    static func deckHeight(_ u: Double) -> Double { 13 * 4 * u * (1 - u) }

    static func blink(calm: Bool, _ clock: Double) -> Double {
        calm ? 1 : clock.truncatingRemainder(dividingBy: 3.3) > 3.15 ? 0.1 : 1
    }

    static func wrapped(_ progress: Double) -> Double {
        progress < 0 ? 0 : progress <= 1 ? progress : progress.truncatingRemainder(dividingBy: 1)
    }

    struct Stage {
        var turn = 0.0
        var x: Double
        var y: Double
        var zoom: Double
        var calm: Bool

        func project(_ px: Double, _ py: Double, _ z: Double = 0) -> SVGPoint {
            let c = cos(turn), s = sin(turn)
            return SVGPoint(x + (px * c - py * s) * zoom, y + ((px * s + py * c) * tilt - z * 0.83) * zoom)
        }

        func onBridge(_ over: Span, _ u: Double) -> SVGPoint {
            project(over.from.x + over.along.x * u * over.length, over.from.y + over.along.y * u * over.length, deckHeight(u))
        }

        func floor(_ alpha: Double) -> [Shape] {
            guard alpha > 0 else { return [] }
            var dots: [Dot] = []
            for a in -11...11 {
                for b in -9...9 {
                    let px = Double(a) * 58, py = Double(b) * 58
                    let far = hypot(px, py) / 620
                    if far >= 1 { continue }
                    let at = project(px, py, -16)
                    dots.append(Dot(x: at.x, y: at.y, alpha: (1 - far) * 0.34 * alpha))
                }
            }
            return [Shape(form: .dots(dots, r: 1.5), fill: .flat(.dot, 1))]
        }

        func plate(_ px: Double, _ py: Double, _ radius: Double, alpha: Double, grown: Double, edge: Tint) -> [Shape] {
            guard alpha > 0 else { return [] }
            let at = project(px, py)
            let rx = radius * grown * zoom
            let ry = rx * tilt
            let drop = 13 * zoom
            return [
                Shape(form: .ellipse(x: at.x, y: at.y + drop * 1.9, rx: rx * 1.12, ry: ry * 1.12), fill: .flat(edge, 0.1 * alpha)),
                Shape(
                    form: .wall(x: at.x, y: at.y, rx: rx, ry: ry, drop: drop), fill: .flat(.wall, alpha), stroke: .flat(edge, 0.35 * alpha), width: 1.2),
                Shape(form: .ellipse(x: at.x, y: at.y, rx: rx, ry: ry), fill: .plate(alpha), stroke: .flat(edge, alpha), width: 2.2),
                Shape(form: .ellipse(x: at.x, y: at.y, rx: rx * 0.82, ry: ry * 0.82), stroke: .flat(edge, 0.28 * alpha), width: 1.2),
            ]
        }

        func emptyPlate(_ px: Double, _ py: Double, _ radius: Double, alpha: Double) -> [Shape] {
            guard alpha > 0 else { return [] }
            let at = project(px, py)
            let rx = radius * zoom
            return [
                Shape(
                    form: .ellipse(x: at.x, y: at.y, rx: rx, ry: rx * tilt), fill: .flat(.emptyPlate, alpha), stroke: .flat(.faint, alpha), width: 2,
                    dash: [7, 8])
            ]
        }

        func bridge(_ over: Span, built: Double, lights: [Double] = [], riders: [Shape] = [], start: Tint, end: Tint) -> [Shape] {
            guard built > 0 else { return riders }
            let half = 15.0
            let rise = min(64, over.length * 0.34)
            let deck = calm ? 1 : clamp(built / 0.55)
            let arch = calm ? 1 : clamp((built - 0.22) / 0.62)
            let seen = calm ? built : 1
            let from = project(over.from.x, over.from.y)
            let to = project(over.to.x, over.to.y)
            let behind = over.along.x * cos(turn) - over.along.y * sin(turn) >= 0 ? -1.0 : 1.0

            func at(_ u: Double, _ side: Double, _ z: Double) -> SVGPoint {
                project(
                    over.from.x + over.along.x * u * over.length - over.along.y * side,
                    over.from.y + over.along.y * u * over.length + over.along.x * side, z)
            }
            func archHeight(_ u: Double) -> Double { deckHeight(u) + rise * 4 * u * (1 - u) }
            func paint(_ alpha: Double) -> Paint { .line(from: from, to: to, start: start, end: end, alpha: alpha) }
            func run(_ side: Double, until: Double, _ height: (Double) -> Double) -> [SVGPoint] {
                let steps = max(1, Int((26 * until).rounded(.up)))
                return (0...steps).map { i in
                    let u = until * Double(i) / Double(steps)
                    return at(u, side, height(u))
                }
            }
            func line(_ points: [SVGPoint], _ width: Double, _ alpha: Double) -> Shape {
                Shape(form: .poly(points, closed: false), stroke: paint(alpha * seen), width: width * zoom)
            }
            func rail(_ side: Double, front: Bool) -> [Shape] {
                var shapes: [Shape] = []
                if arch > 0 { shapes.append(line(run(side, until: arch, archHeight), front ? 4.4 : 3, front ? 1 : 0.5)) }
                let cables = Int((over.length / 17).rounded())
                for i in stride(from: 1, to: cables, by: 1) {
                    let u = Double(i) / Double(cables)
                    let down = clamp((arch - u) * 8)
                    if down <= 0 { continue }
                    let top = archHeight(u)
                    let low = top - (top - deckHeight(u)) * down
                    shapes.append(line([at(u, side, top), at(u, side, low)], front ? 1.7 : 1.2, front ? 0.75 : 0.35))
                }
                return shapes
            }

            let left = run(-half, until: deck, deckHeight)
            let right = run(half, until: deck, deckHeight)
            let ground = run(-half, until: deck) { _ in -15 } + run(half, until: deck) { _ in -15 }.reversed()
            var shapes = [Shape(form: .poly(ground, closed: true), fill: .flat(.shadow, 0.38 * seen))]
            shapes += rail(behind * half, front: false)
            shapes.append(Shape(form: .poly(left + right.reversed(), closed: true), fill: paint(0.26 * seen)))
            let planks = Int((over.length / 9).rounded())
            for i in stride(from: 1, to: planks, by: 1) {
                let u = Double(i) / Double(planks)
                if u < deck { shapes.append(line([at(u, -half, deckHeight(u)), at(u, half, deckHeight(u))], 1, 0.4)) }
            }
            for u in lights {
                let a = max(0, u - 0.07), b = min(1, u + 0.07), side = half * 0.55
                let corners = [at(a, -side, deckHeight(a)), at(b, -side, deckHeight(b)), at(b, side, deckHeight(b)), at(a, side, deckHeight(a))]
                shapes.append(Shape(form: .poly(corners, closed: true), fill: .flat(.live, 0.85 * sin(u * .pi) * seen)))
            }
            shapes += [line(left, 2.4, 1), line(right, 2.4, 1)]
            return shapes + riders + rail(-behind * half, front: true)
        }

        func standing(_ kind: Machine, _ place: Standing, alpha: Double, agent: AgentRole?, guest: AgentRole? = nil, clock: Double) -> [Shape] {
            guard alpha > 0 else { return [] }
            let at = project(place.x, place.y, place.z)
            let ground = project(place.x, place.y)
            let scale = place.size * zoom
            let foot: Double
            let head: Double
            switch kind {
            case .note: (foot, head) = (38, 38)
            case .desk: (foot, head) = (42, 42)
            case .cloud: (foot, head) = (36, 42)
            case .server: (foot, head) = (40, 42)
            }
            let middle = at.y + 9 * zoom - foot * scale
            let top = middle - head * scale + 3
            let open = blink(calm: calm, clock + place.x * 0.01)
            var shapes = [
                Shape(
                    form: .ellipse(x: ground.x, y: ground.y + 7 * zoom, rx: 46 * scale, ry: 13 * scale),
                    fill: .flat(.shadow, 0.5 * alpha * (1 - clamp(place.z / 160))))
            ]
            shapes += machine(kind, at.x, middle, scale: scale, alpha: alpha)
            if let agent { shapes += character(agent, at.x, top, scale: 0.46 * zoom * clamp(place.size * 1.05, 0, 1.12), alpha: alpha, open: open) }
            if let guest { shapes += character(guest, at.x + 27 * scale, top, scale: 0.46 * zoom, alpha: alpha, open: open) }
            return shapes
        }

        func label(_ px: Double, _ py: Double, _ radius: Double, _ name: String, progress: Double, alpha: Double) -> [Shape] {
            guard alpha > 0 else { return [] }
            let at = project(px, py)
            let base = at.y + (radius * tilt + 30) * zoom
            return [
                text(at.x, base, 14 * min(1.1, zoom), .ink, name, weight: 600, alpha: alpha),
                rect(at.x - 34, base + 8, 68, 4, 2, .track, alpha),
                rect(at.x - 34, base + 8, 68 * progress, 4, 2, .live, alpha),
            ]
        }
    }
}
