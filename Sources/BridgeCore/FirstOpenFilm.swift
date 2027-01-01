import Foundation

extension FirstOpen.Side {
    var other: Self { self == .mac ? .windows : .mac }
    var name: String { self == .mac ? "Mac" : "Windows" }
    var place: String { self == .mac ? Words.Places.mac : Words.Places.windows }
    var here: String { self == .mac ? Words.ProfilePage.thisMac : Words.ProfilePage.thisWindows }
    var confirm: String { self == .mac ? "Touch ID" : "Windows Hello" }
    var kind: FirstOpen.Machine { self == .mac ? .note : .desk }
    var number: String { self == .mac ? "482915" : "730264" }
}

extension FirstOpen {
    public struct Layer: Equatable, Sendable {
        public var alpha: Double
        public var shapes: [Shape]

        public init(alpha: Double, shapes: [Shape]) {
            self.alpha = alpha
            self.shapes = shapes
        }
    }

    public struct WelcomeWords: Equatable, Sendable {
        public var title: Double
        public var line: Double
        public var button: Double
        public var rise: Double

        public static let all = WelcomeWords(title: 1, line: 1, button: 1, rise: 0)
    }

    public struct WelcomePlace: Equatable, Sendable {
        public static let title = 46.0
        public static let line = 20.0
        public static let gap = 12.0
        static let middle = 411.0
        static let room = 156.0

        public let words: Double
        public let wordsY: Double
        public let buttonY: Double

        public init(width: Double, height: Double, textScale: Double) {
            let unit = min(width / 1280, height / 800)
            words = max(0.1, min(textScale, (Self.room * unit - Self.gap) / ((Self.title + Self.line) * 1.22)))
            wordsY = height / 2 + (Self.middle - 400) * unit
            buttonY = height / 2 + 241 * unit
        }
    }

    static var steps: [(String, Double)] {
        [(Words.FirstFilm.found, 1.6), (Words.FirstFilm.keys, 2.9), (Words.FirstFilm.numbers, 7.7), (Words.FirstFilm.tunnel, 11.4)]
    }

    static func boxes(_ x: Double, _ y: Double, _ digits: String, typed: Int, _ tint: Tint, _ alpha: Double) -> [Shape] {
        digits.enumerated().flatMap { i, digit in
            let left = x + Double(i) * 50 + (i > 2 ? 16 : 0)
            let box = rect(left, y, 42, 52, 9, .field, alpha, edge: i == typed ? .link : .panelEdge, width: 2)
            return i < typed ? [box, text(left + 21, y + 36, 26, tint, String(digit), weight: 600, alpha: alpha, mono: true)] : [box]
        }
    }

