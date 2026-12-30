import Foundation

public enum FirstOpen {
    public enum Tint: String, CaseIterable, Sendable {
        case backdropTop, backdropBottom, ink, soft, faint, link, onLink, live, onLive, liveEnd, plateEdge, bridgeEnd
        case plateTop, plateBottom, wall, shadow, dot, machineLine, machineFill, track, panel, panelEdge, field, ring
        case control, emptyPlate, button, onButton, eye, glyphStart, glyphEnd
        case lead, builder, reviewer
        case bugHunter = "bug-hunter"
        case explorer, releaser

        init(_ role: AgentRole) {
            self =
                switch role {
                case .lead: .lead
                case .builder: .builder
                case .reviewer: .reviewer
                case .bugHunter: .bugHunter
                case .explorer: .explorer
                case .releaser: .releaser
                }
        }
    }

    public enum Paint: Equatable, Sendable {
        case flat(Tint, Double)
        case plate(Double)
        case line(from: SVGPoint, to: SVGPoint, start: Tint, end: Tint, alpha: Double)

        public var alpha: Double {
            switch self {
            case .flat(_, let alpha), .plate(let alpha), .line(_, _, _, _, let alpha): alpha
            }
        }
    }

    public struct Dot: Equatable, Sendable {
        public var x: Double
        public var y: Double
        public var alpha: Double
    }

    public enum Form: Equatable, Sendable {
        case poly([SVGPoint], closed: Bool)
        case ellipse(x: Double, y: Double, rx: Double, ry: Double)
        case rect(x: Double, y: Double, w: Double, h: Double, r: Double)
        case arc(x: Double, y: Double, r: Double, from: Double, sweep: Double)
        case wall(x: Double, y: Double, rx: Double, ry: Double, drop: Double)
        case cloud(x: Double, y: Double, scale: Double)
        case body(AgentRole, x: Double, y: Double, scale: Double)
        case dots([Dot], r: Double)
        case text(String, x: Double, y: Double, size: Double, weight: Int, centered: Bool, mono: Bool)
    }

    public struct Shape: Equatable, Sendable {
        public var form: Form
        public var fill: Paint?
        public var stroke: Paint?
        public var width = 1.0
        public var dash: [Double] = []
    }

    public enum Machine: Sendable { case note, desk, cloud, server }
    public enum Side: Sendable { case mac, windows }

    public static let cloudPath = "M-32 34A21 21 0 0 1 -33 -8A32 32 0 0 1 28 -9A21.5 21.5 0 0 1 34 34Z"

    static func clamp(_ x: Double, _ low: Double = 0, _ high: Double = 1) -> Double { min(high, max(low, x)) }
    static func ramp(_ t: Double, _ start: Double, _ length: Double) -> Double { clamp((t - start) / length) }
    static func inOut(_ x: Double) -> Double { x < 0.5 ? 4 * x * x * x : 1 - pow(-2 * x + 2, 3) / 2 }
    static func out(_ x: Double) -> Double { 1 - pow(1 - x, 3) }
    static func spring(_ x: Double) -> Double { x >= 1 ? 1 : 1 - exp(-6 * x) * cos(9 * x) }
    static func between(_ t: Double, _ start: Double, _ end: Double, fade: Double) -> Double {
        ramp(t, start, fade) * (1 - ramp(t, end - fade, fade))
    }

    static func text(
        _ x: Double, _ y: Double, _ size: Double, _ tint: Tint, _ words: String, weight: Int = 400, centered: Bool = true, alpha: Double = 1,
        mono: Bool = false
    ) -> Shape {
        Shape(form: .text(words, x: x, y: y, size: size, weight: weight, centered: centered, mono: mono), fill: .flat(tint, alpha))
    }

    static func rect(
        _ x: Double, _ y: Double, _ w: Double, _ h: Double, _ r: Double, _ fill: Tint?, _ alpha: Double = 1, edge: Tint? = nil, width: Double = 1.5
    ) -> Shape {
        Shape(
            form: .rect(x: x, y: y, w: w, h: h, r: r), fill: fill.map { .flat($0, alpha) }, stroke: edge.map { .flat($0, alpha) },
            width: width)
    }

    static func part(of points: [SVGPoint], _ share: Double) -> [SVGPoint] {
        guard let first = points.first, share > 0 else { return [] }
        if share >= 1 { return points }
        let steps = zip(points, points.dropFirst()).map { ($0, $1, hypot($1.x - $0.x, $1.y - $0.y)) }
        var left = steps.reduce(0) { $0 + $1.2 } * share
        var kept = [first]
        for (from, to, length) in steps {
            if length >= left {
                let u = length == 0 ? 0 : left / length
                kept.append(SVGPoint(from.x + (to.x - from.x) * u, from.y + (to.y - from.y) * u))
                break
            }
            kept.append(to)
            left -= length
        }
        return kept
    }

