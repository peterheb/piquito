import SwiftUI
import UIKit

/// About's scene: a hand-drawn garden in the line style of piquito.net's
/// drawings, where a budgie visits its birdhouse, a tree and a daisy, with a
/// bug, the sun by day or the moon and stars by night, and clouds. It is the
/// desktop's ui/mascot.js (drawMascot) ported function by function, in its
/// order and under its names, with its constants, its state machine and its
/// seeded random numbers, so that a frame at the same seed and time is the
/// desktop's; a canvas's 2D calls are Core Graphics' here, through Ctx at the
/// foot of this file, which reads as a canvas does. It draws while it is in
/// a window and not under Reduce Motion, which settles it to a still frame;
/// taps are the desktop's clicks, and an iPad's pointer is glanced at as a
/// mouse is there.
struct Mascot: View {
    @Environment(\.layoutDirection) private var direction

    var body: some View {
        // The surface reaches into the window's safe area where About puts
        // the stage against it (a phone's sensor housing and home indicator
        // in landscape), and so does the garden's canvas, with the stage's
        // box inset by what it reaches (GardenStage.inset): as mascot.js
        // draws a canvas larger than its stage, the sky and the meadow run
        // on there and the action keeps to the stage.
        GeometryReader { g in
            let i = g.safeAreaInsets
            let ltr = direction == .leftToRight
            Host(
                inset: UIEdgeInsets(
                    top: i.top, left: ltr ? i.leading : i.trailing, bottom: i.bottom,
                    right: ltr ? i.trailing : i.leading)
            )
            .ignoresSafeArea()
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Pk.surface)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(L("about_mascot"))
        .accessibilityAddTraits(.isImage)
        // VoiceOver's double tap chirps, as Enter does on the desktop
        .accessibilityAction { Garden.shared.stage?.chirp() }
    }

    private struct Host: UIViewRepresentable {
        let inset: UIEdgeInsets
        func makeUIView(context: Context) -> GardenStage { GardenStage(Garden.shared) }
        func updateUIView(_ view: GardenStage, context: Context) { view.inset = inset }
    }
}

/// The stage: the view the garden is drawn in, the display link that moves
/// it while it is shown, and the fingers on it (mascot.js's animation,
/// interaction and public API).
final class GardenStage: UIView {
    private var garden: Garden
    private var link: CADisplayLink?
    private var shown = false
    private var running = false
    private var lastNow: CFTimeInterval = 0
    /// how far the view reaches past the stage into the window's safe area
    var inset = UIEdgeInsets.zero {
        didSet { if inset != oldValue { setNeedsDisplay() } }
    }
    #if DEBUG
        /// the size and stage a -still frame was stepped at (Garden.debug)
        private var stillSize = CGSize.zero
        private var stillFrame: CGRect?
    #endif

    init(_ garden: Garden) {
        self.garden = garden
        super.init(frame: .zero)
        isOpaque = true
        contentMode = .redraw
        // Core Animation rasterizes the frame off the main thread. Drawn
        // in place, the frame cost the iPhone 16e 30% of a core at 60 a
        // second, 0.5 ms of it in draw(_:) and the rest in rasterizing
        // at the commit; drawn asynchronously, 14% across three threads,
        // and it looks the same (25 s runs of each, About open).
        layer.drawsAsynchronously = true
        registerForTraitChanges([UITraitUserInterfaceStyle.self]) { (self: Self, _) in
            self.refreshTheme()
        }
        NotificationCenter.default.addObserver(
            self, selector: #selector(calmChanged),
            name: UIAccessibility.reduceMotionStatusDidChangeNotification, object: nil)
        addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(tapped)))
        addGestureRecognizer(UIHoverGestureRecognizer(target: self, action: #selector(hovered)))
        let stroke = FingerPath(target: self, action: #selector(stroked))
        stroke.wanted = { [weak self] in self?.garden.drewL($0) ?? false }
        addGestureRecognizer(stroke)
    }

    required init?(coder: NSCoder) { fatalError() }

    // ------------------------------------------------------------ animation --

    override func didMoveToWindow() {
        super.didMoveToWindow()
        if let window {
            // as the desktop's canvas, at most two pixels to a point
            // (mascot.js, resize): a line drawing loses little to a third,
            // and each frame fills 2.25 times fewer pixels
            contentScaleFactor = min(window.traitCollection.displayScale, 2)
            show()
        } else {
            hide()
        }
    }

    private func show() {
        shown = true
        garden.stage = self
        Chirp.shared.prepare()
        refreshTheme()
        if garden.isCalmNow() { garden.settleRestingScene() }
        setNeedsDisplay()
        wake()
    }

    private func hide() {
        shown = false
        stop()
        Chirp.shared.hush()
        if garden.stage === self { garden.stage = nil }
        garden.S.pointer.active = false
        garden.settleRestingScene()
    }

    private func wake() {
        guard shown else { return }
        if garden.isCalmNow() || garden.held {
            setNeedsDisplay()
            return
        }
        if running { return }
        running = true
        lastNow = CACurrentMediaTime()
        let l = CADisplayLink(target: self, selector: #selector(tick))
        // 60 a second at most: a ProMotion screen's 120 would double the
        // drawing for motion no faster than a flight's 120 units a second
        l.preferredFrameRateRange = CAFrameRateRange(minimum: 30, maximum: 60, preferred: 60)
        // .common, so that it moves on while About scrolls
        l.add(to: .main, forMode: .common)
        link = l
    }

    /// The link holds the view: it is let go whenever nothing is to move.
    private func stop() {
        running = false
        link?.invalidate()
        link = nil
    }

    @objc private func tick(_ l: CADisplayLink) {
        if !shown {
            stop()
            return
        }
        let dt = min(0.05, max(0.001, l.timestamp - lastNow))
        lastNow = l.timestamp
        if !garden.isCalmNow() { garden.update(dt) }
        setNeedsDisplay()
        if garden.isCalmNow() { stop() }
    }

    override func draw(_ rect: CGRect) {
        guard let cg = UIGraphicsGetCurrentContext() else { return }
        let frame = stageFrame()
        #if DEBUG
            if let still = Garden.debug.still, bounds.width >= 2,
                bounds.size != stillSize || frame != stillFrame
            {
                // stepped again at each size the layout gives it, so that
                // the frame is the one the desktop steps to at this size
                stillSize = bounds.size
                stillFrame = frame
                garden = Garden(seed: Garden.debug.seed)
                garden.stage = self
                garden.S.frame = frame
                garden.P = Garden.buildPalette(traitCollection.userInterfaceStyle == .dark)
                // calm, it settles and moves no further, as show() has it
                if garden.isCalmNow() {
                    garden.settleRestingScene()
                } else {
                    garden.prime(bounds.width, bounds.height, still)
                }
                trace(
                    "garden: -still \(still) at \(bounds.width)x\(bounds.height), stage "
                        + (frame.map { "\($0)" } ?? "the whole view"))
            }
        #endif
        garden.S.frame = frame
        garden.draw(cg, bounds.width, bounds.height)
    }

    /// The stage's box within the view, nil where they are one (mascot.js's
    /// S.frame, which its resize() sets from the two boxes)
    private func stageFrame() -> CGRect? {
        if inset == .zero { return nil }
        let f = bounds.inset(by: inset)
        return f.width >= 2 && f.height >= 2 ? f : nil
    }

    private func refreshTheme() {
        garden.P = Garden.buildPalette(traitCollection.userInterfaceStyle == .dark)
        setNeedsDisplay()
    }

    @objc private func calmChanged() {
        if garden.isCalmNow() {
            stop()
            garden.settleRestingScene()
            setNeedsDisplay()
        } else {
            wake()
        }
    }

    // ---------------------------------------------------------- interaction --

    @objc private func tapped(_ tap: UITapGestureRecognizer) {
        let p = tap.location(in: self)
        let pt = garden.screenToWorld(p.x, p.y)
        garden.handleTap(pt.x, pt.y)
        wake()
    }

    /// The L on the garden (Garden.drewL).
    @objc private func stroked() { AppLanguage.shared.asking = true }

    /// An iPad's pointer, as the desktop's mouse: the bird looks at it.
    @objc private func hovered(_ hover: UIHoverGestureRecognizer) {
        switch hover.state {
        case .began, .changed:
            if garden.isCalmNow() { return }
            let p = hover.location(in: self)
            let pt = garden.screenToWorld(p.x, p.y)
            garden.S.pointer = Pointer(active: true, x: pt.x, y: pt.y)
        default:
            garden.S.pointer.active = false
        }
    }

    /// Enter's chirp on the desktop (mascot.js, onKeyDown)
    func chirp() {
        if garden.isCalmNow() { return }
        garden.chirpAsked()
        garden.S.bird.introDone = true
        wake()
    }
}

/// One finger's path, from its touch to its lift, recognized where it is the
/// one wanted, and then no tap. The screen's scroll goes on beside it, and
/// doesn't end it: on a phone About scrolls, and an L begins as a scroll does.
private final class FingerPath: UIGestureRecognizer {
    var wanted: ([CGPoint]) -> Bool = { _ in false }
    private var path: [CGPoint] = []

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
        // two fingers draw nothing
        if numberOfTouches > 1 { state = .failed } else { add(touches) }
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent) { add(touches) }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent) {
        add(touches)
        state = wanted(path) ? .recognized : .failed
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent) {
        state = .failed
    }

    override func reset() { path = [] }

    override func canBePrevented(by other: UIGestureRecognizer) -> Bool { false }

    private func add(_ touches: Set<UITouch>) {
        if let t = touches.first { path.append(t.location(in: view)) }
    }
}

// ------------------------------------------------------------------ helpers --

private func clamp(_ v: Double, _ a: Double, _ b: Double) -> Double { min(b, max(a, v)) }
private func lerp(_ a: Double, _ b: Double, _ t: Double) -> Double { a + (b - a) * t }
private func smoothstep(_ t: Double) -> Double {
    let c = clamp(t, 0, 1)
    return c * c * (3 - 2 * c)
}
private func easeOutCubic(_ t: Double) -> Double { 1 - pow(1 - clamp(t, 0, 1), 3) }
private func easeInOutCubic(_ t: Double) -> Double {
    let c = clamp(t, 0, 1)
    return c < 0.5 ? 4 * c * c * c : 1 - pow(-2 * c + 2, 3) / 2
}
private func easeOutBack(_ t: Double) -> Double {
    let c = clamp(t, 0, 1)
    let c1 = 1.70158
    let c3 = c1 + 1
    return 1 + c3 * pow(c - 1, 3) + c1 * pow(c - 1, 2)
}

/// mascot.js's PRNG, mulberry32, to its bits: Math.imul's product is the
/// low 32 bits of UInt32's wrapping one, and >>> is UInt32's shift.
private struct Mulberry32 {
    var state: UInt32

    mutating func next() -> Double {
        state = state &+ 0x6d2b_79f5
        var t = (state ^ (state >> 15)) &* (1 | state)
        t = (t &+ ((t ^ (t >> 7)) &* (61 | t))) ^ t
        return Double(t ^ (t >> 14)) / 4_294_967_296
    }
}

// ----------------------------------------------------------- theme & colors --

/// A colour's bytes, as mascot.js's hex strings are mixed.
private struct RGB {
    var r: Int
    var g: Int
    var b: Int

    init(_ hex: UInt32) {
        r = Int((hex >> 16) & 0xFF)
        g = Int((hex >> 8) & 0xFF)
        b = Int(hex & 0xFF)
    }

    init(r: Int, g: Int, b: Int) {
        self.r = r
        self.g = g
        self.b = b
    }

    /// a token's value in the theme (UI/Tokens.swift)
    init(_ token: Color, dark: Bool) {
        let c = UIColor(token).resolvedColor(
            with: UITraitCollection(userInterfaceStyle: dark ? .dark : .light))
        var (r, g, b, a) = (CGFloat(0), CGFloat(0), CGFloat(0), CGFloat(0))
        c.getRed(&r, green: &g, blue: &b, alpha: &a)
        self.init(
            r: Int((r * 255).rounded()), g: Int((g * 255).rounded()), b: Int((b * 255).rounded()))
    }

    var cg: CGColor {
        CGColor(
            srgbRed: CGFloat(r) / 255, green: CGFloat(g) / 255, blue: CGFloat(b) / 255, alpha: 1)
    }
}

/// p of a and the rest of b, each byte rounded as Math.round rounds
private func mixHex(_ a: RGB, _ p: Double, _ b: RGB) -> RGB {
    func mix(_ x: Int, _ y: Int) -> Int {
        Int((Double(x) * p + Double(y) * (1 - p) + 0.5).rounded(.down))
    }
    return RGB(r: mix(a.r, b.r), g: mix(a.g, b.g), b: mix(a.b, b.b))
}

/// an opaque colour at alpha a
private func rgbaHex(_ c: CGColor, _ a: Double) -> CGColor { c.copy(alpha: a) ?? c }

private struct Palette {
    var isDark: Bool
    var surface: CGColor
    var ground: CGColor
    var sunk: CGColor
    var ink: CGColor
    var heroInk: CGColor
    var inkMuted: CGColor
    var plume: CGColor
    var plumePress: CGColor
    var beak: CGColor
    var hole: CGColor
    var birdBody: CGColor
    var birdWing: CGColor
    var houseWall: CGColor
    var housePost: CGColor
    var treeCanopy: CGColor
    var treeTrunk: CGColor
    var meadowWash: CGColor
    var hillLine: CGColor
    var cloudFill: CGColor
    var cloudStroke: CGColor
    var cloudFine: CGColor
    var sunFill: CGColor
    var sunRay: CGColor
    var petalMain: CGColor
    var petalSmall: CGColor
    var flowerCenter: CGColor
    var leafFill: CGColor
    var bugBody: CGColor
    var bugWing: CGColor
    var bubbleFill: CGColor
    var inkFine: CGColor
    var heroInkFine: CGColor
    var inkWood: CGColor
    var trail: CGColor
}

// ------------------------------------------------------------ world geometry --

/// The ground line, as mascot.js's groundY before a canvas larger than its
/// stage rolls it past the garden's left (Garden.groundY): the places set
/// before a scene exists, all at x >= 64, stand on this.
private func baseGroundY(_ x: Double) -> Double {
    212 + sin((x - 170) * 0.0085) * 3.0 + cos(x * 0.021) * 1.3
}

private struct Pt {
    var x: Double
    var y: Double
}

// The tree is drawn about x = 80 (TREE_X0); TREE.x and the points below are
// where it stands now, which placeTree() moves right in a narrow stage.
private let TREE_X0 = 80.0
private final class Tree {
    var x = TREE_X0
    var baseY = baseGroundY(TREE_X0)
    var branchTip = Pt(x: 133, y: 135)
    var perch = Pt(x: 117, y: 138)
}

// A roomy birdhouse in piquito.net/privacy's proportions, with clearance
// between the dark round hole and the perch peg under it
private enum HOUSE {
    static let x = 320.0
    static let baseY = baseGroundY(320)
    static let wallLeft = 285.0
    static let wallRight = 355.0
    static let wallTop = 100.0
    static let wallBottom = 178.0
    static let roofPeakY = 56.0
    static let eaveLeft = 270.0
    static let eaveRight = 370.0
    static let eaveY = 105.0
    static let holeX = 320.0
    static let holeY = 123.0
    static let holeR = 11.2
    static let perchY = 162.0
    static let perchLeft = 290.0
    static let perchRight = 324.0
}

private final class Flower {
    let x: Double
    let baseY: Double
    let height: Double
    let lean: Double
    let petals: Int
    let petalLen: Double
    let petalW: Double
    let centerR: Double
    let main: Bool
    var angle = 0.0
    var vel = 0.0
    let phase: Double

