import Foundation

public struct SVGPoint: Sendable, Equatable {
    public var x: Double
    public var y: Double

    public init(_ x: Double, _ y: Double) {
        self.x = x
        self.y = y
    }
}

/// One step of a path, with absolute points. Quadratic curves and arcs come out as cubics.
public enum SVGSegment: Sendable, Equatable {
    case move(SVGPoint)
    case line(SVGPoint)
    case cubic(control1: SVGPoint, control2: SVGPoint, to: SVGPoint)
    case close
}

public struct SVGPathError: Error, Equatable, CustomStringConvertible {
    public var description: String
}

/// Reads the `d` of an SVG path: M L H V C Q A Z, absolute or relative. Enough for the characters
/// the Channels draws (`Characters.swift`); smooth curves (S, T) aren't there and aren't read.
public enum SVGPath {
    public static func parse(_ d: String) throws(SVGPathError) -> [SVGSegment] {
        var tokens = Tokens(d)
        var out: [SVGSegment] = []
        var current = SVGPoint(0, 0)
        var start = SVGPoint(0, 0)
        var command: Character?

        func point(relative: Bool) throws(SVGPathError) -> SVGPoint {
            let x = try tokens.number(), y = try tokens.number()
            return relative ? SVGPoint(current.x + x, current.y + y) : SVGPoint(x, y)
        }

        while !tokens.atEnd {
            if let letter = tokens.command() {
                command = letter
            } else if command == "M" {
                command = "L"  // more pairs after a move are lines
            } else if command == "m" {
                command = "l"
            }
            guard let c = command else { throw SVGPathError(description: "o caminho não começa com um comando") }
            let relative = c.isLowercase
            switch c.uppercased() {
            case "M":
                current = try point(relative: relative)
                start = current
                out.append(.move(current))
            case "L":
                current = try point(relative: relative)
                out.append(.line(current))
            case "H":
                let x = try tokens.number()
                current = SVGPoint(relative ? current.x + x : x, current.y)
                out.append(.line(current))
            case "V":
                let y = try tokens.number()
                current = SVGPoint(current.x, relative ? current.y + y : y)
                out.append(.line(current))
            case "C":
                let c1 = try point(relative: relative), c2 = try point(relative: relative), to = try point(relative: relative)
                out.append(.cubic(control1: c1, control2: c2, to: to))
                current = to
            case "Q":
                let q = try point(relative: relative), to = try point(relative: relative)
                out.append(
                    .cubic(
                        control1: SVGPoint(current.x + 2 / 3 * (q.x - current.x), current.y + 2 / 3 * (q.y - current.y)),
                        control2: SVGPoint(to.x + 2 / 3 * (q.x - to.x), to.y + 2 / 3 * (q.y - to.y)),
                        to: to))
                current = to
            case "A":
                let rx = try tokens.number(), ry = try tokens.number(), rotation = try tokens.number()
                let large = try tokens.number() != 0, sweep = try tokens.number() != 0
                let to = try point(relative: relative)
                out.append(contentsOf: arc(from: current, rx: rx, ry: ry, rotation: rotation, large: large, sweep: sweep, to: to))
                current = to
            case "Z":
                out.append(.close)
                current = start
                command = nil  // a number right after Z is an error, not another Z
            default:
                throw SVGPathError(description: "comando \(c) não é lido")
            }
        }
        return out
    }