    static func character(_ role: AgentRole, _ x: Double, _ y: Double, scale: Double, alpha: Double, open: Double) -> [Shape] {
        guard alpha > 0, scale > 0 else { return [] }
        let eyes = AgentCharacter.of(role).eyes
        let sides = [-eyes.spacing / 2, eyes.spacing / 2]
        return [Shape(form: .body(role, x: x, y: y, scale: scale), fill: .flat(Tint(role), alpha))]
            + sides.map { side in
                Shape(
                    form: .ellipse(
                        x: x + (eyes.x + side - 50) * scale, y: y + (eyes.y - 88) * scale, rx: 4.6 * eyes.scale * scale,
                        ry: (6.4 * eyes.scale * open + 0.6) * scale),
                    fill: .flat(.eye, alpha))
            }
    }

    static func machine(_ kind: Machine, _ x: Double, _ y: Double, scale: Double, alpha: Double) -> [Shape] {
        let fill = Paint.flat(.machineFill, alpha)
        let stroke = Paint.flat(.machineLine, alpha)
        let width = 5 * scale
        func box(_ left: Double, _ top: Double, _ w: Double, _ h: Double, _ r: Double) -> Shape {
            Shape(
                form: .rect(x: x + left * scale, y: y + top * scale, w: w * scale, h: h * scale, r: r * scale), fill: fill, stroke: stroke,
                width: width)
        }
        func line(_ from: Double, _ to: Double, at: Double) -> Shape {
            let level = y + at * scale
            return Shape(
                form: .poly([SVGPoint(x + from * scale, level), SVGPoint(x + to * scale, level)], closed: false), stroke: stroke, width: width)
        }
        switch kind {
        case .note:
            return [box(-40, -36, 80, 55, 8), box(-53, 27, 106, 11, 5.5)]
        case .desk:
            let power = Form.ellipse(x: x, y: y + 20 * scale, rx: 6 * scale, ry: 6 * scale)
            return [
                box(-28, -40, 56, 80, 9), line(-13, 13, at: -23), line(-13, 13, at: -8),
                Shape(form: power, fill: fill, stroke: stroke, width: width),
            ]
        case .cloud:
            return [Shape(form: .cloud(x: x, y: y, scale: scale), fill: fill, stroke: stroke, width: width)]
        case .server:
            return [0.0, 28, 56].flatMap { row in
                [
                    box(-40, -40 + row, 80, 22, 6),
                    line(-26, 0, at: -29 + row),
                    Shape(
                        form: .ellipse(x: x + 25 * scale, y: y + (-29 + row) * scale, rx: 3.6 * scale, ry: 3.6 * scale), fill: .flat(.live, alpha)),
                ]
            }
        }
    }

    static func tick(_ x: Double, _ y: Double, drawn: Double, alpha: Double = 1) -> [Shape] {
        guard drawn > 0, alpha > 0 else { return [] }
        let seen = clamp(drawn * 2) * alpha
        let mark = [SVGPoint(x - 5, y), SVGPoint(x - 1.5, y + 4), SVGPoint(x + 5, y - 4)]
        return [
            Shape(form: .ellipse(x: x, y: y, rx: 11, ry: 11), fill: .flat(.live, seen)),
            Shape(form: .poly(part(of: mark, drawn), closed: false), stroke: .flat(.onLive, seen), width: 2.6),
        ]
    }

    static func glyph(_ x: Double, _ y: Double, size: Double, drawn: Double) -> [Shape] {
        guard drawn > 0 else { return [] }
        let z = size / 140
        func share(_ start: Double) -> Double { clamp((drawn - start) / 0.3) }
        func paint(_ alpha: Double) -> Paint {
            .line(
                from: SVGPoint(x - 70 * z, y - 110 * z), to: SVGPoint(x + 70 * z, y - 110 * z), start: .glyphStart, end: .glyphEnd, alpha: alpha)
        }
        func at(_ px: Double, _ py: Double) -> SVGPoint { SVGPoint(x + (px - 100) * z, y + (py - 110) * z) }
        func twice(_ form: Form, _ width: Double) -> [Shape] {
            [
                Shape(form: form, stroke: paint(0.16), width: (width + 9) * z),
                Shape(form: form, stroke: paint(1), width: width * z),
            ]
        }
        func line(_ a: SVGPoint, _ b: SVGPoint, _ width: Double, _ drawn: Double) -> [Shape] {
            drawn <= 0 ? [] : twice(.poly(part(of: [a, b], drawn), closed: false), width)
        }
        let centre = at(100, 128)
        let rings = [12.0, 28, 44, 60].enumerated().flatMap { index, radius -> [Shape] in
            let drawn = share(0.22 + Double(index) * 0.16)
            return drawn <= 0 ? [] : twice(.arc(x: centre.x, y: centre.y, r: radius * z, from: .pi, sweep: .pi * drawn), 7)
        }
        return line(at(30, 130), at(170, 130), 9, share(0)) + line(at(52, 134), at(52, 152), 7, share(0.12))
            + line(at(148, 134), at(148, 152), 7, share(0.12)) + rings
    }
}
