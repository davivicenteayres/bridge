// Draws the Kiwi Bridge icon (AD4, chosen by the owner in #495): bridge arcs, deck and pillars in neon
// (#ff4d8d → #ff9a5a, with glow) on dark glass. Same geometry as the design's SVG (viewBox 200).
//   swift scripts/make-icon.swift OUTDIR
// Writes:
//   OUTDIR/foreground.png     1024², transparent, the neon shape: the layer of AppIcon.icon
//   OUTDIR/flat-1024.png      1024², the whole icon on its tile, for the .icns fallback
//   OUTDIR/menubar.png, menubar@2x.png   18 pt template (black, no glow) for the menu bar
import AppKit
import CoreGraphics

let out = URL(fileURLWithPath: CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : ".")
try? FileManager.default.createDirectory(at: out, withIntermediateDirectories: true)

let pink = CGColor(srgbRed: 1.0, green: 0x4d / 255.0, blue: 0x8d / 255.0, alpha: 1)
let orange = CGColor(srgbRed: 1.0, green: 0x9a / 255.0, blue: 0x5a / 255.0, alpha: 1)

/// The shape's strokes in SVG units (viewBox 0 0 200 200, y down).
func shapePath(width: (CGFloat) -> Void = { _ in }) -> [(CGPath, CGFloat)] {
    var parts: [(CGPath, CGFloat)] = []
    for r in [60.0, 44.0, 28.0, 12.0] {
        let p = CGMutablePath()
        p.addArc(center: CGPoint(x: 100, y: 128), radius: r, startAngle: .pi, endAngle: 0, clockwise: false)
        parts.append((p, 7))
    }
    func line(_ a: CGPoint, _ b: CGPoint, _ w: CGFloat) {
        let p = CGMutablePath(); p.move(to: a); p.addLine(to: b); parts.append((p, w))
    }
    line(CGPoint(x: 30, y: 130), CGPoint(x: 170, y: 130), 9)
    line(CGPoint(x: 52, y: 134), CGPoint(x: 52, y: 152), 7)
    line(CGPoint(x: 148, y: 134), CGPoint(x: 148, y: 152), 7)
    return parts
}

