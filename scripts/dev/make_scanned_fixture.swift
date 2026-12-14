// Generates a scanned-style PDF: text is rasterized into bitmaps first, so the
// resulting PDF has NO embedded text layer — exactly what a scan looks like.
// Dev-time fixture generator only; output is committed as a test fixture.
import Cocoa
import CoreText
import Foundation

let outPath = CommandLine.arguments[1]
let lines: [[String]] = [
    ["Scanned Chapter One", "Optical recognition must recover this sentence.", "The quick brown fox jumps over the lazy dog."],
    ["Scanned Chapter Two", "Entropy measures uncertainty in a system.", "Pack my box with five dozen liquor jugs."],
]

let pageRect = CGRect(x: 0, y: 0, width: 612, height: 792)
var mediaBox = pageRect
guard let consumer = CGDataConsumer(url: URL(fileURLWithPath: outPath) as CFURL),
      let pdf = CGContext(consumer: consumer, mediaBox: &mediaBox, nil) else {
    fatalError("pdf context failed")
}

for pageLines in lines {
    // 1. rasterize text into a bitmap (this is the "scan")
    let scale: CGFloat = 2.0
    let w = Int(pageRect.width * scale), h = Int(pageRect.height * scale)
    let space = CGColorSpaceCreateDeviceRGB()
    guard let raster = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0, space: space, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue) else {
        fatalError("raster context failed")
    }
    raster.scaleBy(x: scale, y: scale)
    raster.setFillColor(CGColor(gray: 1, alpha: 1))
    raster.fill(CGRect(x: 0, y: 0, width: pageRect.width, height: pageRect.height))
    raster.setFillColor(CGColor(gray: 0, alpha: 1))
    var y = pageRect.height - 120
    for line in pageLines {
        let font = CTFontCreateWithName("Helvetica" as CFString, 28, nil)
        let attrs: [NSAttributedString.Key: Any] = [
            NSAttributedString.Key(kCTFontAttributeName as String): font,
            NSAttributedString.Key(kCTForegroundColorAttributeName as String): CGColor(gray: 0, alpha: 1),
        ]
        let astr = NSAttributedString(string: line, attributes: attrs)
        let ctline = CTLineCreateWithAttributedString(astr)
        raster.textPosition = CGPoint(x: 60, y: y)
        CTLineDraw(ctline, raster)
        y -= 48
    }
    guard let image = raster.makeImage() else { fatalError("raster image failed") }

    // 2. draw ONLY the bitmap into the PDF page — no text objects
    pdf.beginPDFPage(nil)
    pdf.draw(image, in: pageRect)
    pdf.endPDFPage()
}
pdf.closePDF()
print("scanned fixture written: \(outPath)")