    public static func pairing(_ t: Double, calm: Bool, here: Side) -> [Shape] {
        let panels = [(x: 90.0, side: here), (x: 690.0, side: here.other)]
        let a = panels[0].x, b = panels[1].x
        var shapes = [text(640, 76, 24, .ink, Words.FirstFilm.title, weight: 700)]
        for (x, side) in panels {
            shapes.append(rect(x, 118, 500, 400, 20, .panel, edge: .panelEdge))
            shapes.append(text(x + 28, 156, 17, .soft, side.name, weight: 600, centered: false))
        }
        let asking = 1 - ramp(t, 2.7, 0.3), typing = ramp(t, 2.9, 0.4), confirming = ramp(t, 8, 0.35), done = ramp(t, 11.6, 0.5)
        if asking > 0 {
            shapes += [
                text(a + 250, 290, 21, .ink, Words.FirstFilm.add, weight: 600, alpha: asking),
                text(a + 250, 322, 16, .soft, t > 1.6 ? Words.FirstFilm.answered : Words.FirstFilm.waiting, alpha: asking),
                text(b + 250, 274, 21, .ink, Words.FirstFilm.another, weight: 600, alpha: asking),
                text(b + 250, 304, 18, .soft, Words.FirstFilm.pairAsk, alpha: asking),
                rect(b + 170, 334, 160, 46, 12, .link, asking),
                text(b + 250, 363, 16, .onLink, Words.FirstFilm.pair, weight: 600, alpha: asking),
            ]
            if t > 2.1 { shapes.append(rect(b + 170, 334, 160, 46, 12, nil, ramp(t, 2.1, 0.2) * asking, edge: .ink, width: 3)) }
        }
        if typing > 0 {
            let alpha = typing * (1 - confirming)
            for (index, (x, side)) in panels.enumerated() {
                let typed = Int((ramp(t, index == 0 ? 4 : 5.8, 1.7) * 6.01).rounded(.down))
                shapes.append(text(x + 92, 212, 15, .soft, Words.FirstFilm.numberHere, centered: false, alpha: alpha))
                shapes += boxes(x + 92, 226, side.number, typed: 6, .link, alpha)
                shapes.append(text(x + 92, 326, 15, .soft, Words.FirstFilm.typeTheirs, centered: false, alpha: alpha))
                shapes += boxes(x + 92, 340, side.other.number, typed: typed, .ink, alpha)
                shapes.append(text(x + 92, 430, 14, .faint, Words.FirstFilm.onlySeen, centered: false, alpha: alpha))
                shapes.append(text(x + 92, 450, 14, .faint, Words.FirstFilm.onYours, centered: false, alpha: alpha))
            }
        }
        if confirming > 0 {
            let alpha = confirming * (1 - ramp(t, 11.2, 0.35))
            for (index, (x, side)) in panels.enumerated() {
                let pressed = ramp(t, index == 0 ? 8.6 : 9.4, 0.45)
                let ring = Form.arc(
                    x: x + 250, y: 270, r: 44 + (calm ? 0 : 4 * sin(pressed * .pi)), from: 0, sweep: 2 * .pi * (pressed > 0 ? pressed : 1))
                shapes.append(Shape(form: ring, stroke: .flat(pressed > 0 ? .live : .ring, alpha), width: 5))
                if pressed > 0.6 { shapes += tick(x + 250, 270, drawn: ramp(pressed, 0.6, 0.4), alpha: alpha) }
                shapes.append(text(x + 250, 356, 20, .ink, side.confirm, weight: 600, alpha: alpha))
                shapes.append(text(x + 250, 386, 16, .soft, pressed >= 1 ? Words.FirstFilm.confirmed : Words.FirstFilm.confirm, alpha: alpha))
            }
        }
        shapes += Stage(x: 640, y: 330, zoom: 1.15, calm: calm).bridge(
            Span(SVGPoint(-78, 0), SVGPoint(78, 0), 0, 0), built: calm ? ramp(t, 11.2, 0.4) : inOut(ramp(t, 11.2, 1.2)), start: .live, end: .liveEnd)
        if done > 0 {
            for (x, side) in panels {
                shapes += tick(x + 250, 250, drawn: ramp(t, 11.7, 0.5), alpha: done)
                shapes.append(text(x + 250, 356, 22, .ink, Words.FirstFilm.linkedTo(name: side.other.place), weight: 700, alpha: done))
                shapes.append(text(x + 250, 386, 16, .soft, Words.FirstFilm.sealed, alpha: done))
            }
        }
        for (index, (step, start)) in steps.enumerated() {
            let x = 205 + Double(index) * 250
            let k = ramp(t, start, 0.35)
            shapes += k > 0 ? tick(x, 706, drawn: k) : [Shape(form: .ellipse(x: x, y: 706, rx: 10, ry: 10), stroke: .flat(.ring, 1), width: 2)]
            shapes.append(text(x + 20, 711, 15, k > 0 ? .ink : .faint, step, weight: k > 0 ? 600 : 400, centered: false))
        }
        return shapes
    }

