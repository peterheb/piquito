import SwiftUI

/// The budgie in flight (design/README.md, Imagery): piquito.net's line
/// drawing of the bird on a dashed trail with a loop (its
/// components/Flight.astro, "loop"; the desktop's .pk-empty-bird, Android's
/// EmptyBird), in the recent list's place while the list is empty. Drawn on
/// the site's 520 x 200 box in the theme's inks, and fitted into its own box
/// at the most `share` of its width and `widest` wide, in the box's middle. It
/// never moves, and VoiceOver passes over it.
struct EmptyBird: View {
    var widest: CGFloat = 400
    var share: CGFloat = 1

    /// plume 38% and 12% into the ground, as the site's color-mix has them
    /// (scripts: the tokens' ground and plume mixed in sRGB)
    private static let bodyFill = Color(light: 0xC0E3F7, dark: 0x305671)
    private static let wingFill = Color(light: 0xE4F0F9, dark: 0x17273A)

    var body: some View {
        Canvas { ctx, size in
            let k = min(widest / 520, share * size.width / 520, size.height / 200)
            guard k > 0 else { return }
            ctx.translateBy(x: (size.width - 520 * k) / 2, y: (size.height - 200 * k) / 2)
            ctx.scaleBy(x: k, y: k)
            let round = { (w: CGFloat) in
                StrokeStyle(lineWidth: w, lineCap: .round, lineJoin: .round)
            }
            var trail = ctx
            trail.opacity = 0.6
            trail.stroke(
                Lines.trail, with: .color(Pk.inkMuted),
                style: StrokeStyle(lineWidth: 1.5, lineCap: .round, dash: [5, 7]))
            ctx.translateBy(x: 356, y: 24)
            ctx.scaleBy(x: 1.35, y: 1.35)
            var faint = ctx
            faint.opacity = 0.55
            ctx.fill(Lines.tail, with: .color(Self.bodyFill))
            ctx.stroke(Lines.tail, with: .color(Pk.ink), style: round(1.3))
            faint.stroke(Lines.tailLine, with: .color(Pk.ink), style: round(0.9))
            ctx.fill(Lines.body, with: .color(Self.bodyFill))
            ctx.stroke(Lines.body, with: .color(Pk.ink), style: round(1.3))
            ctx.fill(Lines.wing, with: .color(Self.wingFill))
            ctx.stroke(Lines.wing, with: .color(Pk.ink), style: round(1.3))
            faint.stroke(Lines.wingLine, with: .color(Pk.ink), style: round(0.9))
            ctx.fill(Lines.beak, with: .color(Pk.beak))
            ctx.stroke(Lines.beak, with: .color(Pk.ink), style: round(1.1))
            ctx.stroke(Lines.feet, with: .color(Pk.ink), style: round(1.1))
            ctx.fill(circle(69.8, 24.6, 1.75), with: .color(Pk.ink))
            ctx.fill(circle(70.3, 24, 0.5), with: .color(Pk.ground))
            ctx.fill(
                Path(ellipseIn: CGRect(x: 72.6 - 1.7, y: 33.4 - 1.4, width: 3.4, height: 2.8)),
                with: .color(Pk.plumePress))
        }
        .accessibilityHidden(true)
    }

    private func circle(_ x: CGFloat, _ y: CGFloat, _ r: CGFloat) -> Path {
        Path(ellipseIn: CGRect(x: x - r, y: y - r, width: 2 * r, height: 2 * r))
    }

    /// The drawing's paths, as the site's SVG writes them.
    private enum Lines {
        static let trail = svg(
            "M4 168 C70 172 130 160 175 132 C215 107 236 62 210 46 C186 32 152 54 166 86 "
                + "C180 116 232 124 282 113 C306.4 112.5 336.3 109.5 362.1 98.5")
        static let tail = svg("M39 40 L12 50.5 C12.5 53 14.5 54.5 17 54 L40 45 Z")
        static let tailLine = svg("M38.5 42.8 L15 52.2")
        static let body = svg(
            "M76 27 C76 20.5 71.5 16 66 16 C60.5 16 56.5 19.5 56 24.5 C50 27 43 32 37.5 38 "
                + "C36 41 37 44 40 45.5 C48 50.5 62 50.5 69 43.5 C74 39 76 33.5 76 27 Z")
        static let wing = svg(
            "M61.5 25 C58.5 16 51 8.5 40.5 4.5 Q40 9.5 44 11.5 Q44 16.5 48 18 Q48.5 22.5 52 24 "
                + "Q52.5 27.5 55 29.5")
        static let wingLine = svg("M46 9 C50 11.5 54 15 56.5 19")
        static let beak = svg("M76 26 C80 26 81.6 29 80.2 32.6 C79.2 31.6 77.6 31 76.2 31.4")
        static let feet = svg("M55.5 49 L53.5 52.6 M60 49.4 L59 53")
    }
}

/// An SVG path of absolute M, L, Q, C and Z, the only commands the drawing
/// has, each letter followed by its points.
private func svg(_ d: String) -> Path {
    var p = Path()
    var cmd: Character = "M"
    var n: [CGFloat] = []
    func pt(_ i: Int) -> CGPoint { CGPoint(x: n[i], y: n[i + 1]) }
    func flush() {
        switch cmd {
        case "M" where n.count >= 2:
            p.move(to: pt(0))
            var i = 2
            while i + 1 < n.count {
                p.addLine(to: pt(i))
                i += 2
            }
        case "L":
            var i = 0
            while i + 1 < n.count {
                p.addLine(to: pt(i))
                i += 2
            }
        case "Q":
            var i = 0
            while i + 3 < n.count {
                p.addQuadCurve(to: pt(i + 2), control: pt(i))
                i += 4
            }
        case "C":
            var i = 0
            while i + 5 < n.count {
                p.addCurve(to: pt(i + 4), control1: pt(i), control2: pt(i + 2))
                i += 6
            }
        case "Z":
            p.closeSubpath()
        default:
            break
        }
        n = []
    }
    for word in d.split(separator: " ") {
        if let c = word.first, c.isLetter {
            flush()
            cmd = c
            if let v = Double(word.dropFirst()) { n.append(CGFloat(v)) }
        } else if let v = Double(word) {
            n.append(CGFloat(v))
        }
    }
    flush()
    return p
}