    init(
        x: Double, height: Double, lean: Double, petals: Int, petalLen: Double, petalW: Double,
        centerR: Double, main: Bool, phase: Double
    ) {
        self.x = x
        self.baseY = baseGroundY(x)
        self.height = height
        self.lean = lean
        self.petals = petals
        self.petalLen = petalLen
        self.petalW = petalW
        self.centerR = centerR
        self.main = main
        self.phase = phase
    }
}

/// The perches by name, in mascot.js's order (Object.entries(PERCHES)),
/// which availablePerches keeps and pick() draws from.
private enum PerchKey: CaseIterable {
    case perch, roof, branch, ground
}

private enum PerchKind {
    case house, roof, tree, ground
}

/// a perch: where the feet touch, and the way the bird faces there
private struct Perch {
    var x: Double
    var y: Double
    var facing: Double
    var kind: PerchKind
}

private struct Perches {
    var perch = Perch(x: 303, y: HOUSE.perchY - 0.5, facing: -1, kind: .house)
    var roof = Perch(x: HOUSE.x, y: HOUSE.roofPeakY + 0.5, facing: -1, kind: .roof)
    var branch: Perch
    var ground = Perch(x: 150, y: baseGroundY(150), facing: 1, kind: .ground)

    subscript(k: PerchKey) -> Perch {
        switch k {
        case .perch: perch
        case .roof: roof
        case .branch: branch
        case .ground: ground
        }
    }
}

// The spot beside the main daisy, a hop from the meadow's, where it pecks
private let PECK_SPOT = Pt(x: 172, y: baseGroundY(172))

private struct Tuft {
    var x: Double
    var scale: Double
    var blades: Int
    var phase: Double
}

private let GRASS_TUFTS = [
    Tuft(x: 64, scale: 0.9, blades: 3, phase: 0.1),
    Tuft(x: 96, scale: 0.8, blades: 2, phase: 1.2),
    Tuft(x: 130, scale: 0.72, blades: 2, phase: 2.3),
    Tuft(x: 185, scale: 0.82, blades: 3, phase: 0.7),
    Tuft(x: 236, scale: 0.75, blades: 2, phase: 1.8),
    Tuft(x: 303, scale: 0.88, blades: 3, phase: 2.9),
    Tuft(x: 337, scale: 0.82, blades: 2, phase: 0.5),
    // past the garden, for a wide stage
    Tuft(x: -72, scale: 0.78, blades: 2, phase: 0.8),
    Tuft(x: -18, scale: 0.85, blades: 3, phase: 1.4),
    Tuft(x: 24, scale: 0.7, blades: 2, phase: 2.6),
    Tuft(x: 392, scale: 0.85, blades: 3, phase: 0.9),
    Tuft(x: 448, scale: 0.75, blades: 2, phase: 2.0),
    Tuft(x: 512, scale: 0.8, blades: 2, phase: 1.1),
]

private struct Star {
    var x: Double
    var y: Double
    var r: Double
    var phase: Double
    var speed: Double
    var sparkle: Bool
}

private let STARS = [
    Star(x: 148, y: 34, r: 4.0, phase: 0.3, speed: 1.2, sparkle: true),
    Star(x: 244, y: 27, r: 3.4, phase: 1.8, speed: 1.5, sparkle: true),
    Star(x: 268, y: 54, r: 1.4, phase: 3.1, speed: 1.1, sparkle: false),
    Star(x: 46, y: 36, r: 3.3, phase: 4.5, speed: 1.3, sparkle: true),
    Star(x: 386, y: 38, r: 3.1, phase: 2.4, speed: 1.2, sparkle: true),
    Star(x: 112, y: 21, r: 1.3, phase: 5.2, speed: 1.7, sparkle: false),
    Star(x: -24, y: 42, r: 3.0, phase: 1.1, speed: 1.4, sparkle: true),
    Star(x: -82, y: 28, r: 1.4, phase: 3.8, speed: 1.3, sparkle: false),
    Star(x: 454, y: 32, r: 3.2, phase: 2.9, speed: 1.5, sparkle: true),
    Star(x: 506, y: 52, r: 1.3, phase: 0.9, speed: 1.2, sparkle: false),
]

// -------------------------------------------------------------- scene state --

private let BIRD_SCALE = 0.79

private struct Camera {
    var scale = 1.0
    var ox = 0.0
    var oy = 0.0
    var visLeft = 0.0
    var visRight = 420.0
    var visTop = 0.0
    var visBottom = 250.0
    /// the stage's part of the world, all of it unless the canvas is larger
    var actLeft = 0.0
    var actRight = 420.0
    var wide = false
    var skyLift = 0.0
}

private final class Cloud {
    var x: Double
    let y: Double
    let scale: Double
    let speed: Double
    let variant: Int

    init(x: Double, y: Double, scale: Double, speed: Double, variant: Int) {
        self.x = x
        self.y = y
        self.scale = scale
        self.speed = speed
        self.variant = variant
    }
}

private final class Leaf {
    var x: Double
    var y: Double
    var vx: Double
    var vy: Double
    var rot: Double
    let swayPhase: Double
    let swayAmp: Double
    let size: Double
    var age = 0.0
    let dur: Double

    init(
        x: Double, y: Double, vx: Double, vy: Double, rot: Double, swayPhase: Double,
        swayAmp: Double, size: Double, dur: Double
    ) {
        self.x = x
        self.y = y
        self.vx = vx
        self.vy = vy
        self.rot = rot
        self.swayPhase = swayPhase
        self.swayAmp = swayAmp
        self.size = size
        self.dur = dur
    }
}

private final class Pollen {
    var x: Double
    var y: Double
    let vx: Double
    var vy: Double
    let r: Double
    var age = 0.0
    let dur: Double

    init(x: Double, y: Double, vx: Double, vy: Double, r: Double, dur: Double) {
        self.x = x
        self.y = y
        self.vx = vx
        self.vy = vy
        self.r = r
        self.dur = dur
    }
}

private final class Ripple {
    let x: Double
    let y: Double
    var age = 0.0
    let dur = 0.65

    init(x: Double, y: Double) {
        self.x = x
        self.y = y
    }
}

private final class PeckTick {
    let x: Double
    let y: Double
    var age = 0.0

    init(x: Double, y: Double) {
        self.x = x
        self.y = y
    }
}

private struct ChirpBubble {
    var x: Double
    var y: Double
    var dir: Double
    var age: Double
    var dur: Double
    var seed: Double
}

private struct TrailPoint {
    var x: Double
    var y: Double
    var born: Double
}

/// One flight's trail: a class, as mascot.js's array is an object, so that
/// the flight under way and S.trails hold the same one.
private final class Stroke {
    var points: [TrailPoint] = []
}

private struct Pointer {
    var active: Bool
    var x: Double
    var y: Double
}

/// mascot.js's bird.state: peekEnter is its "peek_enter", and so on
private enum BirdState {
    case idle, crouch, fly, hop, chirp, peck, peekEnter, peekIn, peekOut, peekExit
}

/// what the bird did last, chose to do next, or does after a flight or a hop
private enum Action {
    case none, fly, chirp, hop, peek, peck, bug
}

private final class Flight {
    let destKey: PerchKey
    let p0: Pt
    let p1: Pt
    let p2: Pt
    let p3: Pt
    let dur: Double
    let loop: Bool
    let loopStart = 0.2
    let loopEnd = 0.72
    let loopR: Double
    let loopDir: Double
    var prevX: Double
    var prevY: Double
    var trailReady = false
    let stroke: Stroke

    init(
        destKey: PerchKey, p0: Pt, p1: Pt, p2: Pt, p3: Pt, dur: Double, loop: Bool, loopR: Double,
        loopDir: Double, stroke: Stroke
    ) {
        self.destKey = destKey
        self.p0 = p0
        self.p1 = p1
        self.p2 = p2
        self.p3 = p3
        self.dur = dur
        self.loop = loop
        self.loopR = loopR
        self.loopDir = loopDir
        self.prevX = p0.x
        self.prevY = p0.y
        self.stroke = stroke
    }
}

private struct Hop {
    var sx: Double
    var sy: Double
    var ex: Double
    var ey: Double
    var height: Double
    var facing: Double
    var onDone: Action?
}

/// The bug: a bee by day, a firefly by night.
private final class Bug {
    var x = 212.0
    var y = 156.0
    var vx = 14.0
    var vy = -6.0
    var targetX = 204.0
    var targetY = 164.0
    var holdTimer = 1.2
    var scaredTimer = 0.0
    var wingPhase = 0.0
    var glowPhase: Double
    var history: [TrailPoint] = []

    init(glowPhase: Double) { self.glowPhase = glowPhase }
}

/// Piquito: it starts on the meadow beside the daisy, then loops up to the
/// birdhouse.
private final class Bird {
    var perch = PerchKey.ground
    var x: Double
    var y: Double
    var facing = 1.0
    var pitch = 0.0
    var squashX = 1.0
    var squashY = 1.0
    var hopY = 0.0
    var wingFlap = 0.0
    var wingFlutter = 0.0
    var beakOpen = 0.0
    var headTilt = 0.0
    var targetHeadTilt = 0.0
    var gazeX = 0.0
    var gazeY = 0.0
    var tailWag = 0.0
    var blinkTimer: Double
    var blinkDur = 0.0
    var doubleBlink = false

    var state = BirdState.idle
    var stateAge = 0.0
    var stateDur = 0.75
    var nextActionTimer = 0.75
    var actionsDone = 0
    var lastAction = Action.none
    var introDone = false
    var queuedAction: Action?

    var flight: Flight?
    var hop: Hop?
    var peckCount = 0
    var peckTotal = 3
    var peckHitDone = false
    var peckTicks: [PeckTick] = []
    var peekLook = -1.0
    var peekTargetLook = -1.0
    var peekChirpDone = false
    var peekDepth = 0.0

    init(x: Double, y: Double, blinkTimer: Double) {
        self.x = x
        self.y = y
        self.blinkTimer = blinkTimer
    }
}

private final class SceneState {
    var t = 0.0
    var cam = Camera()
    /// the stage's box within the canvas, in points (GardenStage.stageFrame)
    var frame: CGRect?

    // the breeze, and the plants' springs
    var breeze = 0.0
    var breezeTimer: Double
    var breezeActive = 0.0
    var breezeDur = 2.6
    var treeSway = 0.0
    var treeVel = 0.0
    var houseWiggle = 0.0
    var houseVel = 0.0
    var sunPulse = 0.0

    // drifting clouds, the third for a wide stage
    var clouds = [
        Cloud(x: 252, y: 49, scale: 0.92, speed: 4.2, variant: 0),
        Cloud(x: 48, y: 34, scale: 0.7, speed: 2.9, variant: 1),
        Cloud(x: 432, y: 42, scale: 0.78, speed: 3.4, variant: 1),
    ]

    // particles and passing marks
    var leaves: [Leaf] = []
    var pollen: [Pollen] = []
    var ripples: [Ripple] = []
    var chirpBubble: ChirpBubble?

    // the flights' trails, each its own stroke
    var trails: [Stroke] = []
    var staticTrail = true

    var pointer = Pointer(active: false, x: 210, y: 120)

    let bug: Bug
    let bird: Bird

    init(breezeTimer: Double, bug: Bug, bird: Bird) {
        self.breezeTimer = breezeTimer
        self.bug = bug
        self.bird = bird
    }
}

// -------------------------------------------------------------------- scene --

/// The garden: drawMascot's closure, its state (S) and palette (P), and its
/// functions in mascot.js's order. One for the run, as the desktop keeps one
/// for the page: About opened again finds the bird at home, and its opening
/// flight is once a run.
@MainActor
final class Garden {
    static let shared = Garden(seed: debug.seed)

    #if DEBUG
        /// With -show about (Root.debugArguments): -seed N the random
        /// numbers' seed, as mascot.js's options.seed; -still SECONDS the
        /// scene stepped that long from it, a 60th of a second at a time,
        /// and held, as mascot.js's step(SECONDS) after a first draw, to set
        /// beside the desktop's at the same seed and stage size (the size
        /// it prints, in points, as the desktop's in CSS pixels); -calm
        /// Reduce Motion's still frame whatever the setting, as
        /// options.reducedMotion.
        static let debug: (seed: UInt32?, still: Double?, calm: Bool) = {
            let args = CommandLine.arguments
            func value(_ flag: String) -> String? {
                guard let i = args.firstIndex(of: flag), i + 1 < args.count else { return nil }
                return args[i + 1]
            }
            return (
                value("-seed").flatMap { UInt32($0) }, value("-still").flatMap { Double($0) },
                args.contains("-calm")
            )
        }()
    #else
        static let debug: (seed: UInt32?, still: Double?, calm: Bool) = (nil, nil, false)
    #endif

    /// the view it is drawn in while it is shown
    weak var stage: GardenStage?
    /// held at a -still frame, with nothing moving
    var held: Bool { Garden.debug.still != nil }

    private var rng: Mulberry32
    private func rand() -> Double { rng.next() }
    private func randRange(_ a: Double, _ b: Double) -> Double { a + (b - a) * rand() }
    private func pick<T>(_ arr: [T]) -> T { arr[Int((rand() * Double(arr.count)).rounded(.down))] }

    fileprivate var P = Garden.buildPalette(false)
    fileprivate let S: SceneState
    private let TREE = Tree()
    private var PERCHES: Perches
    private let FLOWERS = [
        // it reaches the bird's beak, for its pecks
        Flower(
            x: 196, height: 34, lean: -4, petals: 6, petalLen: 7.4, petalW: 4.4, centerR: 4.1,
            main: true, phase: 0.4),
        Flower(
            x: 222, height: 22, lean: 3.5, petals: 5, petalLen: 5.3, petalW: 3.3, centerR: 3.0,
            main: false, phase: 1.9),
    ]
    /// the context of the frame being drawn
    private var ctx: Ctx!

    init(seed: UInt32?) {
        var rng = Mulberry32(state: seed ?? UInt32.random(in: 0...UInt32.max))
        func randRange(_ a: Double, _ b: Double) -> Double { a + (b - a) * rng.next() }
        // drawn in the order mascot.js's S literal draws them
        let breezeTimer = randRange(11, 18)
        let bug = Bug(glowPhase: randRange(0, .pi * 2))
        let bird = Bird(x: 150, y: baseGroundY(150), blinkTimer: randRange(2.0, 4.2))
        self.rng = rng
        S = SceneState(breezeTimer: breezeTimer, bug: bug, bird: bird)
        PERCHES = Perches(branch: Perch(x: 117, y: 138, facing: 1, kind: .tree))
    }

    // ------------------------------------------------------- theme & colors --

