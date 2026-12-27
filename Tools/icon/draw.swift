// Draws the app icon's layers:  swiftc Tools/icon/draw.swift -o build/draw-icon && build/draw-icon
// (Apps/MacPCE/Resources/AppIcon.icon/icon.json puts them together.)
import AppKit

let out = URL(fileURLWithPath: "Apps/MacPCE/Resources/AppIcon.icon/Assets")
let size = 1024.0
func layer(_ name: String, _ draw: (CGContext) -> Void) {
    let c = CGContext(data: nil, width: Int(size), height: Int(size), bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    draw(c)
    try! NSBitmapImageRep(cgImage: c.makeImage()!).representation(using: .png, properties: [:])!.write(to: out.appendingPathComponent(name + ".png"))
}
func colour(_ r: Double, _ g: Double, _ b: Double, _ a: Double = 1) -> CGColor { CGColor(srgbRed: r, green: g, blue: b, alpha: a) }
func circle(_ c: CGContext, _ p: CGPoint, _ r: Double) { c.addEllipse(in: CGRect(x: p.x - r, y: p.y - r, width: r * 2, height: r * 2)) }
func rounded(_ c: CGContext, _ r: CGRect, _ k: Double) { c.addPath(CGPath(roundedRect: r, cornerWidth: k, cornerHeight: k, transform: nil)) }
func shade(_ c: CGContext, _ a: CGColor, _ b: CGColor, from: CGPoint, to: CGPoint) {
    c.drawLinearGradient(CGGradient(colorsSpace: CGColorSpace(name: CGColorSpace.sRGB)!, colors: [a, b] as CFArray, locations: [0, 1])!, start: from, end: to, options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
}

// A disc, with the light going round it.
layer("disc") { c in
    let p = CGPoint(x: 650, y: 640), r = 270.0
    c.saveGState()
    circle(c, p, r); circle(c, p, 44); c.clip(using: .evenOdd)
    for i in 0..<360 {
        let a = Double(i) * .pi / 180, bright = 0.80 + 0.17 * cos(a * 2 - 1), warm = max(0, cos(a * 2 + 0.6)) * 0.16
        c.move(to: p); c.addArc(center: p, radius: r + 2, startAngle: a, endAngle: a + 0.03, clockwise: false); c.closePath()
        c.setFillColor(colour(min(1, bright + warm * 0.6), bright - warm * 0.3, bright - warm)); c.fillPath()
    }
    c.restoreGState()
    c.setStrokeColor(colour(0.55, 0.50, 0.48, 0.55)); c.setLineWidth(5)
    circle(c, p, r - 3); c.strokePath()
    circle(c, p, 92); c.strokePath()
}

// A card, thin and white, with a kite on it; its contacts are at the end that goes in.
layer("card") { c in
    c.translateBy(x: 430, y: 455); c.rotate(by: 0.16)
    let card = CGRect(x: -225, y: -290, width: 450, height: 580)
    c.saveGState()
    rounded(c, card, 38); c.clip()
    shade(c, colour(0.98, 0.42, 0.17), colour(0.78, 0.14, 0.09), from: CGPoint(x: -200, y: 290), to: CGPoint(x: 200, y: -290))
    c.setFillColor(colour(1, 0.98, 0.95)); c.fill(CGRect(x: -225, y: -290, width: 450, height: 178))
    // The kite, in four, and its tail
    let k = CGPoint(x: 20, y: 135), up = 125.0, down = 150.0, side = 100.0
    let parts: [(Double, Double, CGColor)] = [(-side, up, colour(1, 0.97, 0.92)), (side, up, colour(1, 0.76, 0.33)), (-side, -down, colour(1, 0.76, 0.33)), (side, -down, colour(1, 0.97, 0.92))]
    c.saveGState()
    c.translateBy(x: k.x, y: k.y); c.rotate(by: -0.42)
    for (x, y, f) in parts {
        c.move(to: .zero); c.addLine(to: CGPoint(x: x, y: 0)); c.addLine(to: CGPoint(x: 0, y: y)); c.closePath()
        c.setFillColor(f); c.fillPath()
    }
    c.restoreGState()
    c.setStrokeColor(colour(1, 0.95, 0.88)); c.setLineWidth(11); c.setLineCap(.round)
    c.move(to: CGPoint(x: -41, y: -2)); c.addCurve(to: CGPoint(x: -185, y: -78), control1: CGPoint(x: -70, y: -70), control2: CGPoint(x: -130, y: 10)); c.strokePath()
    // The contacts
    for i in 0..<9 {
        let r = CGRect(x: -178 + Double(i) * 41, y: -262, width: 26, height: 112)
        c.saveGState(); rounded(c, r, 8); c.clip()
        shade(c, colour(0.98, 0.80, 0.40), colour(0.80, 0.55, 0.18), from: CGPoint(x: 0, y: r.maxY), to: CGPoint(x: 0, y: r.minY))
        c.restoreGState()
    }
    c.restoreGState()
}

// The pad's button, in front.
layer("button") { c in
    let p = CGPoint(x: 735, y: 300), r = 128.0
    c.saveGState(); circle(c, p, r); c.clip()
    shade(c, colour(1, 1, 1), colour(0.80, 0.77, 0.75), from: CGPoint(x: p.x, y: p.y + r), to: CGPoint(x: p.x, y: p.y - r))
    c.restoreGState()
    c.saveGState(); circle(c, p, r - 24); c.clip()
    shade(c, colour(0.99, 0.45, 0.20), colour(0.72, 0.11, 0.08), from: CGPoint(x: p.x - 30, y: p.y + r), to: CGPoint(x: p.x + 30, y: p.y - r))
    c.restoreGState()
}
