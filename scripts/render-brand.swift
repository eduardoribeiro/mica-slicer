// SPDX-License-Identifier: AGPL-3.0-only
// Provenance: original
//
// Renders Vellum's brand rasters from the SVG masters (macOS only: AppKit draws the SVG, iconutil
// makes the .icns). Run after changing an SVG:
//
//   swiftc -O scripts/render-brand.swift -o /tmp/render-brand && /tmp/render-brand all
//
//   all                 everything below, from the repository root
//   png SVG OUT W H [FONT.ttf ...]   one transparent PNG (fonts are registered for the render)
//
// What `all` writes:
//   crates/vellum-gui/assets/icon/vellum-{16,32,64,128,256,512}.png   the artwork as drawn
//   crates/vellum-gui/assets/icon/vellum.ico   16..128 px as 32-bit bitmaps, 256 px as PNG
//   crates/vellum-gui/assets/icon/vellum.icns  with the margin macOS icons have (824 of 1024)
//   crates/vellum-gui/packaging/macos/dmg/variant-4{,@2x}.png   the disk image background
//   crates/vellum-gui/packaging/windows/installer-sidebar.bmp   the NSIS welcome/finish image
import AppKit
import CoreText

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data("render-brand: \(message)\n".utf8))
    exit(1)
}

func loadSVG(_ path: String) -> NSImage {
    guard let image = NSImage(contentsOf: URL(fileURLWithPath: path)) else { fail("cannot read \(path)") }
    return image
}

func registerFonts(_ paths: [String]) {
    for path in paths {
        var error: Unmanaged<CFError>?
        if !CTFontManagerRegisterFontsForURL(URL(fileURLWithPath: path) as CFURL, .process, &error) {
            fail("cannot register font \(path)")
        }
    }
}

/// A transparent RGBA (premultiplied) canvas.
func canvas(_ width: Int, _ height: Int) -> CGContext {
    guard let ctx = CGContext(
        data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
        space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
    ) else { fail("cannot make a \(width)x\(height) canvas") }
    ctx.interpolationQuality = .high
    return ctx
}

/// Draws `image` into `rect` of `ctx` (origin bottom left).
func draw(_ image: NSImage, in rect: CGRect, of ctx: CGContext) {
    let previous = NSGraphicsContext.current
    NSGraphicsContext.current = NSGraphicsContext(cgContext: ctx, flipped: false)
    image.draw(in: rect, from: .zero, operation: .sourceOver, fraction: 1)
    NSGraphicsContext.current = previous
}

/// The artwork at `size` px square, scaled to `fill` of the canvas and centred.
func square(_ image: NSImage, _ size: Int, fill: CGFloat = 1) -> CGContext {
    let ctx = canvas(size, size)
    let side = CGFloat(size) * fill
    draw(image, in: CGRect(x: (CGFloat(size) - side) / 2, y: (CGFloat(size) - side) / 2, width: side, height: side), of: ctx)
    return ctx
}

func png(_ ctx: CGContext) -> Data {
    guard let cg = ctx.makeImage(),
          let data = NSBitmapImageRep(cgImage: cg).representation(using: .png, properties: [:])
    else { fail("cannot encode a PNG") }
    return data
}

func write(_ data: Data, _ path: String) {
    do { try data.write(to: URL(fileURLWithPath: path)) } catch { fail("cannot write \(path): \(error)") }
    print("wrote \(path)")
}

func le16(_ v: Int) -> [UInt8] { [UInt8(v & 255), UInt8((v >> 8) & 255)] }
func le32(_ v: Int) -> [UInt8] { le16(v & 0xffff) + le16((v >> 16) & 0xffff) }

/// One .ico image: a 32-bit bitmap (BGRA, straight alpha, bottom-up) plus its empty AND mask.
func icoBitmap(_ ctx: CGContext, _ size: Int) -> Data {
    guard let base = ctx.data else { fail("no pixels") }
    let rgba = base.assumingMemoryBound(to: UInt8.self)
    var out = Data()
    out.append(contentsOf: le32(40) + le32(size) + le32(size * 2) + le16(1) + le16(32) + le32(0) + le32(size * size * 4)
        + le32(0) + le32(0) + le32(0) + le32(0))
    for y in stride(from: size - 1, through: 0, by: -1) {  // the canvas is stored top row first
        for x in 0..<size {
            let i = (y * size + x) * 4
            let a = Int(rgba[i + 3])
            func straight(_ c: UInt8) -> UInt8 { a == 0 ? 0 : UInt8(min(255, Int(c) * 255 / a)) }
            out.append(contentsOf: [straight(rgba[i + 2]), straight(rgba[i + 1]), straight(rgba[i]), UInt8(a)])
        }
    }
    out.append(Data(count: ((size + 31) / 32 * 4) * size))
    return out
}

func ico(_ image: NSImage) -> Data {
    let sizes = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256]
    let images: [Data] = sizes.map { size in
        let ctx = square(image, size)
        return size == 256 ? png(ctx) : icoBitmap(ctx, size)
    }
    var out = Data(le16(0) + le16(1) + le16(sizes.count))
    var offset = 6 + 16 * sizes.count
    for (size, data) in zip(sizes, images) {
        out.append(contentsOf: [UInt8(size & 255), UInt8(size & 255), 0, 0] + le16(1) + le16(32) + le32(data.count) + le32(offset))
        offset += data.count
    }
    images.forEach { out.append($0) }
    return out
}