    /// The tokens' colours come from UI/Tokens.swift (written from
    /// design/tokens.json), where mascot.js copies them as hex; each is its
    /// value there, light and dark. The rest are the scene's own.
    fileprivate static func buildPalette(_ isDark: Bool) -> Palette {
        let surface = RGB(Pk.surface, dark: isDark)
        let ground = RGB(Pk.ground, dark: isDark)
        let sunk = RGB(Pk.sunk, dark: isDark)
        let inkToken = RGB(Pk.ink, dark: isDark)
        let inkMuted = RGB(Pk.inkMuted, dark: isDark)
        let wave = RGB(Pk.wave, dark: isDark)
        let plume = RGB(Pk.plume, dark: isDark)
        let plumePress = RGB(Pk.plumePress, dark: isDark)
        let beak = RGB(Pk.beak, dark: isDark)
        // The birdhouse's hole: --term in light. In dark, darker than --term
        // (#141e33), which is lighter than the dark --surface and would read
        // as a lid, not an opening.
        let hole = isDark ? RGB(0x080e1a) : RGB(Pk.term, dark: false)
        let leaf = RGB(Pk.speaker7, dark: isDark)
        // the sun's and the moon's warm gold
        let gold = isDark ? RGB(0xf3d47c) : RGB(0xe6b434)
        let rose = RGB(Pk.speaker8, dark: isDark)

        // In dark, outlines soften from --ink to a cool slate mixed from
        // --ink-muted and --wave for the garden, and a brighter tier from
        // --ink and --plume for what the eye follows (the bird, the bubble,
        // the moon and stars); light keeps --ink throughout.
        let ink = isDark ? mixHex(wave, 0.22, inkMuted) : inkToken
        let heroInk = isDark ? mixHex(plume, 0.14, mixHex(inkToken, 0.62, inkMuted)) : inkToken

        // piquito.net's colour-mix recipes on --surface
        return Palette(
            isDark: isDark,
            surface: surface.cg,
            ground: ground.cg,
            sunk: sunk.cg,
            ink: ink.cg,
            heroInk: heroInk.cg,
            inkMuted: inkMuted.cg,
            plume: plume.cg,
            plumePress: plumePress.cg,
            beak: beak.cg,
            hole: hole.cg,
            birdBody: mixHex(plume, 0.38, surface).cg,
            birdWing: mixHex(plume, 0.12, surface).cg,
            houseWall: mixHex(beak, 0.1, surface).cg,
            housePost: mixHex(beak, 0.14, surface).cg,
            treeCanopy: mixHex(leaf, isDark ? 0.22 : 0.19, surface).cg,
            treeTrunk: mixHex(beak, isDark ? 0.15 : 0.13, surface).cg,
            meadowWash: mixHex(leaf, 0.06, surface).cg,
            hillLine: rgbaHex(inkMuted.cg, isDark ? 0.22 : 0.2),
            cloudFill: isDark ? mixHex(inkToken, 0.08, surface).cg : ground.cg,
            cloudStroke: rgbaHex(ink.cg, isDark ? 0.54 : 0.62),
            cloudFine: rgbaHex(ink.cg, isDark ? 0.28 : 0.32),
            sunFill: mixHex(gold, isDark ? 0.28 : 0.32, surface).cg,
            sunRay: isDark ? rgbaHex(heroInk.cg, 0.55) : rgbaHex(beak.cg, 0.68),
            petalMain: isDark ? mixHex(inkToken, 0.18, surface).cg : ground.cg,
            petalSmall: mixHex(rose, isDark ? 0.28 : 0.22, surface).cg,
            flowerCenter: mixHex(beak, isDark ? 0.78 : 0.72, gold).cg,
            leafFill: mixHex(leaf, isDark ? 0.26 : 0.22, surface).cg,
            bugBody: isDark ? mixHex(inkToken, 0.24, surface).cg : mixHex(gold, 0.62, surface).cg,
            bugWing: isDark ? rgbaHex(inkToken.cg, 0.24) : rgbaHex(ground.cg, 0.88),
            bubbleFill: isDark ? mixHex(inkToken, 0.07, surface).cg : ground.cg,
            inkFine: rgbaHex(ink.cg, 0.5),
            heroInkFine: rgbaHex(heroInk.cg, 0.52),
            inkWood: rgbaHex(ink.cg, 0.26),
            trail: rgbaHex(inkMuted.cg, 0.58))
    }

    func isCalmNow() -> Bool { Garden.debug.calm || UIAccessibility.isReduceMotionEnabled }

    // -------------------------------------------------- Bezier flight paths --

    private func sampleFlightPath(_ f: Flight, _ u: Double) -> Pt {
        let t = clamp(u, 0, 1)
        let mt = 1 - t
        let w0 = mt * mt * mt
        let w1 = 3 * mt * mt * t
        let w2 = 3 * mt * t * t
        let w3 = t * t * t
        var x = w0 * f.p0.x + w1 * f.p1.x + w2 * f.p2.x + w3 * f.p3.x
        var y = w0 * f.p0.y + w1 * f.p1.y + w2 * f.p2.y + w3 * f.p3.y

        if f.loop {
            // The loop-de-loop: +sin(theta) moves forward on the way in and
            // out and curls back across the top, so that the path crosses
            // itself, as piquito.net's flight does.
            let lu = (t - f.loopStart) / (f.loopEnd - f.loopStart)
            if lu > 0 && lu < 1 {
                let env = sin(Double.pi * lu)
                let theta = lu * .pi * 2
                let r = f.loopR * pow(env, 0.78)
                x += sin(theta) * r * f.loopDir * 1.15
                y += (cos(theta) - 1) * r * 0.96
            }
        }
        return Pt(x: x, y: y)
    }

    private func startFlightTo(_ destKey: PerchKey, forceLoop: Bool? = nil, fromLeft: Bool = false)
    {
        let b = S.bird
        let dest = PERCHES[destKey]

        let startX = fromLeft ? max(S.cam.actLeft + 18, 22) : b.x
        let startY = fromLeft ? 158 : b.y - 12
        let endX = dest.x
        let endY = dest.y - 11
        let dx = endX - startX
        let dist = hypot(dx, endY - startY)

        let doLoop = forceLoop ?? (dist > 95 && (fromLeft || rand() < 0.52))

        let midX = (startX + endX) * 0.5
        // the arc and its loop keep below the sun (at y 44)
        let sunClearY = 112 - S.cam.skyLift * 0.28
        let baseArcY =
            doLoop
            ? clamp(min(startY, endY) - 6, sunClearY + 18, 156)
            : clamp(min(startY, endY) - clamp(36 + dist * 0.14, 40, 72), sunClearY - 10, 146)

        let p0 = Pt(x: startX, y: startY)
        let p3 = Pt(x: endX, y: endY)
        let p1 = Pt(x: lerp(startX, midX, 0.7), y: baseArcY + (doLoop ? 12 : 0))
        let p2 = Pt(x: lerp(midX, endX, 0.34), y: baseArcY - (doLoop ? 2 : 6))

        let dur = clamp(dist / 122 + (doLoop ? 0.72 : 0.25), fromLeft ? 1.95 : 1.15, 2.45)

        // the flight's own trail
        let stroke = Stroke()
        b.flight = Flight(
            destKey: destKey, p0: p0, p1: p1, p2: p2, p3: p3, dur: dur, loop: doLoop,
            loopR: clamp(dist * 0.19, 25, 32), loopDir: dx >= 0 ? 1 : -1, stroke: stroke)

        S.staticTrail = false
        b.facing = dx >= 0 ? 1 : -1
        b.peekDepth = 0

        S.trails.append(stroke)
        if S.trails.count > 3 { S.trails.removeFirst() }

        if fromLeft {
            b.state = .fly
            b.stateAge = 0
            b.x = startX
            b.y = startY
            stroke.points.append(TrailPoint(x: startX - 18, y: startY + 8, born: S.t))
        } else {
            b.state = .crouch
            b.stateAge = 0
            b.stateDur = 0.2
        }
    }

    /// true if it chirped: in the air, or on its way through the door, it can't
    @discardableResult
    private func triggerChirp() -> Bool {
        let b = S.bird
        if b.state == .fly || b.state == .peekEnter || b.state == .peekExit {
            return false
        }
        if b.state == .peekIn || b.state == .peekOut {
            S.chirpBubble = ChirpBubble(
                x: HOUSE.holeX - 30, y: HOUSE.holeY - 16, dir: -1, age: 0, dur: 1.55,
                seed: rand() * 10)
            b.beakOpen = 1
            S.houseVel += 2.2
            return true
        }
        b.state = .chirp
        b.stateAge = 0
        b.stateDur = 1.45
        b.lastAction = .chirp
        S.chirpBubble = ChirpBubble(
            x: b.x + b.facing * 31, y: b.y - 38, dir: b.facing, age: 0, dur: 1.55,
            seed: rand() * 10)
        return true
    }

    /// A chirp someone asked for, by a tap: heard. The bird's own are silent.
    fileprivate func chirpAsked() {
        if triggerChirp() { Chirp.shared.sing() }
    }

    private func triggerHop(
        _ targetX: Double, _ targetY: Double, _ newFacing: Double?, height: Double = 14,
        dur: Double = 0.36, onDone: Action? = nil
    ) {
        let b = S.bird
        b.state = .hop
        b.stateAge = 0
        b.stateDur = dur
        b.hop = Hop(
            sx: b.x, sy: b.y, ex: targetX, ey: targetY, height: height,
            facing: newFacing ?? b.facing, onDone: onDone)
        b.facing = newFacing ?? b.facing
    }

    private func beginPeckStrokes() {
        let b = S.bird
        b.facing = 1
        b.x = PECK_SPOT.x
        b.y = PECK_SPOT.y
        b.state = .peck
        b.stateAge = 0
        b.peckCount = 0
        b.peckTotal = 2 + Int((rand() * 2).rounded(.down))
        b.peckHitDone = false
        b.lastAction = .peck
    }

    private func startPeckFlower() {
        let b = S.bird
        if b.perch != .ground {
            startFlightTo(.ground, forceLoop: rand() < 0.4)
            b.queuedAction = .peck
            return
        }
        b.lastAction = .peck
        if abs(b.x - PECK_SPOT.x) > 4 {
            // a hop from the meadow's resting spot up to the daisy
            triggerHop(PECK_SPOT.x, PECK_SPOT.y, 1, height: 11, dur: 0.3, onDone: .peck)
        } else {
            beginPeckStrokes()
        }
    }

    private func startPeekHouse() {
        let b = S.bird
        if b.perch != .perch {
            startFlightTo(.perch, forceLoop: rand() < 0.45)
            b.queuedAction = .peek
            return
        }
        b.facing = 1
        b.state = .peekEnter
        b.stateAge = 0
        b.stateDur = 0.4
        b.peekDepth = 0
        b.peekChirpDone = false
        b.lastAction = .peek
    }

    private func spawnLeaves(_ count: Int, _ originX: Double, _ originY: Double) {
        for _ in 0..<count {
            // Swift takes arguments left to right, as the literal's
            // properties are taken: the draws are mascot.js's
            S.leaves.append(
                Leaf(
                    x: originX + randRange(-24, 20), y: originY + randRange(-14, 10),
                    vx: randRange(-6, 12), vy: randRange(12, 20), rot: randRange(-0.8, 0.8),
                    swayPhase: randRange(0, .pi * 2), swayAmp: randRange(12, 22),
                    size: randRange(4.4, 6.2), dur: randRange(2.8, 4.4)))
        }
    }

    private func spawnPollen(_ x: Double, _ y: Double, _ count: Int) {
        for _ in 0..<count {
            let a = randRange(-Double.pi * 0.9, -Double.pi * 0.1)
            let sp = randRange(11, 26)
            S.pollen.append(
                Pollen(
                    x: x + randRange(-3, 3), y: y + randRange(-3, 3), vx: cos(a) * sp,
                    vy: sin(a) * sp - 4, r: randRange(1.2, 1.9), dur: randRange(0.9, 1.5)))
        }
    }

    private func spawnRipple(_ x: Double, _ y: Double) {
        S.ripples.append(Ripple(x: x, y: y))
    }

    private func triggerBreeze() {
        S.breezeActive = 0.001
        S.breezeDur = randRange(2.2, 3.2)
        S.treeVel += 0.36
        for fl in FLOWERS { fl.vel += randRange(0.7, 1.15) }
        if rand() < 0.7 { spawnLeaves(1 + Int((rand() * 2).rounded(.down)), TREE.x + 12, 92) }
    }

    private func spookBug(_ fromX: Double, _ fromY: Double) {
        let bug = S.bug
        let ang = atan2(bug.y - fromY, bug.x - fromX) + randRange(-0.6, 0.6)
        bug.vx = cos(ang) * 95
        bug.vy = sin(ang) * 75 - 25
        bug.scaredTimer = 1.4
        bug.holdTimer = 0
        bug.targetX = clamp(bug.x + cos(ang) * 110, S.cam.actLeft + 44, S.cam.actRight - 44)
        bug.targetY = clamp(bug.y + sin(ang) * 65 - 20, S.cam.visTop + 34, 162)
    }

    // ---------------------------------------------------- autonomous director --

    // Lively for the first two or three turns after About opens, then calm
    // and unhurried while it stays open.
    private func nextIdleDelay() -> Double {
        let n = S.bird.actionsDone
        if n <= 2 { return randRange(3.8, 5.6) }
        if n == 3 { return randRange(6.5, 9.5) }
        return randRange(9.5, 16.5)
    }

    private func availablePerches() -> [PerchKey] {
        var keys: [PerchKey] = []
        for k in PerchKey.allCases {
            let p = PERCHES[k]
            if p.x >= S.cam.actLeft + 26 && p.x <= S.cam.actRight - 26 {
                keys.append(k)
            }
        }
        return keys.isEmpty ? [.perch, .ground] : keys
    }

    private func chooseNextAction() {
        let b = S.bird
        b.actionsDone += 1

        // The opening: right after About opens, the bird takes off from the
        // meadow and loops home to the birdhouse.
        if !b.introDone {
            b.introDone = true
            b.lastAction = .fly
            startFlightTo(.perch, forceLoop: true)
            return
        }

        let perches = availablePerches()
        let otherPerches = perches.filter { $0 != b.perch }
        let bugDist = hypot(S.bug.x - b.x, S.bug.y - (b.y - 16))

        // a bug that buzzes right up to the bird is shooed
        if bugDist < 58 && b.lastAction != .bug {
            b.lastAction = .bug
            b.facing = S.bug.x >= b.x ? 1 : -1
            triggerHop(b.x, b.y, b.facing)
            spookBug(b.x, b.y - 18)
            return
        }

        var actions: [Action] = []
        if !otherPerches.isEmpty { actions += [.fly, .fly, .fly] }
        actions += [.chirp, .hop]
        if b.perch == .perch {
            actions += [.peek, .peek]
        } else if rand() < 0.35 {
            actions.append(.peek)
        }
        if b.perch == .ground {
            actions += [.peck, .peck, .peck]
        } else if perches.contains(.ground) && rand() < 0.45 {
            actions.append(.peck)
        }

        let filtered = actions.filter { $0 != b.lastAction || $0 == .fly }
        let chosen = pick(filtered.isEmpty ? actions : filtered)

        switch chosen {
        case .fly:
            b.lastAction = .fly
            startFlightTo(pick(otherPerches))
        case .peek:
            startPeekHouse()
        case .peck:
            startPeckFlower()
        case .chirp:
            triggerChirp()
        case .hop:
            b.lastAction = .hop
            let base = PERCHES[b.perch]
            let flip = rand() < 0.6 ? -b.facing : b.facing
            var tx = b.x
            var ty = b.y
            if b.perch == .ground {
                // parked back from the daisy while it idles on the meadow
                tx = clamp(base.x + randRange(-12, 6), 136, 156)
                ty = groundY(tx)
            } else if b.perch == .branch {
                tx = clamp(base.x + randRange(-6, 7), base.x - 9, base.x + 9)
                ty = base.y + (tx - base.x) * -0.1
            } else if b.perch == .perch {
                tx = clamp(base.x + randRange(-5, 9), HOUSE.perchLeft + 6, HOUSE.perchRight - 6)
                ty = HOUSE.perchY - 0.5
            }
            triggerHop(tx, ty, flip)
        case .none, .bug:
            break
        }
    }

    // ------------------------------------------------------------ simulation --

