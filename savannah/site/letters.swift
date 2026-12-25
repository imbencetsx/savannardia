// The page's headings as savannah sets its own (Sources/Search/Savannah/
// WelcomeSerif.swift): Instrument Serif's outlines, kerned by the Mac, a
// letter a path, 1000 to the size, the baseline at 0. make.py runs it.
//
//   letters FONT.ttf TRACKING < one heading a line   > JSON
import AppKit
import CoreText

let font = CTFontCreateWithFontDescriptor(
    (CTFontManagerCreateFontDescriptorsFromURL(URL(fileURLWithPath: CommandLine.arguments[1]) as CFURL) as! [CTFontDescriptor])[0], 1000, nil)
let tracking = Double(CommandLine.arguments[2])! * 1000

func drawn(_ path: CGPath) -> String {
    var out = ""
    func at(_ p: CGPoint) -> String { "\(Int(p.x.rounded())) \(Int((-p.y).rounded()))" }
    path.applyWithBlock { e in
        let p = e.pointee.points
        switch e.pointee.type {
        case .moveToPoint: out += "M" + at(p[0])
        case .addLineToPoint: out += "L" + at(p[0])
        case .addQuadCurveToPoint: out += "Q" + at(p[0]) + " " + at(p[1])
        case .addCurveToPoint: out += "C" + at(p[0]) + " " + at(p[1]) + " " + at(p[2])
        case .closeSubpath: out += "Z"
        @unknown default: break
        }
    }
    return out
}

var all: [[[String: Any]]] = []
while let text = readLine() {
    let line = CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: [
        NSAttributedString.Key(kCTFontAttributeName as String): font, NSAttributedString.Key(kCTKernAttributeName as String): tracking]))
    let end = CTLineGetTypographicBounds(line, nil, nil, nil)
    func x(_ index: Int) -> Double { index >= text.utf16.count ? end - tracking : CTLineGetOffsetForStringIndex(line, index, nil) }
    var words: [[String: Any]] = [], from = 0
    for word in text.split(separator: " ") {
        let to = from + word.utf16.count
        var letters: [String] = []
        for run in CTLineGetGlyphRuns(line) as! [CTRun] {
            let n = CTRunGetGlyphCount(run), whole = CFRange(location: 0, length: n)
            var ids = [CGGlyph](repeating: 0, count: n), at = [CGPoint](repeating: .zero, count: n), of = [CFIndex](repeating: 0, count: n)
            CTRunGetGlyphs(run, whole, &ids); CTRunGetPositions(run, whole, &at); CTRunGetStringIndices(run, whole, &of)
            for i in 0..<n where of[i] >= from && of[i] < to {
                var place = CGAffineTransform(translationX: at[i].x - x(from), y: 0)
                if let path = CTFontCreatePathForGlyph(font, ids[i], &place) { letters.append(drawn(path)) }
            }
        }
        words.append(["wide": x(to) - x(from), "gap": to >= text.utf16.count ? 0 : x(to + 1) - x(to), "letters": letters])
        from = to + 1
    }
    all.append(words)
}
print(String(data: try! JSONSerialization.data(withJSONObject: all), encoding: .utf8)!)