func context(_ size: Int) -> CGContext {
    let ctx = CGContext(data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0,
                        space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    // SVG coordinates: origin top-left, y down.
    ctx.translateBy(x: 0, y: CGFloat(size))
    ctx.scaleBy(x: 1, y: -1)
    return ctx
}

/// Strokes the shape with the neon gradient, plus two glow passes, inside a box of `side` at `origin`.
func drawNeon(_ ctx: CGContext, origin: CGPoint, side: CGFloat, glow: Bool) {
    let k = side / 200
    let gradient = CGGradient(colorsSpace: CGColorSpace(name: CGColorSpace.sRGB), colors: [pink, orange] as CFArray, locations: [0, 1])!
    let passes: [(blur: CGFloat, alpha: CGFloat)] = glow ? [(14, 0.55), (6, 0.8), (0, 1)] : [(0, 1)]
    for pass in passes {
        ctx.saveGState()
        ctx.translateBy(x: origin.x, y: origin.y)
        ctx.scaleBy(x: k, y: k)
        let combined = CGMutablePath()
        for (path, width) in shapePath() {
            combined.addPath(path.copy(strokingWithWidth: width, lineCap: .round, lineJoin: .round, miterLimit: 10))
        }
        ctx.beginTransparencyLayer(auxiliaryInfo: nil)
        ctx.setAlpha(pass.alpha)
        if pass.blur > 0 {
            ctx.setShadow(offset: .zero, blur: pass.blur * k, color: pink)
        }
        ctx.addPath(combined)
        ctx.clip()
        ctx.drawLinearGradient(gradient, start: CGPoint(x: 30, y: 0), end: CGPoint(x: 170, y: 0), options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
        ctx.endTransparencyLayer()
        ctx.restoreGState()
        if pass.blur > 0 {
            // A soft halo: the same shape, blurred, under the sharp stroke.
            ctx.saveGState()
            ctx.translateBy(x: origin.x, y: origin.y)
            ctx.scaleBy(x: k, y: k)
            ctx.setShadow(offset: .zero, blur: pass.blur * k * 1.6, color: pink.copy(alpha: 0.9)!)
            ctx.addPath(combined)
            ctx.setFillColor(pink.copy(alpha: 0.35 * pass.alpha)!)
            ctx.fillPath()
            ctx.restoreGState()
        }
    }
}

func save(_ ctx: CGContext, _ name: String) {
    let rep = NSBitmapImageRep(cgImage: ctx.makeImage()!)
    try! rep.representation(using: .png, properties: [:])!.write(to: out.appending(path: name))
    print(out.appending(path: name).path)
}

// 1. The .icon layer: the shape over the whole 1024 canvas (the system masks and adds the glass).
do {
    let ctx = context(1024)
    drawNeon(ctx, origin: .zero, side: 1024, glow: true)
    save(ctx, "foreground.png")
}

// 2. The flat icon for the .icns: dark glass tile (824² on 1024, macOS grid) + the shape.
do {
    let ctx = context(1024)
    let tile = CGRect(x: 100, y: 100, width: 824, height: 824)
    let shape = CGPath(roundedRect: tile, cornerWidth: 185, cornerHeight: 185, transform: nil)
    ctx.saveGState()
    ctx.setShadow(offset: CGSize(width: 0, height: 18), blur: 40, color: CGColor(gray: 0, alpha: 0.45))
    ctx.addPath(shape)
    ctx.setFillColor(CGColor(srgbRed: 0.13, green: 0.06, blue: 0.14, alpha: 1))
    ctx.fillPath()
    ctx.restoreGState()
    ctx.saveGState()
    ctx.addPath(shape)
    ctx.clip()
    let bg = CGGradient(colorsSpace: CGColorSpace(name: CGColorSpace.sRGB), colors: [
        CGColor(srgbRed: 0.24, green: 0.13, blue: 0.30, alpha: 1),
        CGColor(srgbRed: 0.10, green: 0.05, blue: 0.12, alpha: 1),
        CGColor(srgbRed: 0.16, green: 0.07, blue: 0.22, alpha: 1),
    ] as CFArray, locations: [0, 0.55, 1])!
    ctx.drawLinearGradient(bg, start: CGPoint(x: 200, y: 100), end: CGPoint(x: 824, y: 924), options: [])
    // Top sheen of the glass and a thin light rim.
    let sheen = CGGradient(colorsSpace: CGColorSpace(name: CGColorSpace.sRGB), colors: [
        CGColor(gray: 1, alpha: 0.20), CGColor(gray: 1, alpha: 0),
    ] as CFArray, locations: [0, 1])!
    ctx.drawLinearGradient(sheen, start: CGPoint(x: 0, y: 100), end: CGPoint(x: 0, y: 420), options: [])
    drawNeon(ctx, origin: CGPoint(x: 100, y: 100), side: 824, glow: true)
    ctx.restoreGState()
    ctx.addPath(shape)
    ctx.setStrokeColor(CGColor(gray: 1, alpha: 0.28))
    ctx.setLineWidth(3)
    ctx.strokePath()
    save(ctx, "flat-1024.png")
}

// 3. Menu bar template: only the shape, black, cropped to its bounds (x 30…170, y 68…152 in SVG units).
for scale in [1, 2] {
    let pt: CGFloat = 18
    let px = Int(pt) * scale
    let ctx = context(px)
    let k = CGFloat(px) / 140  // 140 SVG units wide
    ctx.translateBy(x: 0, y: (CGFloat(px) - 84 * k) / 2)
    ctx.scaleBy(x: k, y: k)
    ctx.translateBy(x: -30, y: -68)
    for (path, width) in shapePath() {
        ctx.addPath(path.copy(strokingWithWidth: width * 1.35, lineCap: .round, lineJoin: .round, miterLimit: 10))
    }
    ctx.setFillColor(CGColor(gray: 0, alpha: 1))
    ctx.fillPath()
    save(ctx, scale == 1 ? "menubar.png" : "menubar@2x.png")
}