    fileprivate func update(_ dt: Double) {
        S.t += dt
        let b = S.bird

        // 1. The breeze, and the plants' springs
        S.breezeTimer -= dt
        if S.breezeTimer <= 0 {
            triggerBreeze()
            S.breezeTimer = randRange(12, 20)
        }
        if S.breezeActive > 0 {
            S.breezeActive += dt
            if S.breezeActive >= S.breezeDur {
                S.breezeActive = 0
                S.breeze = 0
            } else {
                S.breeze = sin(Double.pi * (S.breezeActive / S.breezeDur))
            }
        }

        let treeTarget = S.breeze * 0.045 + sin(S.t * 0.75) * 0.006
        S.treeVel += ((treeTarget - S.treeSway) * 28 - S.treeVel * 4.5) * dt
        S.treeSway += S.treeVel * dt

        S.houseVel += ((0 - S.houseWiggle) * 75 - S.houseVel * 7.5) * dt
        S.houseWiggle += S.houseVel * dt

        for fl in FLOWERS {
            let target = S.breeze * 0.13 + sin(S.t * 1.15 + fl.phase) * 0.025
            fl.vel += ((target - fl.angle) * 34 - fl.vel * 4.2) * dt
            fl.angle += fl.vel * dt
        }

        if S.sunPulse > 0 { S.sunPulse = max(0, S.sunPulse - dt * 1.4) }

        // 2. Drifting clouds
        let wrapMargin = 84.0
        let spanLeft = S.cam.actLeft - wrapMargin
        let spanRight = S.cam.actRight + wrapMargin
        for c in S.clouds {
            c.x += (c.speed + S.breeze * 7) * dt
            if c.x > spanRight { c.x = spanLeft }
        }

        // 3. The bug, steered with a buzz
        let bug = S.bug
        bug.wingPhase += dt * (bug.scaredTimer > 0 ? 78 : 48)
        bug.glowPhase += dt * 2.4
        if bug.scaredTimer > 0 { bug.scaredTimer = max(0, bug.scaredTimer - dt) }

        let dxBug = bug.targetX - bug.x
        let dyBug = bug.targetY - bug.y
        let dBug = hypot(dxBug, dyBug)

        if dBug < 10 {
            bug.holdTimer -= dt
            if bug.holdTimer <= 0 {
                let r = rand()
                let left = S.cam.actLeft + 36
                let right = S.cam.actRight - 36
                let top = S.cam.visTop + 34
                if r < 0.36 {
                    let fl = FLOWERS[rand() < 0.7 ? 0 : 1]
                    bug.targetX = fl.x + fl.lean + randRange(-8, 8)
                    bug.targetY = fl.baseY - fl.height - randRange(9, 18)
                    bug.holdTimer = randRange(2.2, 4.6)
                } else if r < 0.58 && b.state == .idle {
                    bug.targetX = clamp(b.x + b.facing * randRange(24, 46), left, right)
                    bug.targetY = clamp(b.y - randRange(14, 32), top, 182)
                    bug.holdTimer = randRange(1.6, 3.0)
                } else if r < 0.78 && TREE.branchTip.x > left {
                    bug.targetX = TREE.branchTip.x + randRange(-14, 18)
                    bug.targetY = TREE.branchTip.y + randRange(-26, 12)
                    bug.holdTimer = randRange(1.8, 3.4)
                } else {
                    bug.targetX = randRange(max(left, 110), min(right, 340))
                    bug.targetY = randRange(max(top, 58), 165)
                    bug.holdTimer = randRange(0.9, 1.9)
                }
            }
        }

        let steer = bug.scaredTimer > 0 ? 5.2 : 2.1
        let wobbleX = sin(S.t * 3.8) * 12 + cos(S.t * 1.9) * 8
        let wobbleY = cos(S.t * 4.6) * 10 + sin(S.t * 2.5) * 6
        bug.vx += (dxBug * steer + wobbleX - bug.vx) * min(1, dt * 3.2)
        bug.vy += (dyBug * steer + wobbleY - bug.vy) * min(1, dt * 3.2)
        let maxSp = bug.scaredTimer > 0 ? 115.0 : 34.0
        let sp = hypot(bug.vx, bug.vy)
        if sp > maxSp {
            bug.vx = (bug.vx / sp) * maxSp
            bug.vy = (bug.vy / sp) * maxSp
        }
        bug.x += bug.vx * dt
        bug.y += bug.vy * dt

        for fl in FLOWERS {
            let fx = fl.x + fl.lean
            let fy = fl.baseY - fl.height
            if hypot(bug.x - fx, bug.y - fy) < 15 {
                fl.vel += sin(S.t * 9) * 0.4 * dt
            }
        }

        // a dot of its path each 7.5 units it moves
        let sinceLast = bug.history.last.map { hypot(bug.x - $0.x, bug.y - $0.y) } ?? .infinity
        if sinceLast > 7.5 {
            bug.history.append(TrailPoint(x: bug.x, y: bug.y, born: S.t))
            if bug.history.count > 9 { bug.history.removeFirst() }
        }
        bug.history = bug.history.filter { S.t - $0.born < 0.85 }

        // 4. The bird's blinks, squash and stretch, and gaze
        b.blinkTimer -= dt
        if b.blinkDur > 0 {
            b.blinkDur = max(0, b.blinkDur - dt)
        } else if b.blinkTimer <= 0 {
            b.blinkDur = 0.115
            if b.doubleBlink {
                b.doubleBlink = false
                b.blinkTimer = randRange(2.8, 5.6)
            } else if rand() < 0.22 {
                b.doubleBlink = true
                b.blinkTimer = 0.23
            } else {
                b.blinkTimer = randRange(2.6, 5.4)
            }
        }

        let sqK = 1 - exp(-dt * 14)
        b.squashX += (1 - b.squashX) * sqK
        b.squashY += (1 - b.squashY) * sqK
        b.wingFlutter = max(0, b.wingFlutter - dt * 3.5)
        b.beakOpen = max(0, b.beakOpen - dt * 5.2)

        var lookTarget: Pt?
        if b.state == .idle {
            let bd = hypot(bug.x - b.x, bug.y - (b.y - 16))
            if S.pointer.active {
                lookTarget = Pt(x: S.pointer.x, y: S.pointer.y)
            } else if bd < 115 {
                lookTarget = Pt(x: bug.x, y: bug.y)
            }
        }
        if let lookTarget {
            let lx = (lookTarget.x - b.x) * b.facing
            let ly = lookTarget.y - (b.y - 18)
            let ang = clamp(atan2(ly, max(18, abs(lx))), -0.42, 0.32)
            b.targetHeadTilt = ang * 0.38
            b.gazeX +=
                (clamp((lookTarget.x - b.x) / 90, -1, 1) * b.facing - b.gazeX) * min(1, dt * 8)
            b.gazeY += (clamp(ly / 90, -1, 1) - b.gazeY) * min(1, dt * 8)
        } else {
            b.targetHeadTilt = sin(S.t * 0.6) * 0.04
            b.gazeX *= exp(-dt * 6)
            b.gazeY *= exp(-dt * 6)
        }
        b.headTilt += (b.targetHeadTilt - b.headTilt) * min(1, dt * 9)

        // 5. The bird's state machine
        b.stateAge += dt

        switch b.state {
        case .idle:
            b.hopY = 0
            b.pitch += (0 - b.pitch) * min(1, dt * 10)
            b.tailWag = sin(S.t * 1.6) * 0.04
            b.nextActionTimer -= dt
            if b.nextActionTimer <= 0 {
                chooseNextAction()
                b.nextActionTimer = nextIdleDelay()
            }
        case .crouch:
            let u = clamp(b.stateAge / b.stateDur, 0, 1)
            b.squashX = lerp(1, 1.13, u)
            b.squashY = lerp(1, 0.85, u)
            b.pitch = lerp(0, 0.14, u)
            if b.stateAge >= b.stateDur {
                b.state = .fly
                b.stateAge = 0
                b.squashX = 0.92
                b.squashY = 1.1
                if b.perch == .branch { S.treeVel -= 0.42 }
                if b.perch == .perch || b.perch == .roof { S.houseVel += b.facing * 1.4 }
            }
        case .fly:
            guard let f = b.flight else { break }
            let u = clamp(b.stateAge / f.dur, 0, 1)
            let e = u < 0.82 ? (u / 0.82) * 0.86 : 0.86 + easeOutCubic((u - 0.82) / 0.18) * 0.14
            let pos = sampleFlightPath(f, e)
            let ahead = sampleFlightPath(f, min(1, e + 0.01))
            let vx = ahead.x - pos.x
            let vy = ahead.y - pos.y

            b.x = pos.x
            b.y = pos.y

            // facing the flight's way throughout, so that it never turns in
            // the loop
            b.facing = f.loopDir
            let rawAng = atan2(vy, max(0.25, vx * f.loopDir))
            let targetPitch = clamp(rawAng, -0.68, 0.62)
            b.pitch += (targetPitch - b.pitch) * min(1, dt * 14)

            let flapFreq = u > 0.84 ? 19.0 : 13.5
            b.wingFlap = sin(b.stateAge * flapFreq * .pi * 2 * 0.28 + 0.6)

            // the trail, along the path just behind the bird
            let trailPos = sampleFlightPath(f, max(0, e - 0.045))
            let tx = trailPos.x
            let ty = trailPos.y + 4
            let moved = hypot(tx - f.prevX, ty - f.prevY)
            if !f.trailReady {
                if e > 0.045 {
                    f.prevX = tx
                    f.prevY = ty
                    f.trailReady = true
                    f.stroke.points.append(TrailPoint(x: tx, y: ty, born: S.t))
                }
            } else if moved > 3.0 {
                f.stroke.points.append(TrailPoint(x: tx, y: ty, born: S.t))
                f.prevX = tx
                f.prevY = ty
            }

            if u >= 1 {
                // the perch where it is now: placeTree may have moved the branch
                let dest = PERCHES[f.destKey]
                b.perch = f.destKey
                b.x = dest.x
                b.y = dest.y
                b.facing = dest.facing
                b.pitch = 0
                b.squashX = 1.14
                b.squashY = 0.86
                b.wingFlutter = 0.5
                b.flight = nil

                if dest.kind == .tree {
                    S.treeVel += 0.62
                    spawnLeaves(2, TREE.x + 18, 98)
                } else if dest.kind == .house || dest.kind == .roof {
                    S.houseVel += 2.6
                } else if dest.kind == .ground {
                    FLOWERS[0].vel += 0.32
                }

                let q = b.queuedAction
                b.queuedAction = nil
                if q == .peck {
                    startPeckFlower()
                } else if q == .peek {
                    startPeekHouse()
                } else {
                    b.state = .idle
                    b.stateAge = 0
                    b.nextActionTimer = nextIdleDelay()
                }
            }
        case .hop:
            guard let h = b.hop else { break }
            let u = clamp(b.stateAge / b.stateDur, 0, 1)
            b.x = lerp(h.sx, h.ex, u)
            b.y = lerp(h.sy, h.ey, u)
            b.hopY = -sin(Double.pi * u) * h.height
            b.pitch = sin(Double.pi * u * 2) * -0.08
            b.wingFlutter = sin(Double.pi * u) * 0.45
            if u >= 1 {
                b.x = h.ex
                b.y = h.ey
                b.hopY = 0
                b.pitch = 0
                b.squashX = 1.12
                b.squashY = 0.88
                let done = h.onDone
                b.hop = nil
                if done == .peck {
                    beginPeckStrokes()
                } else {
                    b.state = .idle
                    b.stateAge = 0
                    b.nextActionTimer = nextIdleDelay()
                }
            }
        case .chirp:
            let u = clamp(b.stateAge / b.stateDur, 0, 1)
            let c1 = u < 0.34 ? sin((u / 0.34) * .pi) : 0
            let c2 = u > 0.42 && u < 0.78 ? sin(((u - 0.42) / 0.36) * .pi) : 0
            let pulse = max(c1, c2)
            b.beakOpen = pulse
            b.hopY = -c1 * 7.5 - c2 * 4.5
            b.pitch = -pulse * 0.13
            b.headTilt = -pulse * 0.15
            b.wingFlutter = pulse * 0.4
            b.tailWag = sin(b.stateAge * 18) * 0.12 * pulse
            if u >= 1 {
                b.hopY = 0
                b.pitch = 0
                b.state = .idle
                b.stateAge = 0
                b.nextActionTimer = nextIdleDelay()
            }
        case .peck:
            let peckCycle = 0.44
            let u = b.stateAge.truncatingRemainder(dividingBy: peckCycle) / peckCycle
            let count = Int((b.stateAge / peckCycle).rounded(.down))
            if count >= b.peckTotal {
                b.pitch = 0
                b.hopY = 0
                // one springy hop back to the meadow's resting spot
                triggerHop(PERCHES.ground.x, PERCHES.ground.y, 1, height: 11, dur: 0.32)
            } else {
                if count != b.peckCount {
                    b.peckCount = count
                    b.peckHitDone = false
                }
                let strike =
                    u < 0.38 ? easeInOutCubic(u / 0.38) : 1 - easeOutCubic((u - 0.38) / 0.62)
                b.pitch = strike * 0.44
                b.beakOpen = u > 0.24 && u < 0.46 ? 0.55 : 0
                b.hopY = -sin(Double.pi * strike) * 2.5
                if u >= 0.36 && !b.peckHitDone {
                    b.peckHitDone = true
                    let fl = FLOWERS[0]
                    fl.vel += 2.4
                    let hitX = fl.x + fl.lean - 4
                    let hitY = fl.baseY - fl.height
                    spawnPollen(hitX, hitY - 2, 3)
                    b.peckTicks.append(PeckTick(x: hitX - 4, y: hitY - 1))
                }
            }
        case .peekEnter:
            let u = clamp(b.stateAge / b.stateDur, 0, 1)
            b.x = lerp(PERCHES.perch.x, HOUSE.holeX, easeInOutCubic(u))
            b.y = lerp(PERCHES.perch.y, HOUSE.holeY + 12, easeInOutCubic(u))
            b.hopY = -sin(Double.pi * u) * 7
            if u >= 1 {
                b.state = .peekIn
                b.stateAge = 0
                b.stateDur = randRange(0.85, 1.3)
                b.hopY = 0
                S.houseVel += 3.0
            }
        case .peekIn:
            b.peekDepth = 0
            if b.stateAge >= b.stateDur {
                b.state = .peekOut
                b.stateAge = 0
                b.stateDur = randRange(2.2, 3.0)
                b.peekLook = -1
                b.peekTargetLook = -1
                S.houseVel -= 1.6
            }
        case .peekOut:
            let popIn = easeOutBack(clamp(b.stateAge / 0.36, 0, 1))
            let popOut =
                b.stateAge > b.stateDur - 0.3
                ? 1 - smoothstep((b.stateAge - (b.stateDur - 0.3)) / 0.3) : 1
            b.peekDepth = popIn * popOut
            b.peekTargetLook = b.stateAge > 0.78 && b.stateAge < 1.55 ? 1 : -1
            b.peekLook += (b.peekTargetLook - b.peekLook) * min(1, dt * 8)
            if b.stateAge > 1.15 && !b.peekChirpDone {
                b.peekChirpDone = true
                b.beakOpen = 0.9
                S.chirpBubble = ChirpBubble(
                    x: HOUSE.holeX - 32, y: HOUSE.holeY - 16, dir: -1, age: 0, dur: 1.35,
                    seed: rand() * 10)
            }
            if b.stateAge >= b.stateDur {
                b.state = .peekExit
                b.stateAge = 0
                b.stateDur = 0.36
                b.peekDepth = 0
                S.houseVel += 2.2
            }
        case .peekExit:
            let u = clamp(b.stateAge / b.stateDur, 0, 1)
            b.x = lerp(HOUSE.holeX, PERCHES.perch.x, easeOutCubic(u))
            b.y = lerp(HOUSE.holeY + 12, PERCHES.perch.y, easeOutCubic(u))
            b.hopY = -sin(Double.pi * u) * 8
            b.facing = -1
            if u >= 1 {
                b.x = PERCHES.perch.x
                b.y = PERCHES.perch.y
                b.hopY = 0
                b.squashX = 1.14
                b.squashY = 0.86
                b.state = .idle
                b.stateAge = 0
                b.nextActionTimer = nextIdleDelay()
            }
        }

        // 6. Trails and particles expire (each stroke in place, so that the
        // flight under way keeps its own)
        for i in stride(from: S.trails.count - 1, through: 0, by: -1) {
            let st = S.trails[i]
            while let first = st.points.first, S.t - first.born >= 3.4 { st.points.removeFirst() }
            if st.points.isEmpty && b.flight?.stroke !== st {
                S.trails.remove(at: i)
            }
        }
        if var cb = S.chirpBubble {
            cb.age += dt
            S.chirpBubble = cb.age >= cb.dur ? nil : cb
        }
        for lf in S.leaves {
            lf.age += dt
            lf.x += (lf.vx + S.breeze * 22 + sin(lf.age * 3.2 + lf.swayPhase) * lf.swayAmp) * dt
            lf.y += lf.vy * dt
            lf.rot += cos(lf.age * 3.2 + lf.swayPhase) * 1.4 * dt
            let gy = groundY(lf.x)
            if lf.y > gy - 1 {
                lf.y = gy - 1
                lf.vx *= 0.8
                lf.vy = 0
            }
        }
        S.leaves = S.leaves.filter { $0.age < $0.dur }

        for pl in S.pollen {
            pl.age += dt
            pl.x += (pl.vx + S.breeze * 16) * dt
            pl.y += pl.vy * dt
            pl.vy += 18 * dt
        }
        S.pollen = S.pollen.filter { $0.age < $0.dur }

        for rp in S.ripples { rp.age += dt }
        S.ripples = S.ripples.filter { $0.age < $0.dur }

        for tk in b.peckTicks { tk.age += dt }
        b.peckTicks = b.peckTicks.filter { $0.age < 0.28 }
    }