    /// An elliptical arc as cubics, one per quarter turn at most (SVG 1.1, appendix F.6).
    static func arc(from p0: SVGPoint, rx: Double, ry: Double, rotation: Double, large: Bool, sweep: Bool, to p1: SVGPoint) -> [SVGSegment] {
        if p0 == p1 { return [] }
        var rx = abs(rx), ry = abs(ry)
        if rx == 0 || ry == 0 { return [.line(p1)] }
        let phi = rotation * .pi / 180
        let cosPhi = cos(phi), sinPhi = sin(phi)
        let dx = (p0.x - p1.x) / 2, dy = (p0.y - p1.y) / 2
        let x1 = cosPhi * dx + sinPhi * dy, y1 = -sinPhi * dx + cosPhi * dy
        let lambda = x1 * x1 / (rx * rx) + y1 * y1 / (ry * ry)
        if lambda > 1 { rx *= lambda.squareRoot(); ry *= lambda.squareRoot() }
        let numerator = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1
        let denominator = rx * rx * y1 * y1 + ry * ry * x1 * x1
        let coefficient = (large != sweep ? 1 : -1) * max(0, numerator / denominator).squareRoot()
        let cxp = coefficient * rx * y1 / ry, cyp = -coefficient * ry * x1 / rx
        let cx = cosPhi * cxp - sinPhi * cyp + (p0.x + p1.x) / 2
        let cy = sinPhi * cxp + cosPhi * cyp + (p0.y + p1.y) / 2

        func angle(_ ux: Double, _ uy: Double, _ vx: Double, _ vy: Double) -> Double {
            atan2(ux * vy - uy * vx, ux * vx + uy * vy)
        }
        let ux = (x1 - cxp) / rx, uy = (y1 - cyp) / ry
        let theta = angle(1, 0, ux, uy)
        var delta = angle(ux, uy, (-x1 - cxp) / rx, (-y1 - cyp) / ry)
        if !sweep, delta > 0 { delta -= 2 * .pi }
        if sweep, delta < 0 { delta += 2 * .pi }

        let count = max(1, Int((abs(delta) / (.pi / 2) - 1e-9).rounded(.up)))
        let step = delta / Double(count)
        let handle = 4 / 3 * tan(step / 4)
        func at(_ t: Double) -> SVGPoint {
            SVGPoint(cx + rx * cosPhi * cos(t) - ry * sinPhi * sin(t), cy + rx * sinPhi * cos(t) + ry * cosPhi * sin(t))
        }
        func tangent(_ t: Double) -> SVGPoint {
            SVGPoint(-rx * cosPhi * sin(t) - ry * sinPhi * cos(t), -rx * sinPhi * sin(t) + ry * cosPhi * cos(t))
        }
        return (0..<count).map { i in
            let a = theta + Double(i) * step, b = a + step
            let pa = at(a), pb = i == count - 1 ? p1 : at(b)
            let ta = tangent(a), tb = tangent(b)
            return .cubic(
                control1: SVGPoint(pa.x + handle * ta.x, pa.y + handle * ta.y),
                control2: SVGPoint(pb.x - handle * tb.x, pb.y - handle * tb.y),
                to: pb)
        }
    }

    /// Walks the text: letters are commands, everything else is numbers split by spaces, commas or signs.
    private struct Tokens {
        private let chars: [Character]
        private var i = 0

        init(_ text: String) { chars = Array(text) }

        var atEnd: Bool {
            mutating get {
                skipSeparators()
                return i >= chars.count
            }
        }

        private mutating func skipSeparators() {
            while i < chars.count, chars[i].isWhitespace || chars[i] == "," { i += 1 }
        }

        /// The command letter here, if there is one.
        mutating func command() -> Character? {
            skipSeparators()
            guard i < chars.count, chars[i].isLetter, chars[i] != "e", chars[i] != "E" else { return nil }
            defer { i += 1 }
            return chars[i]
        }

        mutating func number() throws(SVGPathError) -> Double {
            skipSeparators()
            let begin = i
            if i < chars.count, chars[i] == "-" || chars[i] == "+" { i += 1 }
            var dot = false
            while i < chars.count {
                let c = chars[i]
                if c.isASCII, c.isNumber {
                    i += 1
                } else if c == ".", !dot {
                    dot = true
                    i += 1
                } else {
                    break
                }
            }
            guard let value = Double(String(chars[begin..<i])) else {
                throw SVGPathError(description: "esperava um número na posição \(begin)")
            }
            return value
        }
    }
}
