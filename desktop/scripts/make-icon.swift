// Draws the app icon: passr's white key on its blue tile, the same mark as on
// joedesigns.com/passr, set on the macOS icon grid.
//
//   swift scripts/make-icon.swift bundle/icon-1024.png
//
// The PNG is committed so a build needs nothing but sips and iconutil; rerun
// this after changing it.
import AppKit

let out = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "icon-1024.png"
let s = 1024

func rgb(_ hex: UInt32, _ alpha: CGFloat = 1) -> CGColor {
    CGColor(
        srgbRed: CGFloat((hex >> 16) & 0xff) / 255,
        green: CGFloat((hex >> 8) & 0xff) / 255,
        blue: CGFloat(hex & 0xff) / 255,
        alpha: alpha)
}

// An explicit 1024-pixel bitmap: NSImage.lockFocus would follow the screen's
// scale and write 2048 on a Retina Mac.
let rep = NSBitmapImageRep(
    bitmapDataPlanes: nil, pixelsWide: s, pixelsHigh: s, bitsPerSample: 8,
    samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
    bytesPerRow: 0, bitsPerPixel: 0)!
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
let ctx = NSGraphicsContext.current!.cgContext
let space = CGColorSpace(name: CGColorSpace.sRGB)!

// The tile, on the macOS icon grid: 824 square in 1024, with a soft shadow.
let tileRect = CGRect(x: 100, y: 100, width: 824, height: 824)
let tile = CGPath(roundedRect: tileRect, cornerWidth: 186, cornerHeight: 186, transform: nil)
ctx.saveGState()
ctx.setShadow(offset: CGSize(width: 0, height: -12), blur: 28, color: rgb(0x000000, 0.35))
ctx.addPath(tile)
ctx.setFillColor(rgb(0x4a84f8))
ctx.fillPath()
ctx.restoreGState()

// The brand blue (#4a84f8), a touch lighter at the top so it reads as a
// surface rather than a swatch.
ctx.saveGState()
ctx.addPath(tile)
ctx.clip()
let ground = CGGradient(
    colorsSpace: space, colors: [rgb(0x5a90fa), rgb(0x4a84f8), rgb(0x3f76ee)] as CFArray,
    locations: [0, 0.5, 1])!
ctx.drawLinearGradient(
    ground, start: CGPoint(x: 512, y: 924), end: CGPoint(x: 512, y: 100), options: [])
ctx.restoreGState()

// The key, measured off the 512px brand icon (full-bleed, y down) and mapped
// onto the tile.
let k: CGFloat = 824 / 512
func p(_ x: CGFloat, _ y: CGFloat) -> CGPoint { CGPoint(x: 100 + x * k, y: 924 - y * k) }
func r(_ x0: CGFloat, _ y0: CGFloat, _ x1: CGFloat, _ y1: CGFloat) -> CGRect {
    let a = p(x0, y1), b = p(x1, y0)
    return CGRect(x: a.x, y: a.y, width: b.x - a.x, height: b.y - a.y)
}

let ringCenter = p(173, 256)
let outer: CGFloat = 94 * k
let inner: CGFloat = 57 * k
let ring = CGMutablePath()
ring.addEllipse(in: CGRect(x: ringCenter.x - outer, y: ringCenter.y - outer, width: outer * 2, height: outer * 2))
ring.addEllipse(in: CGRect(x: ringCenter.x - inner, y: ringCenter.y - inner, width: inner * 2, height: inner * 2))
let blade = CGMutablePath()
blade.addRect(r(232, 229, 416, 278))  // the shaft
blade.addRect(r(344, 270, 376, 333))  // the long tooth
blade.addRect(r(392, 270, 416, 317))  // the short one

// One layer, so the shadow falls from the key as a whole.
ctx.saveGState()
ctx.setShadow(offset: CGSize(width: 0, height: -10), blur: 26, color: rgb(0x0b2a7a, 0.30))
ctx.beginTransparencyLayer(auxiliaryInfo: nil)
ctx.setFillColor(rgb(0xffffff))
ctx.addPath(ring)
ctx.fillPath(using: .evenOdd)  // even-odd punches the ring's hole
ctx.addPath(blade)
ctx.fillPath()
ctx.endTransparencyLayer()
ctx.restoreGState()

NSGraphicsContext.current = nil
try! rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: out))
print("wrote \(out)")