    // ---------------------------------------------------- responsive framing --

    // The tree's world position for the stage's shape: the drawing, its hit
    // area, the branch perch and the bug's branch target move together, and
    // a bird resting on the branch moves with it.
    private func placeTree(_ dx: Double) {
        let x = TREE_X0 + dx
        let step = x - TREE.x
        if step == 0 { return }
        TREE.x = x
        TREE.baseY = groundY(x)
        TREE.branchTip.x += step
        TREE.perch.x += step
        PERCHES.branch.x = TREE.perch.x
        let b = S.bird
        if b.perch == .branch && b.state != .fly { b.x += step }
    }

    private func computeCamera(_ cw: Double, _ ch: Double) {
        // The view is chosen for the stage's box (f); the canvas around it,
        // where it is larger, only shows more of the world.
        let f = S.frame ?? CGRect(x: 0, y: 0, width: cw, height: ch)
        let w = Double(f.width)
        let h = Double(f.height)
        let aspect = w / max(1, h)
        let scale: Double
        let cx: Double
        let groundScreenY: Double
        var treeDx = 0.0

        if aspect >= 1.55 {
            scale = h / 238
            cx = 205
            groundScreenY = h * 0.875
        } else if aspect >= 1.15 {
            scale = min(w / 374, h / 242)
            cx = 204
            groundScreenY = h * 0.85
        } else {
            // Narrow: the house keeps its right margin (the view's right edge
            // at 379..391), and the view reaches left to 55..17 rather than
            // 85..17, while the tree steps right by up to 26, so the canopy
            // (its left edge at 39 + dx) keeps 10 units clear of the edge
            // down to aspect 0.65 and below (the view only scales from
            // there), at a scale 9% smaller at most.
            let t = clamp((aspect - 0.65) / 0.5, 0, 1)
            let targetW = lerp(324, 374, t)
            scale = w / targetW
            cx = lerp(379, 391, t) - targetW / 2
            groundScreenY = h * lerp(0.76, 0.85, t)
            treeDx = lerp(26, 0, t)
        }
        placeTree(treeDx)

        let fx = Double(f.minX)
        let fy = Double(f.minY)
        let ox = fx + w * 0.5 - cx * scale
        let oy = fy + groundScreenY - 212 * scale
        let visLeft = -ox / scale
        let visRight = (cw - ox) / scale
        let visTop = -oy / scale
        let visBottom = (ch - oy) / scale
        let actLeft = (fx - ox) / scale
        let actRight = (fx + w - ox) / scale
        let skyLift = clamp(((oy - fy) / scale) * 0.42, 0, 56)
        let wide = w < cw - 1 || h < ch - 1

        S.cam = Camera(
            scale: scale, ox: ox, oy: oy, visLeft: visLeft, visRight: visRight, visTop: visTop,
            visBottom: visBottom, actLeft: actLeft, actRight: actRight, wide: wide,
            skyLift: skyLift)
    }

    /// a point in the view, in points, as the garden's
    fileprivate func screenToWorld(_ px: Double, _ py: Double) -> Pt {
        Pt(x: (px - S.cam.ox) / S.cam.scale, y: (py - S.cam.oy) / S.cam.scale)
    }

    // ------------------------------------------------------- drawing helpers --

    private func strokeStyle(_ color: CGColor, _ width: Double = 1.5) {
        ctx.strokeStyle = color
        ctx.lineWidth = width
        ctx.lineCap = .round
        ctx.lineJoin = .round
    }

    // -------------------------------------------------- drawing: sky & ground --

    private func drawSkyElements() {
        let skyY = 44 - S.cam.skyLift
        let sunX = 196.0

        ctx.save()
        if !P.isDark {
            // the sun, its warm wash, and rays that breathe
            let pulse = 1 + S.sunPulse * 0.14
            ctx.translate(sunX, skyY)
            ctx.scale(pulse, pulse)

            ctx.beginPath()
            ctx.arc(0, 0, 14.2, 0, .pi * 2)
            ctx.fillStyle = P.sunFill
            ctx.fill()
            strokeStyle(P.ink, 1.38)
            ctx.stroke()

            let rot = S.t * 0.04
            strokeStyle(P.sunRay, 1.35)
            let rayLengths = [8.2, 5.2, 7.6, 5.8, 8.6, 5.0, 7.8, 5.5, 7.2]
            for i in 0..<9 {
                let a = rot + (Double(i) / 9) * .pi * 2 + (i % 2 == 0 ? 0.04 : -0.03)
                let r0 = 18.8
                let breathe = sin(S.t * 1.35 + Double(i) * 1.15) * 1.05
                let r1 = r0 + rayLengths[i] + breathe + S.sunPulse * 3.5
                ctx.beginPath()
                ctx.moveTo(cos(a) * r0, sin(a) * r0)
                ctx.lineTo(cos(a) * r1, sin(a) * r1)
                ctx.stroke()
            }
        } else {
            // the night: four-point sparkles and small dots
            for st in STARS {
                let sx = st.x
                let sy = st.y - S.cam.skyLift * 0.85
                if sx < S.cam.actLeft - 12 || sx > S.cam.actRight + 12 { continue }
                let tw = 0.45 + 0.55 * (0.5 + 0.5 * sin(S.t * st.speed + st.phase))
                ctx.save()
                ctx.translate(sx, sy)
                ctx.globalAlpha = 0.38 + 0.58 * tw
                if st.sparkle {
                    let r = st.r * (0.85 + 0.25 * tw)
                    let q = r * 0.24
                    ctx.beginPath()
                    ctx.moveTo(0, -r)
                    ctx.quadraticCurveTo(q * 0.6, -q * 0.6, r, 0)
                    ctx.quadraticCurveTo(q * 0.6, q * 0.6, 0, r)
                    ctx.quadraticCurveTo(-q * 0.6, q * 0.6, -r, 0)
                    ctx.quadraticCurveTo(-q * 0.6, -q * 0.6, 0, -r)
                    ctx.closePath()
                    ctx.fillStyle = P.sunFill
                    ctx.fill()
                    strokeStyle(P.heroInk, 0.9)
                    ctx.stroke()
                } else {
                    ctx.beginPath()
                    ctx.arc(0, 0, st.r * (0.85 + 0.2 * tw), 0, .pi * 2)
                    ctx.fillStyle = P.heroInk
                    ctx.fill()
                }
                ctx.restore()
            }

            // The crescent moon: the outer circle (0, 0, R 14.5) less the
            // inner (6.2, -2.6, r 12.2), between the angles where they meet.
            let pulse = 1 + S.sunPulse * 0.14
            ctx.translate(sunX, skyY)
            ctx.scale(pulse, pulse)
            ctx.rotate(-0.18 + sin(S.t * 0.48) * 0.03)
            let R = 14.5
            let cx = 6.2
            let cy = -2.6
            let r = 12.2
            let d = hypot(cx, cy)
            let baseAng = atan2(cy, cx)
            let cosA = clamp((R * R + d * d - r * r) / (2 * R * d), -1, 1)
            let alpha = acos(cosA)
            let p1x = cos(baseAng + alpha) * R
            let p1y = sin(baseAng + alpha) * R
            let p2x = cos(baseAng - alpha) * R
            let p2y = sin(baseAng - alpha) * R
            let innerA1 = atan2(p1y - cy, p1x - cx)
            let innerA2 = atan2(p2y - cy, p2x - cx)

            ctx.beginPath()
            ctx.arc(0, 0, R, baseAng + alpha, baseAng - alpha + .pi * 2, false)
            ctx.arc(cx, cy, r, innerA2, innerA1, true)
            ctx.closePath()
            ctx.fillStyle = P.sunFill
            ctx.fill()
            strokeStyle(P.heroInk, 1.38)
            ctx.stroke()
        }
        ctx.restore()

        // drifting clouds
        for c in S.clouds {
            let cy = c.y - S.cam.skyLift * (c.variant == 0 ? 0.55 : 0.8)
            ctx.save()
            // On a canvas larger than its stage, the clouds' span ends in
            // view, so a cloud fades in at its left end and out at its right.
            if S.cam.wide {
                let span = 84.0
                ctx.globalAlpha = min(
                    clamp((c.x - (S.cam.actLeft - span)) / 70, 0, 1),
                    clamp((S.cam.actRight + span - c.x) / 70, 0, 1))
            }
            drawCloud(c.x, cy, c.scale, c.variant)
            ctx.restore()
        }
    }

    private func drawCloud(_ x: Double, _ y: Double, _ s: Double, _ variant: Int) {
        ctx.save()
        ctx.translate(x, y)
        ctx.scale(s, s)
        ctx.beginPath()
        if variant == 0 {
            ctx.moveTo(-22, 8)
            ctx.bezierCurveTo(-30, 8, -31, -3, -22, -4)
            ctx.bezierCurveTo(-22, -14, -8, -18, -1, -10)
            ctx.bezierCurveTo(6, -16, 20, -12, 20, -2)
            ctx.bezierCurveTo(29, -1, 29, 8, 20, 8)
            ctx.quadraticCurveTo(0, 9.5, -22, 8)
        } else {
            ctx.moveTo(-17, 6)
            ctx.bezierCurveTo(-24, 6, -24, -3, -15, -4)
            ctx.bezierCurveTo(-13, -13, 1, -14, 5, -5)
            ctx.bezierCurveTo(15, -7, 22, -1, 18, 6)
            ctx.quadraticCurveTo(0, 7.2, -17, 6)
        }
        ctx.closePath()
        ctx.fillStyle = P.cloudFill
        ctx.fill()
        strokeStyle(P.cloudStroke, 1.25)
        ctx.stroke()

        // a soft line inside the puff
        ctx.beginPath()
        if variant == 0 {
            ctx.moveTo(-14, 4.5)
            ctx.quadraticCurveTo(0, 5.8, 13, 4.2)
        } else {
            ctx.moveTo(-9, 3)
            ctx.quadraticCurveTo(1, 4, 10, 2.8)
        }
        strokeStyle(P.cloudFine, 0.85)
        ctx.stroke()
        ctx.restore()
    }

    private func drawMeadow() {
        let left = S.cam.visLeft - 24
        let right = S.cam.visRight + 24
        let bottom = S.cam.visBottom + 24

        // a distant rolling hill
        ctx.save()
        ctx.beginPath()
        var x = left
        while x <= right {
            let y = 198 + sin(x * 0.0065 + 1.4) * 7 + cos(x * 0.013) * 3
            if x == left { ctx.moveTo(x, y) } else { ctx.lineTo(x, y) }
            x += 14
        }
        strokeStyle(P.hillLine, 1.05)
        ctx.stroke()
        ctx.restore()

        // the meadow's wash under the ground line
        ctx.save()
        ctx.beginPath()
        ctx.moveTo(left, bottom)
        x = left
        while x <= right {
            ctx.lineTo(x, groundY(x))
            x += 10
        }
        ctx.lineTo(right, groundY(right))
        ctx.lineTo(right, bottom)
        ctx.closePath()
        ctx.fillStyle = P.meadowWash
        ctx.fill()

        // the ground line
        ctx.beginPath()
        x = left
        while x <= right {
            let y = groundY(x)
            if x == left { ctx.moveTo(x, y) } else { ctx.lineTo(x, y) }
            x += 10
        }
        ctx.lineTo(right, groundY(right))
        strokeStyle(P.ink, 1.45)
        ctx.stroke()
        ctx.restore()

        // grass along it
        strokeStyle(P.ink, 1.12)
        for g in GRASS_TUFTS {
            if g.x < left || g.x > right { continue }
            let gy = groundY(g.x)
            let sway = S.breeze * 3.2 + sin(S.t * 1.4 + g.phase) * 0.8
            ctx.save()
            ctx.translate(g.x, gy + 0.5)
            ctx.scale(g.scale, g.scale)
            ctx.beginPath()
            ctx.moveTo(0, 0)
            ctx.quadraticCurveTo(-2 + sway * 0.5, -5, -4.5 + sway, -9.2)
            ctx.moveTo(1.5, 0)
            ctx.quadraticCurveTo(2 + sway * 0.6, -6, 3.5 + sway, -10.5)
            if g.blades == 3 {
                ctx.moveTo(3, 0)
                ctx.quadraticCurveTo(5 + sway * 0.5, -4, 7.2 + sway * 0.8, -7.2)
            }
            ctx.stroke()
            ctx.restore()
        }

        if S.cam.wide { drawLongMeadow(left, right) }
    }

    /// Past the garden's left (where nothing stands: the first tuft is at
    /// x = -72, the tree at 80), a canvas larger than its stage rolls the
    /// meadow in low swells; the places set before a scene exists stand on
    /// baseGroundY.
    private func groundY(_ x: Double) -> Double {
        let y = baseGroundY(x)
        return x < -40 && S.cam.wide ? y - swell(x) : y
    }

    /// 11 units high, about 600 apart, eased in over the 180 left of x = -40
    private func swell(_ x: Double) -> Double {
        let t = clamp((-40 - x) / 180, 0, 1)
        return 11 * t * t * (3 - 2 * t) * (0.5 - 0.5 * cos((x + 40) * 0.0105))
    }

    /// A canvas larger than its stage shows the meadow far past the garden:
    /// tufts on as GRASS_TUFTS leave off, spaced by a fixed hash of their
    /// number (the seeded rand() would shift every later draw of the scene),
    /// and now and then a small flower, smaller than the garden's daisies.
    private func hash01(_ k: Double) -> Double {
        let v = sin(k * 127.1 + 311.7) * 43758.5453
        return v - v.rounded(.down)
    }

    private func drawLongMeadow(_ left: Double, _ right: Double) {
        let sway = S.breeze * 3.2
        for dir in [-1.0, 1.0] {
            var x = dir < 0 ? -108.0 : 548.0
            var k = 1
            while dir < 0 ? x > left : x < right {
                let h = hash01(Double(k) * dir)
                let gy = groundY(x)
                let wave = sway + sin(S.t * 1.4 + h * 6.3) * 0.8
                if k % 5 == 3 {
                    drawSmallFlower(x, gy, h, wave)
                } else {
                    let sc = 0.68 + 0.22 * hash01(Double(k) * dir + 0.5)
                    ctx.save()
                    ctx.translate(x, gy + 0.5)
                    ctx.scale(sc, sc)
                    strokeStyle(P.ink, 1.12)
                    ctx.beginPath()
                    ctx.moveTo(0, 0)
                    ctx.quadraticCurveTo(-2 + wave * 0.5, -5, -4.5 + wave, -9.2)
                    ctx.moveTo(1.5, 0)
                    ctx.quadraticCurveTo(2 + wave * 0.6, -6, 3.5 + wave, -10.5)
                    if h > 0.45 {
                        ctx.moveTo(3, 0)
                        ctx.quadraticCurveTo(5 + wave * 0.5, -4, 7.2 + wave * 0.8, -7.2)
                    }
                    ctx.stroke()
                    ctx.restore()
                }
                x += dir * (40 + 46 * h)
                k += 1
            }
        }
    }