func icns(_ image: NSImage, to path: String) {
    let set = NSTemporaryDirectory() + "vellum-\(getpid()).iconset"
    try? FileManager.default.removeItem(atPath: set)
    try! FileManager.default.createDirectory(atPath: set, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(atPath: set) }
    let entries: [(String, Int)] = [
        ("16x16", 16), ("16x16@2x", 32), ("32x32", 32), ("32x32@2x", 64), ("128x128", 128), ("128x128@2x", 256),
        ("256x256", 256), ("256x256@2x", 512), ("512x512", 512), ("512x512@2x", 1024),
    ]
    for (name, size) in entries {
        try! png(square(image, size, fill: 824.0 / 1024.0)).write(to: URL(fileURLWithPath: "\(set)/icon_\(name).png"))
    }
    let tool = Process()
    tool.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
    tool.arguments = ["-c", "icns", "-o", path, set]
    try! tool.run()
    tool.waitUntilExit()
    if tool.terminationStatus != 0 { fail("iconutil failed") }
    print("wrote \(path)")
}

/// The NSIS welcome/finish image: 164 x 314, 24-bit BMP, a dark column with the logo near the top.
func sidebar(_ image: NSImage, to path: String) {
    let w = 164, h = 314
    let ctx = canvas(w, h)
    let space = CGColorSpaceCreateDeviceRGB()
    let top = CGColor(red: 0x14 / 255.0, green: 0x24 / 255.0, blue: 0x16 / 255.0, alpha: 1)
    let bottom = CGColor(red: 0x09 / 255.0, green: 0x10 / 255.0, blue: 0x0a / 255.0, alpha: 1)
    let gradient = CGGradient(colorsSpace: space, colors: [top, bottom] as CFArray, locations: [0, 1])!
    ctx.drawLinearGradient(gradient, start: CGPoint(x: 0, y: h), end: CGPoint(x: 0, y: 0), options: [])
    draw(image, in: CGRect(x: 40, y: h - 54 - 84, width: 84, height: 84), of: ctx)
    guard let base = ctx.data else { fail("no pixels") }
    let rgba = base.assumingMemoryBound(to: UInt8.self)
    var out = Data()
    let rowBytes = (w * 3 + 3) / 4 * 4
    out.append(contentsOf: [0x42, 0x4d] + le32(54 + rowBytes * h) + le32(0) + le32(54))
    out.append(contentsOf: le32(40) + le32(w) + le32(h) + le16(1) + le16(24) + le32(0) + le32(rowBytes * h)
        + le32(2835) + le32(2835) + le32(0) + le32(0))
    for y in stride(from: h - 1, through: 0, by: -1) {
        var row = [UInt8]()
        for x in 0..<w {
            let i = (y * w + x) * 4  // opaque: the gradient covers the whole canvas
            row += [rgba[i + 2], rgba[i + 1], rgba[i]]
        }
        row += [UInt8](repeating: 0, count: rowBytes - w * 3)
        out.append(contentsOf: row)
    }
    write(out, path)
}

func renderPNG(_ svg: String, _ out: String, _ w: Int, _ h: Int) {
    let ctx = canvas(w, h)
    draw(loadSVG(svg), in: CGRect(x: 0, y: 0, width: w, height: h), of: ctx)
    write(png(ctx), out)
}

let args = CommandLine.arguments
guard args.count >= 2 else { fail("usage: render-brand all | png SVG OUT W H [FONT ...]") }
switch args[1] {
case "png":
    guard args.count >= 6, let w = Int(args[4]), let h = Int(args[5]) else { fail("usage: png SVG OUT W H [FONT ...]") }
    registerFonts(Array(args.dropFirst(6)))
    renderPNG(args[2], args[3], w, h)
case "all":
    let gui = "crates/vellum-gui"
    let icons = "\(gui)/assets/icon"
    let logo = loadSVG("\(icons)/vellum.svg")
    for size in [16, 32, 64, 128, 256, 512] { write(png(square(logo, size)), "\(icons)/vellum-\(size).png") }
    write(ico(logo), "\(icons)/vellum.ico")
    icns(logo, to: "\(icons)/vellum.icns")
    registerFonts(["IBMPlexSans-Regular.ttf", "IBMPlexSans-Medium.ttf", "IBMPlexSans-SemiBold.ttf"].map { "\(gui)/assets/fonts/\($0)" })
    let dmg = "\(gui)/packaging/macos/dmg"
    renderPNG("\(dmg)/variant-4.svg", "\(dmg)/variant-4.png", 640, 440)
    renderPNG("\(dmg)/variant-4.svg", "\(dmg)/variant-4@2x.png", 1280, 880)
    sidebar(logo, to: "\(gui)/packaging/windows/installer-sidebar.bmp")
default:
    fail("unknown command \(args[1])")
}
