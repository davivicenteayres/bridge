import Foundation

extension FirstOpen {
    struct Spoke {
        var kind: Machine
        var x: Double
        var y: Double
        var name: String
        var agent: AgentRole
        var start: Double
    }

    static var desk: Spoke { Spoke(kind: .desk, x: 262, y: -318, name: Words.FirstHub.desktop, agent: .builder, start: 1.3) }
    static var spokes: [Spoke] {
        [
            desk,
            Spoke(kind: .cloud, x: 345, y: 0, name: Words.FirstHub.cloud, agent: .reviewer, start: 2.1),
            Spoke(kind: .server, x: 262, y: 318, name: Words.FirstHub.server, agent: .bugHunter, start: 2.9),
            Spoke(kind: .desk, x: -262, y: 318, name: Words.FirstHub.otherDesktop, agent: .builder, start: 3.7),
            Spoke(kind: .cloud, x: -345, y: 0, name: Words.FirstHub.cloudVm, agent: .releaser, start: 4.5),
            Spoke(kind: .note, x: -262, y: -318, name: Words.FirstHub.otherLaptop, agent: .explorer, start: 5.3),
        ]
    }

    public static let loop = 12.6..<21.5

    public static func hubTime(_ elapsed: Double) -> Double {
        guard elapsed >= loop.upperBound else { return elapsed }
        return loop.lowerBound + (elapsed - loop.lowerBound).truncatingRemainder(dividingBy: loop.upperBound - loop.lowerBound)
    }

    public static func login(_ elapsed: Double, calm: Bool) -> [Shape] {
        hub(hubTime(elapsed), clock: elapsed, calm: calm)
    }