    private func drawSmallFlower(_ x: Double, _ gy: Double, _ h: Double, _ wave: Double) {
        let height = 13 + 7 * h
        let tipX = wave * 0.9 + (h - 0.5) * 4
        let tipY = -height
        ctx.save()
        ctx.translate(x, gy + 0.5)
        strokeStyle(P.ink, 1.1)
        ctx.beginPath()
        ctx.moveTo(0, 0)
        ctx.quadraticCurveTo(tipX * 0.2, tipY * 0.55, tipX, tipY)
        ctx.stroke()
        drawLeaf(tipX * 0.12, tipY * 0.4, h > 0.5 ? -0.5 : .pi + 0.5, 0.55)
        ctx.translate(tipX, tipY)
        ctx.fillStyle = h > 0.5 ? P.petalSmall : P.petalMain
        strokeStyle(P.ink, 1.0)
        for i in 0..<5 {
            ctx.save()
            ctx.rotate(Double(i) / 5 * .pi * 2 - .pi / 2 + h)
            ctx.beginPath()
            ctx.ellipse(4.1, 0, 2.6, 1.8, 0, 0, .pi * 2)
            ctx.fill()
            ctx.stroke()
            ctx.restore()
        }
        ctx.beginPath()
        ctx.arc(0, 0, 2.1, 0, .pi * 2)
        ctx.fillStyle = P.flowerCenter
        ctx.fill()
        ctx.stroke()
        ctx.restore()
    }

    // ---------------------------------------------------------- drawing: tree --

    private func drawTree() {
        if TREE.branchTip.x + 14 < S.cam.visLeft { return }

        // drawn about TREE_X0, standing at TREE.x
        ctx.save()
        ctx.translate(TREE.x, TREE.baseY)
        ctx.rotate(S.treeSway)
        ctx.translate(-TREE_X0, -TREE.baseY)

        // 1. The trunk, and the curved branch the bird perches on
        ctx.beginPath()
        ctx.moveTo(71.5, TREE.baseY + 1)
        ctx.quadraticCurveTo(77, 178, 78, 128)
        ctx.lineTo(88, 128)
        ctx.quadraticCurveTo(88, 141, 90, 146)
        ctx.quadraticCurveTo(108, 141.5, 132.5, 134.5)
        ctx.quadraticCurveTo(134, 136, 132, 138.2)
        ctx.quadraticCurveTo(109, 146, 90, 154)
        ctx.quadraticCurveTo(90, 182, 95.5, TREE.baseY + 1)
        ctx.closePath()
        ctx.fillStyle = P.treeTrunk
        ctx.fill()

        // their outline
        ctx.beginPath()
        ctx.moveTo(71.5, TREE.baseY)
        ctx.quadraticCurveTo(77, 178, 78, 128)
        ctx.moveTo(88, 128)
        ctx.quadraticCurveTo(88, 141, 90, 146)
        ctx.quadraticCurveTo(108, 141.5, 132.5, 134.5)
        ctx.moveTo(132, 138.2)
        ctx.quadraticCurveTo(109, 146, 90, 154)
        ctx.quadraticCurveTo(90, 182, 95.5, TREE.baseY)
        strokeStyle(P.ink, 1.5)
        ctx.stroke()

        // a twig, fine bark lines and a knot
        ctx.beginPath()
        ctx.moveTo(123, 138.2)
        ctx.quadraticCurveTo(125.5, 133, 129, 130.5)
        strokeStyle(P.ink, 1.15)
        ctx.stroke()

        ctx.beginPath()
        ctx.moveTo(82.5, 197)
        ctx.quadraticCurveTo(82, 178, 83.5, 162)
        strokeStyle(P.inkFine, 0.85)
        ctx.stroke()

        ctx.beginPath()
        ctx.ellipse(84.2, 173, 1.8, 3.0, 0.08, 0, .pi * 2)
        strokeStyle(P.inkFine, 0.85)
        ctx.stroke()

        // two leaves at the branch's tip
        drawLeaf(132.5, 135, -0.45, 0.95)
        drawLeaf(128.5, 130.8, -1.05, 0.78)

        // 2. The scalloped canopy
        ctx.beginPath()
        ctx.moveTo(54, 130)
        ctx.bezierCurveTo(36, 128, 34, 104, 48, 97)
        ctx.bezierCurveTo(42, 81, 56, 65, 72, 68)
        ctx.bezierCurveTo(78, 55, 102, 56, 106, 71)
        ctx.bezierCurveTo(123, 71, 130, 89, 118, 102)
        ctx.bezierCurveTo(126, 116, 114, 133, 96, 130)
        ctx.bezierCurveTo(85, 135, 66, 135, 54, 130)
        ctx.closePath()
        ctx.fillStyle = P.treeCanopy
        ctx.fill()
        strokeStyle(P.ink, 1.5)
        ctx.stroke()

        // curls of foliage inside it
        ctx.beginPath()
        ctx.moveTo(64, 91)
        ctx.quadraticCurveTo(72, 84, 81, 89)
        ctx.moveTo(88, 109)
        ctx.quadraticCurveTo(97, 103, 104, 109)
        ctx.moveTo(73, 114)
        ctx.quadraticCurveTo(64, 112, 60, 118)
        strokeStyle(P.inkFine, 0.92)
        ctx.stroke()

        ctx.restore()
    }

    private func drawLeaf(_ x: Double, _ y: Double, _ angle: Double, _ scale: Double = 1) {
        ctx.save()
        ctx.translate(x, y)
        ctx.rotate(angle)
        ctx.scale(scale, scale)
        ctx.beginPath()
        ctx.moveTo(0, 0)
        ctx.quadraticCurveTo(4.5, -4, 9.5, 0)
        ctx.quadraticCurveTo(4.5, 4, 0, 0)
        ctx.closePath()
        ctx.fillStyle = P.leafFill
        ctx.fill()
        strokeStyle(P.ink, 1.1)
        ctx.stroke()
        ctx.restore()
    }

    // ------------------------------------------------------- drawing: flowers --

    private func drawFlowers() {
        for fl in FLOWERS {
            ctx.save()
            ctx.translate(fl.x, fl.baseY)

            let bend = fl.angle * fl.height
            let tipX = fl.lean + bend
            let tipY = -fl.height + abs(bend) * 0.14
            let cpX = fl.lean * 0.35 + bend * 0.45
            let cpY = -fl.height * 0.52

            ctx.beginPath()
            ctx.moveTo(0, 0.5)
            ctx.quadraticCurveTo(cpX, cpY, tipX, tipY)
            strokeStyle(P.ink, 1.35)
            ctx.stroke()

            let lx1 = lerp(0, cpX, 0.62)
            let ly1 = lerp(0, cpY, 0.62)
            drawLeaf(lx1, ly1, -0.45 + fl.angle * 0.5, fl.main ? 0.9 : 0.7)
            if fl.main {
                let lx2 = lerp(0, cpX, 0.9)
                let ly2 = lerp(0, cpY, 0.9)
                drawLeaf(lx2, ly2, .pi + 0.5 + fl.angle * 0.5, 0.82)
            }

            ctx.translate(tipX, tipY)
            ctx.rotate(fl.angle * 0.9)

            ctx.fillStyle = fl.main ? P.petalMain : P.petalSmall
            strokeStyle(P.ink, 1.2)
            for i in 0..<fl.petals {
                let a = (Double(i) / Double(fl.petals)) * .pi * 2 - .pi / 2
                ctx.save()
                ctx.rotate(a)
                ctx.beginPath()
                ctx.ellipse(
                    fl.centerR + fl.petalLen * 0.44, 0, fl.petalLen * 0.54, fl.petalW * 0.52, 0, 0,
                    .pi * 2)
                ctx.fill()
                ctx.stroke()
                ctx.restore()
            }

            ctx.beginPath()
            ctx.arc(0, 0, fl.centerR, 0, .pi * 2)
            ctx.fillStyle = P.flowerCenter
            ctx.fill()
            strokeStyle(P.ink, 1.2)
            ctx.stroke()

            ctx.restore()
        }
    }

    // ----------------------------------------------------- drawing: birdhouse --

    private func drawBirdhouse() {
        ctx.save()
        ctx.translate(HOUSE.x, HOUSE.baseY)
        ctx.rotate(S.houseWiggle * 0.022)
        ctx.translate(-HOUSE.x, -HOUSE.baseY)

        // 1. The post, as piquito.net/privacy's
        ctx.beginPath()
        ctx.rect(HOUSE.x - 6, HOUSE.wallBottom, 12, HOUSE.baseY - HOUSE.wallBottom + 1)
        ctx.fillStyle = P.housePost
        ctx.fill()
        ctx.beginPath()
        ctx.moveTo(HOUSE.x - 6, HOUSE.wallBottom)
        ctx.lineTo(HOUSE.x - 6, HOUSE.baseY)
        ctx.moveTo(HOUSE.x + 6, HOUSE.wallBottom)
        ctx.lineTo(HOUSE.x + 6, HOUSE.baseY)
        strokeStyle(P.ink, 1.5)
        ctx.stroke()

        // 2. The walls, and the gable's wash
        ctx.beginPath()
        ctx.moveTo(HOUSE.wallLeft, HOUSE.wallTop)
        ctx.lineTo(HOUSE.x, HOUSE.roofPeakY + 4)
        ctx.lineTo(HOUSE.wallRight, HOUSE.wallTop)
        ctx.lineTo(HOUSE.wallRight, HOUSE.wallBottom)
        ctx.lineTo(HOUSE.wallLeft, HOUSE.wallBottom)
        ctx.closePath()
        ctx.fillStyle = P.houseWall
        ctx.fill()

        // the walls open at the top, as piquito.net/privacy draws them
        ctx.beginPath()
        ctx.moveTo(HOUSE.wallLeft, HOUSE.wallTop)
        ctx.lineTo(HOUSE.wallLeft, HOUSE.wallBottom)
        ctx.lineTo(HOUSE.wallRight, HOUSE.wallBottom)
        ctx.lineTo(HOUSE.wallRight, HOUSE.wallTop)
        strokeStyle(P.ink, 1.5)
        ctx.stroke()

        // faint board lines
        ctx.beginPath()
        ctx.moveTo(HOUSE.wallLeft + 15, HOUSE.wallTop + 14)
        ctx.lineTo(HOUSE.wallLeft + 15, HOUSE.wallBottom - 6)
        ctx.moveTo(HOUSE.wallRight - 15, HOUSE.wallTop + 14)
        ctx.lineTo(HOUSE.wallRight - 15, HOUSE.wallBottom - 6)
        strokeStyle(P.inkWood, 0.8)
        ctx.stroke()

        // 3. The gabled roof, past the walls
        ctx.beginPath()
        ctx.moveTo(HOUSE.eaveLeft, HOUSE.eaveY)
        ctx.lineTo(HOUSE.x, HOUSE.roofPeakY)
        ctx.lineTo(HOUSE.eaveRight, HOUSE.eaveY)
        strokeStyle(P.ink, 1.65)
        ctx.stroke()

        // 4. The round dark hole
        ctx.beginPath()
        ctx.arc(HOUSE.holeX, HOUSE.holeY, HOUSE.holeR, 0, .pi * 2)
        ctx.fillStyle = P.hole
        ctx.fill()
        strokeStyle(P.ink, 1.5)
        ctx.stroke()

        // 5. The bird's head out of it
        if S.bird.state == .peekOut && S.bird.peekDepth > 0.02 {
            drawPeekingBird(S.bird.peekDepth, S.bird.peekLook)
        }

        // 6. The perch peg, under the hole with room above it
        ctx.beginPath()
        ctx.moveTo(HOUSE.perchLeft, HOUSE.perchY)
        ctx.lineTo(HOUSE.perchRight, HOUSE.perchY)
        strokeStyle(P.ink, 2.2)
        ctx.stroke()

        ctx.restore()
    }

    private func drawPeekingBird(_ depth: Double, _ lookDir: Double) {
        let b = S.bird
        let face = lookDir >= 0 ? 1.0 : -1.0
        ctx.save()
        // clipped at the hole's lower rim, open above it
        ctx.beginPath()
        ctx.arc(HOUSE.holeX, HOUSE.holeY, HOUSE.holeR - 0.5, 0, .pi, false)
        ctx.lineTo(HOUSE.holeX - HOUSE.holeR - 18, HOUSE.holeY)
        ctx.lineTo(HOUSE.holeX - HOUSE.holeR - 18, HOUSE.holeY - 28)
        ctx.lineTo(HOUSE.holeX + HOUSE.holeR + 18, HOUSE.holeY - 28)
        ctx.lineTo(HOUSE.holeX + HOUSE.holeR + 18, HOUSE.holeY)
        ctx.closePath()
        ctx.clip()

        let rise = lerp(13, -1.6, depth)
        ctx.translate(HOUSE.holeX + face * 2.2, HOUSE.holeY + 2 + rise)
        ctx.scale(face * 0.92, 0.92)

        // the head
        ctx.beginPath()
        ctx.arc(0, 2, 10.2, 0, .pi * 2)
        ctx.fillStyle = P.birdBody
        ctx.fill()
        strokeStyle(P.heroInk, 1.38)
        ctx.stroke()

        // the beak, past the rim
        drawBeakAt(9.4, -0.4, b.beakOpen)

        // the eye, which blinks
        if b.blinkDur > 0 {
            ctx.beginPath()
            ctx.arc(3.8, -1.2, 1.9, 0.15 * .pi, 0.85 * .pi)
            strokeStyle(P.heroInk, 1.3)
            ctx.stroke()
        } else {
            ctx.beginPath()
            ctx.arc(3.8, -1.2, 1.85, 0, .pi * 2)
            ctx.fillStyle = P.heroInk
            ctx.fill()
            ctx.beginPath()
            ctx.arc(4.35, -1.8, 0.55, 0, .pi * 2)
            ctx.fillStyle = P.surface
            ctx.fill()
        }

        // the cheek's spot
        ctx.beginPath()
        ctx.ellipse(6.2, 5.2, 1.75, 1.4, 0, 0, .pi * 2)
        ctx.fillStyle = P.plumePress
        ctx.fill()

        ctx.restore()
    }

    // -------------------------------------------------- drawing: flight trail --