    public static func firstAgent(_ t: Double, calm: Bool, here: Side) -> [Shape] {
        let stage = Stage(x: 640, y: 410, zoom: 1.12, calm: calm)
        let far = SVGPoint(285, -250)
        let away = here.other
        let seen = ramp(t, 0.1, 0.5)
        var shapes = [
            text(640, 70, 24, .ink, Words.Tabs.ponte, weight: 700),
            text(640, 99, 15, .soft, Words.FirstFilm.around),
        ]
        shapes += stage.floor(seen)
        for (x, y) in [(-285.0, -250.0), (-285, 250), (285, 250)] {
            let alpha = ramp(t, 0.5, 0.5)
            let at = stage.project(x, y)
            shapes += stage.emptyPlate(x, y, 66, alpha: alpha)
            if alpha > 0 { shapes.append(text(at.x, at.y + 5, 15, .soft, Words.FirstFilm.addOne, alpha: alpha)) }
        }
        let works = ramp(t, 2.7, 0.9), waits = 1 - ramp(t, 2.5, 0.3)
        shapes += stage.plate(far.x, far.y, 66, alpha: ramp(t, 0.8, 0.3), grown: calm ? 1 : spring(ramp(t, 0.8, 0.8)), edge: .live)
        shapes += stage.standing(
            away.kind, Standing(x: far.x, y: far.y, size: 1.05), alpha: ramp(t, 0.9, 0.3), agent: t > 2.7 ? .builder : nil, clock: t)
        shapes += stage.plate(0, 0, 96, alpha: seen, grown: 1, edge: .link)
        shapes += stage.standing(here.kind, Standing(x: 0, y: 0, size: 1.42), alpha: seen, agent: nil, clock: t)
        shapes += stage.bridge(
            Span(SVGPoint(0, 0), far, 96, 66), built: calm ? ramp(t, 0.3, 0.4) : inOut(ramp(t, 0.3, 1.1)),
            lights: t > 1.6 && !calm ? [(t * 0.5).truncatingRemainder(dividingBy: 1)] : [], start: .live, end: .liveEnd)
        let at = stage.project(far.x, far.y)
        let base = at.y + 66 * tilt * stage.zoom + 34
        let low = stage.y + 96 * tilt * stage.zoom
        let named = ramp(t, 1, 0.35), button = ramp(t, 1.2, 0.35)
        shapes += [
            text(640, low + 36, 17, .ink, here.here, weight: 700),
            text(640, low + 58, 14, .soft, Words.FirstFilm.empty),
            text(at.x, base, 17, .ink, away.name, weight: 700, alpha: named),
            text(at.x, base + 22, 14, .soft, Words.FirstFilm.linkedEmpty, alpha: waits * named),
            text(at.x, base + 22, 14, .live, Words.FirstFilm.working, weight: 600, alpha: works),
            rect(at.x + 88, at.y - 20, 112, 38, 12, .control, button, edge: .link),
            text(at.x + 144, at.y + 4.5, 15, .ink, Words.FirstFilm.newAgent, weight: 600, alpha: button),
        ]
        if t > 1.9 { shapes.append(rect(at.x + 88, at.y - 20, 112, 38, 12, nil, between(t, 1.9, 2.7, fade: 0.2), edge: .ink, width: 3)) }
        shapes.append(text(640, 740, 17, .soft, Words.FirstFilm.same, alpha: ramp(t, 3.4, 0.5)))
        return shapes
    }

    public static func welcome(_ t: Double, calm: Bool) -> [Shape] {
        let roles: [AgentRole] = [.lead, .builder, .reviewer, .bugHunter, .explorer, .releaser]
        return glyph(640, 235, size: 250, drawn: calm ? 1 : inOut(ramp(t, 0.2, 1.4)))
            + roles.enumerated().flatMap { index, role -> [Shape] in
                let start = 1.9 + Double(index) * 0.13
                let k = ramp(t, start, 0.8)
                let x = 640 + (Double(index) - 2.5) * 76
                let up = clamp((t - start) / 0.55)
                let hop = calm ? 0 : abs(sin(up * .pi)) * 26 * (1 - up * 0.3)
                return [Shape(form: .ellipse(x: x, y: 566, rx: 20 * clamp(k * 2), ry: 5), fill: .flat(.shadow, 0.45))]
                    + character(
                        role, x, 566 - hop, scale: (calm ? 1 : spring(k)) * 0.62, alpha: ramp(t, start, 0.2),
                        open: blink(calm: calm, t + Double(index) * 0.37))
            }
    }

    public static func icon(_ t: Double, calm: Bool) -> [Shape] {
        glyph(0, 0, size: 118, drawn: calm ? 1 : inOut(ramp(t, 0.2, 1.3)))
    }

    public static func welcomeWords(_ t: Double, calm: Bool) -> WelcomeWords {
        let title = ramp(t, 1.1, 0.6)
        return WelcomeWords(title: title, line: ramp(t, 1.5, 0.6), button: ramp(t, 3, 0.5), rise: calm ? 0 : 14 * (1 - out(title)))
    }

    public static let welcomeAt = 19.0

    public static func film(_ t: Double, calm: Bool, here: Side) -> [Layer] {
        let fade = 0.35
        var layers: [Layer] = []
        func seen(_ from: Double, _ to: Double) -> Double { ramp(t, from, fade) * (1 - ramp(t, to - fade, fade)) }
        if t < 13.6 { layers.append(Layer(alpha: seen(0, 13.6), shapes: pairing(t, calm: calm, here: here))) }
        if t >= 13.4, t < 19.2 { layers.append(Layer(alpha: seen(13.4, 19.2), shapes: firstAgent(t - 13.4, calm: calm, here: here))) }
        if t >= welcomeAt { layers.append(Layer(alpha: ramp(t, welcomeAt, fade), shapes: welcome(t - welcomeAt, calm: calm))) }
        return layers
    }
}