    public static func hub(_ t: Double, clock: Double, calm: Bool) -> [Shape] {
        let stage = Stage(turn: calm ? 0 : 0.05 * sin(clock * 0.42), x: 420, y: 412, zoom: 0.96, calm: calm)
        let centre = 96.0, far = 62.0, crossing = 7.8, traveler = 3
        let swap = ramp(t, loop.lowerBound, 1.9) - ramp(t, 17.6, 1.9)
        let eased = inOut(swap)
        let swapped = swap >= 0.5
        let still = swap == 0 || swap == 1
        func grown(_ start: Double) -> Double { calm ? 1 : spring(ramp(t, start, 0.8)) }
        func jump(_ start: Double) -> Double { calm ? 1 : 0.55 + 0.45 * spring(ramp(t, start, 0.9)) }
        func shown(_ spoke: Spoke) -> Double { ramp(t, spoke.start + 0.75, 0.35) }

        var noteAt = Standing(x: 0, y: 0, size: 1.42)
        var deskAt = Standing(x: desk.x, y: desk.y, size: 1)
        if swap > 0, !calm {
            let long = hypot(desk.x, desk.y)
            let wave = sin(eased * .pi)
            let nx = -desk.y / long * wave * 105, ny = desk.x / long * wave * 105
            let back = 1 - eased
            noteAt = Standing(x: desk.x * eased + nx, y: desk.y * eased + ny, z: wave * 58, size: 1.42 - 0.42 * eased)
            deskAt = Standing(x: desk.x * back - nx, y: desk.y * back - ny, z: wave * 58 + 18 * wave, size: 1 + 0.42 * eased)
        }
        if calm, swapped {
            noteAt = Standing(x: desk.x, y: desk.y, size: 1)
            deskAt = Standing(x: 0, y: 0, size: 1.42)
        }

        let fade = calm && swap > 0 && swap < 1 ? abs(1 - swap * 2) : 1
        let crossed = ramp(t, crossing, 2.6)
        let left = t > crossing
        let arrived = calm ? t > crossing + 0.8 : crossed >= 1
        func drawNote() -> [Shape] {
            var place = noteAt
            place.size *= jump(0.2)
            return stage.standing(.note, place, alpha: ramp(t, 0.2, 0.4) * fade, agent: .lead, guest: arrived ? .builder : nil, clock: clock)
        }
        func drawDesk() -> [Shape] {
            var place = deskAt
            place.size *= jump(desk.start + 0.75)
            return stage.standing(.desk, place, alpha: shown(desk) * fade, agent: .builder, clock: clock)
        }
        func walking(_ over: Span, _ spoke: Spoke) -> [Shape] {
            let u = inOut(crossed)
            var at: SVGPoint
            if u < 0.12 {
                let home = stage.project(spoke.x, spoke.y), edge = stage.onBridge(over, 1)
                at = SVGPoint(home.x + (edge.x - home.x) * u / 0.12, home.y - 20 + (edge.y - home.y + 20) * u / 0.12)
            } else if u < 0.86 {
                at = stage.onBridge(over, 1 - (u - 0.12) / 0.74)
            } else {
                let edge = stage.onBridge(over, 0), middle = stage.project(0, 0)
                let m = (u - 0.86) / 0.14
                at = SVGPoint(edge.x + (middle.x + 38 - edge.x) * m, edge.y + (middle.y - 96 - edge.y) * m - sin(m * .pi) * 34)
            }
            at.y += 4 - abs(sin(crossed * .pi * 9)) * 6
            return character(.builder, at.x, at.y, scale: 0.46 * stage.zoom, alpha: 1, open: 1)
        }

        var shapes = stage.floor(ramp(t, 0.1, 0.8))
        func draw(_ place: Int) {
            let spoke = spokes[place]
            let over = Span(SVGPoint(0, 0), SVGPoint(spoke.x, spoke.y), centre, far)
            let built = calm ? ramp(t, spoke.start, 0.5) : inOut(ramp(t, spoke.start, 1.05))
            let lit = !calm && still && t > spoke.start + 1.5
            let lights = lit ? [(clock * 0.5 + Double(place) * 0.19).truncatingRemainder(dividingBy: 1)] : []
            let gone = place == traveler && left
            let riders = gone && !arrived && !calm ? walking(over, spoke) : []
            var home = stage.plate(
                spoke.x, spoke.y, far, alpha: ramp(t, spoke.start + 0.7, 0.3), grown: grown(spoke.start + 0.7), edge: .plateEdge)
            if place != 0 {
                home += stage.standing(
                    spoke.kind, Standing(x: spoke.x, y: spoke.y, size: jump(spoke.start + 0.75)), alpha: shown(spoke), agent: gone ? nil : spoke.agent,
                    clock: clock)
            } else if still {
                home += swapped ? drawNote() : drawDesk()
            }
            let way = stage.bridge(over, built: built, lights: lights, riders: riders, start: .plateEdge, end: .bridgeEnd)
            shapes += spoke.y < 0 ? home + way : way + home
        }
        for place in [0, 5, 1, 4] { draw(place) }
        shapes += stage.plate(0, 0, centre, alpha: ramp(t, 0, 0.5), grown: grown(0), edge: .link)
        if still { shapes += swapped ? drawDesk() : drawNote() }
        for place in [2, 3] { draw(place) }
        if !still { shapes += deskAt.y < noteAt.y ? drawDesk() + drawNote() : drawNote() + drawDesk() }

        let turnover = abs(1 - swap * 2)
        let noteDone = wrapped(clock / 23 + 0.06), deskDone = wrapped((clock - 1) / 22 + 0.05)
        for (index, spoke) in spokes.enumerated() {
            let first = index == 0
            let share = first ? (swapped ? noteDone : deskDone) : wrapped((clock - spoke.start) / (20 + Double(index)) * 1.02 + 0.08)
            shapes += stage.label(
                spoke.x, spoke.y, far, first && swapped ? Words.FirstHub.laptop : spoke.name, progress: share, alpha: shown(spoke) * (first ? turnover : 1))
        }
        let here = ramp(t, 0.5, 0.4) * turnover
        shapes += stage.label(0, 0, centre, swapped ? Words.FirstHub.desktop : Words.FirstHub.laptop, progress: swapped ? deskDone : noteDone, alpha: here)
        if here > 0 {
            let at = stage.project(0, 0)
            let top = at.y + (centre * tilt + 30) * stage.zoom + 18
            shapes.append(rect(at.x - 62, top, 124, 24, 12, .live, here))
            shapes.append(text(at.x, top + 16.5, 13, .onLive, Words.FirstHub.youAreHere, weight: 700, alpha: here))
        }
        return shapes
    }
}