    private func drawFlightTrail() {
        if S.staticTrail && isCalmNow() {
            // from under the branch's tip, wherever placeTree() has the tree
            let d = TREE.x - TREE_X0
            ctx.save()
            ctx.beginPath()
            ctx.moveTo(126 + d, 174)
            ctx.bezierCurveTo(164 + d * 0.6, 174, 198, 152, 212, 128)
            ctx.bezierCurveTo(226, 104, 214, 78, 194, 82)
            ctx.bezierCurveTo(175, 86, 176, 114, 200, 124)
            ctx.bezierCurveTo(228, 136, 258, 138, 280, 136)
            strokeStyle(P.trail, 1.45)
            ctx.setLineDash([5, 7])
            ctx.stroke()
            ctx.setLineDash([])
            ctx.restore()
            return
        }

        if S.trails.isEmpty { return }

        // piquito.net's [5, 7] dashes along each flight's stroke, in four
        // bands, each as faint as its middle point is old
        ctx.save()
        ctx.lineCap = .round
        ctx.lineJoin = .round
        ctx.lineWidth = 1.45
        ctx.setLineDash([5, 7])

        for stroke in S.trails {
            let pts = stroke.points
            let n = pts.count
            if n < 3 { continue }
            let bands = 4
            for b in 0..<bands {
                let i0 = Int((Double(b) / Double(bands) * Double(n - 1)).rounded(.down))
                let i1 = min(
                    n - 1, Int((Double(b + 1) / Double(bands) * Double(n - 1)).rounded(.up)))
                if i1 <= i0 { continue }
                let midPt = pts[(i0 + i1) / 2]
                let age = S.t - midPt.born
                let alpha = clamp(1 - age / 3.2, 0, 1) * 0.6
                if alpha <= 0.02 { continue }

                ctx.strokeStyle = rgbaHex(P.inkMuted, alpha)
                ctx.beginPath()
                ctx.moveTo(pts[i0].x, pts[i0].y)
                for i in (i0 + 1)...i1 {
                    ctx.lineTo(pts[i].x, pts[i].y)
                }
                ctx.stroke()
            }
        }
        ctx.setLineDash([])
        ctx.restore()
    }

    // ------------------------------------------------------- drawing: the bug --

    private func drawBug() {
        let bug = S.bug

        for pt in bug.history {
            let alpha = clamp(1 - (S.t - pt.born) / 0.85, 0, 1) * 0.36
            if alpha <= 0.01 { continue }
            ctx.beginPath()
            ctx.arc(pt.x, pt.y, 0.95, 0, .pi * 2)
            ctx.fillStyle = rgbaHex(P.inkMuted, alpha)
            ctx.fill()
        }

        let dir = bug.vx >= 0 ? 1.0 : -1.0
        let tilt = clamp(bug.vy * 0.008, -0.35, 0.35)
        let wFlap = sin(bug.wingPhase)

        ctx.save()
        ctx.translate(bug.x, bug.y)
        ctx.scale(dir, 1)
        ctx.rotate(tilt)

        if P.isDark {
            // the firefly's warm glow behind its tail, pulsing
            let gPulse = 0.62 + 0.38 * sin(bug.glowPhase)
            ctx.setRadialGradient(
                -3.5, 0.5, 0.5, -3.5, 0.5, 13 * gPulse,
                [(0, rgbaHex(P.beak, 0.65 * gPulse)), (1, rgbaHex(P.beak, 0))])
            ctx.beginPath()
            ctx.arc(-3.5, 0.5, 13 * gPulse, 0, .pi * 2)
            ctx.fill()
        }

        // the back wing
        ctx.save()
        ctx.translate(-0.5, -2.5)
        ctx.rotate(-0.4 + wFlap * 0.55)
        ctx.beginPath()
        ctx.ellipse(0, -3.2, 2.2, 3.6, 0, 0, .pi * 2)
        ctx.fillStyle = P.bugWing
        ctx.fill()
        strokeStyle(P.ink, 0.95)
        ctx.stroke()
        ctx.restore()

        // the body
        ctx.beginPath()
        ctx.ellipse(0, 0, 4.6, 3.2, 0, 0, .pi * 2)
        ctx.fillStyle = P.bugBody
        ctx.fill()
        strokeStyle(P.ink, 1.15)
        ctx.stroke()

        if !P.isDark {
            ctx.beginPath()
            ctx.moveTo(-1.3, -2.8)
            ctx.lineTo(-1.3, 2.8)
            ctx.moveTo(1.2, -2.7)
            ctx.lineTo(1.2, 2.7)
            strokeStyle(P.ink, 1.0)
            ctx.stroke()
        } else {
            let gPulse = 0.72 + 0.28 * sin(bug.glowPhase)
            ctx.beginPath()
            ctx.arc(-3.0, 0.3, 1.85, 0, .pi * 2)
            ctx.fillStyle = rgbaHex(P.beak, gPulse)
            ctx.fill()
        }

        // the front wing
        ctx.save()
        ctx.translate(0.8, -2.4)
        ctx.rotate(0.25 - wFlap * 0.62)
        ctx.beginPath()
        ctx.ellipse(0, -3.4, 2.1, 3.7, 0, 0, .pi * 2)
        ctx.fillStyle = P.bugWing
        ctx.fill()
        strokeStyle(P.ink, 0.95)
        ctx.stroke()
        ctx.restore()

        // an antenna
        ctx.beginPath()
        ctx.moveTo(3.8, -1.6)
        ctx.quadraticCurveTo(5.6, -4.4, 6.8, -3.6)
        strokeStyle(P.ink, 0.9)
        ctx.stroke()

        ctx.restore()
    }

    // ------------------------------------------------------- drawing: Piquito --

    private func drawBeakAt(_ x: Double, _ y: Double, _ openAmt: Double) {
        ctx.save()
        ctx.translate(x, y)
        if openAmt > 0.04 {
            ctx.save()
            ctx.rotate(openAmt * 0.36)
            ctx.beginPath()
            ctx.moveTo(0, 3.2)
            ctx.quadraticCurveTo(2.8, 3.6, 3.4, 5.2)
            ctx.quadraticCurveTo(1.6, 5.8, 0, 5.1)
            ctx.closePath()
            ctx.fillStyle = P.beak
            ctx.fill()
            strokeStyle(P.heroInk, 1.05)
            ctx.stroke()
            ctx.restore()
        }
        ctx.rotate(-openAmt * 0.24)
        ctx.beginPath()
        ctx.moveTo(0, 0)
        ctx.bezierCurveTo(4, 0, 5.6, 3, 4.2, 6.6)
        ctx.bezierCurveTo(3.2, 5.6, 1.6, 5, 0.2, 5.4)
        ctx.closePath()
        ctx.fillStyle = P.beak
        ctx.fill()
        strokeStyle(P.heroInk, 1.15)
        ctx.stroke()
        ctx.restore()
    }

    private func drawBird() {
        let b = S.bird
        if b.state == .peekIn || b.state == .peekOut { return }

        let flying = b.state == .fly
        let breathe = flying ? 0 : sin(S.t * 1.9) * 0.55

        ctx.save()

        var houseScale = 1.0
        if b.state == .peekEnter {
            houseScale = lerp(1, 0.45, smoothstep(b.stateAge / b.stateDur))
        } else if b.state == .peekExit {
            houseScale = lerp(0.45, 1, smoothstep(b.stateAge / b.stateDur))
        }

        if (b.perch == .perch || b.perch == .roof) && !flying {
            ctx.translate(HOUSE.x, HOUSE.baseY)
            ctx.rotate(S.houseWiggle * 0.022)
            ctx.translate(-HOUSE.x, -HOUSE.baseY)
        } else if b.perch == .branch && !flying {
            ctx.translate(TREE.x, TREE.baseY)
            ctx.rotate(S.treeSway)
            ctx.translate(-TREE.x, -TREE.baseY)
        }

        ctx.translate(b.x, b.y + b.hopY)
        ctx.scale(b.facing * BIRD_SCALE * houseScale, BIRD_SCALE * houseScale)

        if flying {
            ctx.rotate(b.pitch)
            ctx.translate(-57, -36)
            drawBirdGeometry(flying: true, flap: b.wingFlap)
        } else {
            ctx.scale(b.squashX, b.squashY)

            // standing legs, and feet of two toes each
            let legLift = b.hopY < -2 ? clamp(-b.hopY * 0.25, 0, 3.2) : 0
            strokeStyle(P.heroInk, 1.3)
            ctx.beginPath()
            // the back leg
            ctx.moveTo(-2.8, -11.5)
            ctx.lineTo(-4.0, -legLift)
            ctx.moveTo(-6.5, -legLift)
            ctx.lineTo(-0.8, -legLift)
            // the front leg
            ctx.moveTo(3.0, -11.0)
            ctx.lineTo(3.4, -legLift)
            ctx.moveTo(0.8, -legLift)
            ctx.lineTo(6.8, -legLift)
            ctx.stroke()

            // upright on its feet, turned about them
            ctx.translate(0, -10.5 + breathe)
            ctx.rotate(-0.34 + b.pitch)
            ctx.translate(-57, -47)
            drawBirdGeometry(flying: false, flap: 0)
        }

        ctx.restore()

        // a peck's ticks
        for tk in b.peckTicks {
            let alpha = clamp(1 - tk.age / 0.28, 0, 1)
            let spread = 2 + tk.age * 24
            ctx.save()
            ctx.translate(tk.x, tk.y)
            strokeStyle(rgbaHex(P.heroInk, alpha * 0.78), 1.15)
            for ang in [-2.4, -1.7, -1.0] {
                ctx.beginPath()
                ctx.moveTo(cos(ang) * (spread * 0.6), sin(ang) * (spread * 0.6))
                ctx.lineTo(cos(ang) * (spread + 4.2), sin(ang) * (spread + 4.2))
                ctx.stroke()
            }
            ctx.restore()
        }
    }

    private func drawBirdGeometry(flying: Bool, flap: Double) {
        let b = S.bird

        // 1. The long tail (piquito.net's outline), tipped up off the
        //    ground or perch at rest
        ctx.save()
        ctx.translate(39, 42)
        ctx.rotate(flying ? -0.02 : 0.28 + b.tailWag)
        ctx.translate(-39, -42)
        ctx.beginPath()
        ctx.moveTo(39, 40)
        ctx.lineTo(12, 50.5)
        ctx.bezierCurveTo(12.5, 53, 14.5, 54.5, 17, 54)
        ctx.lineTo(40, 45)
        ctx.closePath()
        ctx.fillStyle = P.birdBody
        ctx.fill()
        strokeStyle(P.heroInk, 1.35)
        ctx.stroke()

        ctx.beginPath()
        ctx.moveTo(38.5, 42.8)
        ctx.lineTo(15, 52.2)
        strokeStyle(P.heroInkFine, 0.95)
        ctx.stroke()
        ctx.restore()

        // 2. Feet tucked in flight
        if flying {
            ctx.beginPath()
            ctx.moveTo(55.5, 49)
            ctx.lineTo(53.5, 52.6)
            ctx.moveTo(60, 49.4)
            ctx.lineTo(59, 53)
            strokeStyle(P.heroInk, 1.15)
            ctx.stroke()
        }

        // 3. The plump body and round head (piquito.net's paths)
        ctx.beginPath()
        ctx.moveTo(76, 27)
        ctx.bezierCurveTo(76, 20.5, 71.5, 16, 66, 16)
        ctx.bezierCurveTo(60.5, 16, 56.5, 19.5, 56, 24.5)
        ctx.bezierCurveTo(50, 27, 43, 32, 37.5, 38)
        ctx.bezierCurveTo(36, 41, 37, 44, 40, 45.5)
        ctx.bezierCurveTo(48, 50.5, 62, 50.5, 69, 43.5)
        ctx.bezierCurveTo(74, 39, 76, 33.5, 76, 27)
        ctx.closePath()
        ctx.fillStyle = P.birdBody
        ctx.fill()
        strokeStyle(P.heroInk, 1.35)
        ctx.stroke()

        // 4. The scalloped wing
        if flying {
            let f = clamp(flap, -1, 1)
            let k = (f + 1) * 0.5
            let tipX = lerp(47, 40.5, k)
            let tipY = lerp(55.5, 4.5, k)
            let c1x = lerp(58, 58.5, k)
            let c1y = lerp(42, 16, k)
            let c2x = lerp(52, 51, k)
            let c2y = lerp(52, 8.5, k)

            let s1x = 44.0
            let s1y = lerp(50.5, 11.5, k)
            let s2x = lerp(48.5, 48, k)
            let s2y = lerp(44.5, 18, k)
            let s3x = lerp(52.5, 52, k)
            let s3y = lerp(38, 24, k)
            let endX = 55.0
            let endY = lerp(32.5, 29.5, k)
            let scOff = f >= 0 ? -2.2 : 2.2

            ctx.beginPath()
            ctx.moveTo(61.5, 25)
            ctx.bezierCurveTo(c1x, c1y, c2x, c2y, tipX, tipY)
            ctx.quadraticCurveTo(tipX - 0.5, (tipY + s1y) * 0.5 - scOff * 0.5, s1x, s1y)
            ctx.quadraticCurveTo(s1x, (s1y + s2y) * 0.5 - scOff * 0.4, s2x, s2y)
            ctx.quadraticCurveTo(s2x + 0.5, (s2y + s3y) * 0.5 - scOff * 0.3, s3x, s3y)
            ctx.quadraticCurveTo(s3x + 0.5, (s3y + endY) * 0.5, endX, endY)
            ctx.fillStyle = P.birdWing
            ctx.fill()
            strokeStyle(P.heroInk, 1.35)
            ctx.stroke()

            ctx.beginPath()
            ctx.moveTo(lerp(50, 46, k), lerp(48, 9, k))
            ctx.bezierCurveTo(
                lerp(53, 50, k), lerp(42, 11.5, k), lerp(55.5, 54, k), lerp(36, 15, k),
                lerp(57, 56.5, k), lerp(31, 19, k))
            strokeStyle(P.heroInkFine, 0.95)
            ctx.stroke()
        } else {
            let flutter = sin(S.t * 36) * b.wingFlutter * 0.28
            ctx.save()
            ctx.translate(60, 29)
            ctx.rotate(-flutter)
            ctx.translate(-60, -29)
            ctx.beginPath()
            ctx.moveTo(61.5, 29)
            ctx.bezierCurveTo(54, 29.5, 45.5, 34, 41, 41)
            ctx.quadraticCurveTo(44.5, 43.2, 47.5, 41.2)
            ctx.quadraticCurveTo(51, 43.4, 54, 40.4)
            ctx.quadraticCurveTo(57.8, 41.6, 60.5, 37.5)
            ctx.fillStyle = P.birdWing
            ctx.fill()
            strokeStyle(P.heroInk, 1.3)
            ctx.stroke()

            ctx.beginPath()
            ctx.moveTo(45.5, 38.6)
            ctx.quadraticCurveTo(51, 35.5, 57, 33.2)
            strokeStyle(P.heroInkFine, 0.9)
            ctx.stroke()
            ctx.restore()
        }

        // 5. The face, turned back a little when perched so that the head
        //    stays level
        ctx.save()
        ctx.translate(66, 26)
        ctx.rotate(flying ? 0 : 0.16 + b.headTilt)
        ctx.translate(-66, -26)

        drawBeakAt(76, 26, b.beakOpen)

        let ex = 69.8 + (flying ? 0 : b.gazeX * 1.1)
        let ey = 24.6 + (flying ? 0 : b.gazeY * 0.9)
        if b.blinkDur > 0 {
            ctx.beginPath()
            ctx.arc(ex, ey + 0.4, 1.9, 0.12 * .pi, 0.88 * .pi)
            strokeStyle(P.heroInk, 1.25)
            ctx.stroke()
        } else {
            ctx.beginPath()
            ctx.arc(ex, ey, 1.8, 0, .pi * 2)
            ctx.fillStyle = P.heroInk
            ctx.fill()
            ctx.beginPath()
            ctx.arc(ex + 0.5, ey - 0.6, 0.52, 0, .pi * 2)
            ctx.fillStyle = P.surface
            ctx.fill()
        }

        ctx.beginPath()
        ctx.ellipse(72.6, 33.4, 1.75, 1.4, 0, 0, .pi * 2)
        ctx.fillStyle = P.plumePress
        ctx.fill()

        ctx.restore()
    }

    // ------------------------------------------ drawing: the chirp, and marks --

    private func drawChirpBubble() {
        guard let cb = S.chirpBubble else { return }
        let u = clamp(cb.age / cb.dur, 0, 1)
        let pop = easeOutBack(clamp(u / 0.16, 0, 1))
        let fade = u > 0.72 ? 1 - smoothstep((u - 0.72) / 0.28) : 1
        let rise = u * 9

        let bx = clamp(cb.x, S.cam.actLeft + 26, S.cam.actRight - 26)
        let by = clamp(cb.y - rise, S.cam.visTop + 20, 178)

        ctx.save()
        ctx.globalAlpha = fade
        ctx.translate(bx, by)
        ctx.scale(pop, pop)

        let bw = 29.0
        let bh = 18.0
        let r = 7.0
        ctx.beginPath()
        ctx.moveTo(-bw * 0.5 + r, -bh * 0.5)
        ctx.lineTo(bw * 0.5 - r, -bh * 0.5)
        ctx.quadraticCurveTo(bw * 0.5, -bh * 0.5, bw * 0.5, -bh * 0.5 + r)
        ctx.lineTo(bw * 0.5, bh * 0.5 - r)
        ctx.quadraticCurveTo(bw * 0.5, bh * 0.5, bw * 0.5 - r, bh * 0.5)
        if cb.dir < 0 {
            ctx.lineTo(7, bh * 0.5)
            ctx.lineTo(10, bh * 0.5 + 4.2)
            ctx.lineTo(3, bh * 0.5)
        } else {
            ctx.lineTo(-3, bh * 0.5)
            ctx.lineTo(-10, bh * 0.5 + 4.2)
            ctx.lineTo(-7, bh * 0.5)
        }
        ctx.lineTo(-bw * 0.5 + r, bh * 0.5)
        ctx.quadraticCurveTo(-bw * 0.5, bh * 0.5, -bw * 0.5, bh * 0.5 - r)
        ctx.lineTo(-bw * 0.5, -bh * 0.5 + r)
        ctx.quadraticCurveTo(-bw * 0.5, -bh * 0.5, -bw * 0.5 + r, -bh * 0.5)
        ctx.closePath()
        ctx.fillStyle = P.bubbleFill
        ctx.fill()
        strokeStyle(P.heroInk, 1.25)
        ctx.stroke()

        // Piquito's four waveform bars and the beak's dot, moving inside it
        let baseH = [4.2, 7.6, 10.2, 6.2]
        for i in 0..<4 {
            let wave = 0.55 + 0.45 * abs(sin(cb.age * 11 + Double(i) * 1.35 + cb.seed))
            let h = baseH[i] * wave
            let x = -8.5 + Double(i) * 4.4
            ctx.beginPath()
            ctx.moveTo(x, -h * 0.5)
            ctx.lineTo(x, h * 0.5)
            strokeStyle(P.heroInk, 1.9)
            ctx.stroke()
        }
        ctx.fillStyle = P.beak
        ctx.fillRect(8.1, -1.4, 2.8, 2.8)

        ctx.restore()
    }

    private func drawParticles() {
        for lf in S.leaves {
            let alpha = lf.age > lf.dur - 0.8 ? clamp((lf.dur - lf.age) / 0.8, 0, 1) : 1
            ctx.save()
            ctx.globalAlpha = alpha
            drawLeaf(lf.x, lf.y, lf.rot, lf.size / 7.5)
            ctx.restore()
        }

        for pl in S.pollen {
            let alpha = clamp(1 - pl.age / pl.dur, 0, 1) * 0.85
            ctx.beginPath()
            ctx.arc(pl.x, pl.y, pl.r, 0, .pi * 2)
            ctx.fillStyle = rgbaHex(P.beak, alpha)
            ctx.fill()
        }

        for rp in S.ripples {
            let u = clamp(rp.age / rp.dur, 0, 1)
            let alpha = (1 - u) * 0.45
            ctx.beginPath()
            ctx.arc(rp.x, rp.y, 6 + easeOutCubic(u) * 20, 0, .pi * 2)
            strokeStyle(rgbaHex(P.inkMuted, alpha), 1.15)
            ctx.stroke()
        }
    }

    // ---------------------------------------------------------------- render --

    /// A frame in a view w by h points. The camera works in points as the
    /// desktop's in pixels: only the stage's shape decides what is in view.
    fileprivate func draw(_ cg: CGContext, _ w: Double, _ h: Double) {
        if w < 2 || h < 2 { return }

        computeCamera(w, h)

        ctx = Ctx(cg)
        ctx.save()
        ctx.fillStyle = P.surface
        ctx.fillRect(0, 0, w, h)

        ctx.translate(S.cam.ox, S.cam.oy)
        ctx.scale(S.cam.scale, S.cam.scale)

        drawSkyElements()
        drawMeadow()
        drawTree()
        drawFlightTrail()
        drawFlowers()
        drawBirdhouse()
        drawBird()
        drawBug()
        drawParticles()
        drawChirpBubble()

        ctx.restore()
        ctx = nil
    }

    fileprivate func settleRestingScene() {
        let b = S.bird
        b.perch = .perch
        b.x = PERCHES.perch.x
        b.y = PERCHES.perch.y
        b.facing = PERCHES.perch.facing
        b.pitch = 0
        b.hopY = 0
        b.squashX = 1
        b.squashY = 1
        b.beakOpen = 0
        b.state = .idle
        b.stateAge = 0
        b.actionsDone = 1
        b.nextActionTimer = randRange(3.2, 4.8)
        b.flight = nil
        b.hop = nil
        b.queuedAction = nil
        b.peekDepth = 0
        S.chirpBubble = nil
        S.trails = []
        S.staticTrail = true
        S.bug.x = 212
        S.bug.y = 156
        S.bug.history = []
    }

    // ----------------------------------------------------------- interaction --

    /// Whether a finger's path, in the stage's points, is an L: from the
    /// tree's top down to the ground, and along it to the flowers. It opens
    /// Select language (AppLanguage), which a phone with no keyboard has no
    /// other way to. A straight line across the garden is none, nor is a
    /// scroll, which ends where it goes down.
    fileprivate func drewL(_ path: [CGPoint]) -> Bool {
        let p = path.map { screenToWorld($0.x, $0.y) }
        guard let turn = p.firstIndex(where: { $0.y >= TREE.baseY - 30 }), turn > 0 else {
            return false
        }
        return p[0].y <= 130
            && p[..<turn].allSatisfy { abs($0.x - TREE.x) <= 60 }
            && p[turn...].allSatisfy { $0.y >= TREE.baseY - 45 }
            && p[p.count - 1].x >= FLOWERS[0].x - 30
    }

    fileprivate func handleTap(_ worldX: Double, _ worldY: Double) {
        if isCalmNow() { return }
        let b = S.bird
        b.introDone = true
        // room after a tap before the bird's next move of its own
        b.nextActionTimer = max(b.nextActionTimer, randRange(5.5, 8.5))
        spawnRipple(worldX, worldY)

        let birdDist = hypot(worldX - b.x, worldY - (b.y - 16))
        if birdDist < 34 && b.state != .peekIn {
            chirpAsked()
            return
        }

        if hypot(worldX - S.bug.x, worldY - S.bug.y) < 24 {
            spookBug(worldX, worldY)
            return
        }

        if worldX >= HOUSE.eaveLeft && worldX <= HOUSE.eaveRight
            && worldY >= HOUSE.roofPeakY - 6 && worldY <= HOUSE.wallBottom + 10
        {
            S.houseVel += 4.2
            if b.state == .peekIn {
                b.stateAge = b.stateDur
            } else if b.perch == .perch && b.state == .idle {
                startPeekHouse()
            } else if b.state != .fly {
                startFlightTo(worldY < HOUSE.wallTop ? .roof : .perch, forceLoop: true)
            }
            return
        }

        for fl in FLOWERS {
            let fx = fl.x + fl.lean
            let fy = fl.baseY - fl.height
            if hypot(worldX - fx, worldY - fy) < 28 {
                fl.vel += 3.0
                spawnPollen(fx, fy, 4)
                S.bug.targetX = fx
                S.bug.targetY = fy - 12
                S.bug.holdTimer = 2.0
                if b.state == .idle { startPeckFlower() }
                return
            }
        }

        if worldX >= TREE.x - 44 && worldX <= TREE.x + 58 && worldY >= 54 && worldY <= TREE.baseY {
            S.treeVel += 0.9
            spawnLeaves(3, TREE.x + 12, 92)
            if b.state == .idle && b.perch != .branch && availablePerches().contains(.branch) {
                startFlightTo(.branch, forceLoop: rand() < 0.5)
            }
            return
        }

        let skyY = 44 - S.cam.skyLift
        if hypot(worldX - 196, worldY - skyY) < 28 {
            S.sunPulse = 1
            triggerBreeze()
            return
        }

        if b.state == .idle || b.state == .chirp {
            let perches = availablePerches()
            var best = perches[0]
            var bestD = Double.infinity
            for k in perches {
                let d = hypot(PERCHES[k].x - worldX, PERCHES[k].y - worldY)
                if d < bestD {
                    bestD = d
                    best = k
                }
            }
            if best == b.perch {
                chirpAsked()
            } else {
                startFlightTo(best, forceLoop: rand() < 0.55)
            }
        }
    }

    // ------------------------------------------------------------ public API --

    /// mascot.js's step(seconds) after a first draw at this size (-still)
    fileprivate func prime(
        _ w: Double, _ h: Double, _ seconds: Double, _ stepDt: Double = 1.0 / 60
    ) {
        computeCamera(w, h)
        var rem = seconds
        while rem > 0 {
            let dt = min(stepDt, rem)
            update(dt)
            rem -= dt
        }
    }
}

// ---------------------------------------------------------------------- Ctx --

/// The canvas 2D calls mascot.js makes, over Core Graphics, so that each
/// drawing function reads as its counterpart there. As a canvas's, the path
/// lasts until the next beginPath (Core Graphics' own is spent by a fill, and
/// mascot.js fills and strokes one path), and save and restore keep the
/// styles with the transform and clip. A canvas's arc is anticlockwise when
/// its angle falls, as Core Graphics' "clockwise" one is in its unflipped
/// space: the flag passes through as it is.
private final class Ctx {
    private struct Radial {
        var x0: Double
        var y0: Double
        var r0: Double
        var x1: Double
        var y1: Double
        var r1: Double
        var gradient: CGGradient
    }

    private struct Style {
        var fill: CGColor
        var gradient: Radial?
        var stroke: CGColor
        var lineWidth = 1.0
        var lineCap = CGLineCap.butt
        var lineJoin = CGLineJoin.miter
        var dash: [CGFloat] = []
        var alpha = 1.0
    }

    private let cg: CGContext
    private var path = CGMutablePath()
    // a canvas's defaults: black, one unit wide, butt ends and mitred joins
    private var style = Style(
        fill: CGColor(gray: 0, alpha: 1), stroke: CGColor(gray: 0, alpha: 1))
    private var saved: [Style] = []
    private static let srgb = CGColorSpace(name: CGColorSpace.sRGB)!

    init(_ cg: CGContext) { self.cg = cg }

    var fillStyle: CGColor {
        get { style.fill }
        set {
            style.fill = newValue
            style.gradient = nil
        }
    }
    var strokeStyle: CGColor {
        get { style.stroke }
        set { style.stroke = newValue }
    }
    var lineWidth: Double {
        get { style.lineWidth }
        set { style.lineWidth = newValue }
    }
    var lineCap: CGLineCap {
        get { style.lineCap }
        set { style.lineCap = newValue }
    }
    var lineJoin: CGLineJoin {
        get { style.lineJoin }
        set { style.lineJoin = newValue }
    }
    var globalAlpha: Double {
        get { style.alpha }
        set {
            style.alpha = newValue
            cg.setAlpha(newValue)
        }
    }

    /// createRadialGradient with its stops, as the fill
    func setRadialGradient(
        _ x0: Double, _ y0: Double, _ r0: Double, _ x1: Double, _ y1: Double, _ r1: Double,
        _ stops: [(Double, CGColor)]
    ) {
        guard
            let g = CGGradient(
                colorsSpace: Ctx.srgb, colors: stops.map { $0.1 } as CFArray,
                locations: stops.map { CGFloat($0.0) })
        else { return }
        style.gradient = Radial(x0: x0, y0: y0, r0: r0, x1: x1, y1: y1, r1: r1, gradient: g)
    }

    func setLineDash(_ d: [Double]) { style.dash = d.map { CGFloat($0) } }

    func save() {
        saved.append(style)
        cg.saveGState()
    }

    func restore() {
        guard let s = saved.popLast() else { return }
        style = s
        cg.restoreGState()
    }

    func translate(_ x: Double, _ y: Double) { cg.translateBy(x: x, y: y) }
    func rotate(_ a: Double) { cg.rotate(by: a) }
    func scale(_ x: Double, _ y: Double) { cg.scaleBy(x: x, y: y) }

    func beginPath() { path = CGMutablePath() }
    func closePath() { path.closeSubpath() }
    func moveTo(_ x: Double, _ y: Double) { path.move(to: CGPoint(x: x, y: y)) }

    func lineTo(_ x: Double, _ y: Double) {
        // a canvas's lineTo with no point yet moves there
        if path.isEmpty { moveTo(x, y) } else { path.addLine(to: CGPoint(x: x, y: y)) }
    }

    func quadraticCurveTo(_ cpx: Double, _ cpy: Double, _ x: Double, _ y: Double) {
        path.addQuadCurve(to: CGPoint(x: x, y: y), control: CGPoint(x: cpx, y: cpy))
    }

    func bezierCurveTo(
        _ c1x: Double, _ c1y: Double, _ c2x: Double, _ c2y: Double, _ x: Double, _ y: Double
    ) {
        path.addCurve(
            to: CGPoint(x: x, y: y), control1: CGPoint(x: c1x, y: c1y),
            control2: CGPoint(x: c2x, y: c2y))
    }

    func arc(
        _ x: Double, _ y: Double, _ r: Double, _ a0: Double, _ a1: Double,
        _ anticlockwise: Bool = false
    ) {
        path.addArc(
            center: CGPoint(x: x, y: y), radius: r, startAngle: a0, endAngle: a1,
            clockwise: anticlockwise)
    }

    /// a whole ellipse, as each of mascot.js's is (a0 0, a1 2π)
    func ellipse(
        _ x: Double, _ y: Double, _ rx: Double, _ ry: Double, _ rotation: Double, _ a0: Double,
        _ a1: Double
    ) {
        path.addEllipse(
            in: CGRect(x: -rx, y: -ry, width: rx * 2, height: ry * 2),
            transform: CGAffineTransform(translationX: x, y: y).rotated(by: rotation))
    }

    func rect(_ x: Double, _ y: Double, _ w: Double, _ h: Double) {
        path.addRect(CGRect(x: x, y: y, width: w, height: h))
    }

    func fill() {
        if let g = style.gradient {
            cg.saveGState()
            cg.addPath(path)
            cg.clip()
            // a canvas paints the first stop's colour inside the start
            // circle and the last's past the end one
            cg.drawRadialGradient(
                g.gradient, startCenter: CGPoint(x: g.x0, y: g.y0), startRadius: g.r0,
                endCenter: CGPoint(x: g.x1, y: g.y1), endRadius: g.r1,
                options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
            cg.restoreGState()
        } else {
            cg.addPath(path)
            cg.setFillColor(style.fill)
            cg.fillPath()
        }
    }

    func stroke() {
        cg.addPath(path)
        cg.setStrokeColor(style.stroke)
        cg.setLineWidth(style.lineWidth)
        cg.setLineCap(style.lineCap)
        cg.setLineJoin(style.lineJoin)
        cg.setLineDash(phase: 0, lengths: style.dash)
        cg.strokePath()
    }

    func clip() {
        cg.addPath(path)
        cg.clip()
    }

    func fillRect(_ x: Double, _ y: Double, _ w: Double, _ h: Double) {
        cg.setFillColor(style.fill)
        cg.fill(CGRect(x: x, y: y, width: w, height: h))
    }
}
