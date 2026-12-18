import SwiftUI

/// A speed as the desktop writes it: 0.75×, 1×, 1.5× (app.js, speedMenu).
func rateWord(_ s: Double) -> String {
    (s == s.rounded(.down) ? String(Int(s)) : String(s)) + "×"
}

/// The strip's text, all of it term-ink (app.css, .pk-tstamp).
private let tstamp = PkType.stamp.font(13)

/// The file's strip, on term in both themes (app.css, .pk-strip; Android's
/// Strip.kt): play, the speed under it on the times' line, or at work the
/// progress in play's place and size; the waveform the rest of the width;
/// under it a search's ticks, then the time, which chooses how times are
/// written, and the length. At work the waveform fills as the transcript
/// does, and the time's place says the step or the pace. A transcript whose
/// recording doesn't play has no play, and why in the times' place.
///
/// A touch screen's strip, as Android's for a finger: play 48 across, no
/// speaker or slider, as the volume buttons set the level, and a drag on the
/// waveform moves the playhead with the thumb, seeking where it lets go.
///
/// With speakers, the speaker bar over the waveform (Who.swift, SpeakerBar).
/// The strip is one height with the bar or without
/// (turning speakers on moved the switch out from under the pointer that had
/// turned it on): the bar has the lane's top 18, and without it the
/// waveform reaches up into them, 82 tall to the bar's 64 (74 and 56 with
/// ticks). Play and the ring keep to the waveform's middle, so they move 9
/// with it, in the desktop's 0.15 s (app.css, #strip.spk). While the
/// speakers of a transcript from before are found (heard), the ring in
/// play's place and the waveform filling, as while it was transcribed.
struct Strip: View {
    let review: Bool
    /// at work, the time's place: the step, or the pace
    let left: String
    /// In review, words in the time's place while the player is still: the
    /// speakers being recognized (Voices.hearing).
    var note: String? = nil
    var why: String?
    var locate: (() -> Void)?
    let hits: [Hit]
    let tickAt: Int
    let onTick: (Int) -> Void
    let seek: (Double) -> Void
    /// while the speakers are found, how much of the recording the diarizer
    /// has heard, 0 to 1
    var heard: Double? = nil
    /// the speaker bar, where the speakers show
    var bar: Bar? = nil
    /// each place a finger dragging the playhead has it, 0 to 1, until it lets go
    var onScrub: ((Double) -> Void)? = nil
    @State private var scrub: Double?

    /// What the speaker bar draws: the turns, or while the speakers are
    /// found the stretches heard so far, up to upto seconds.
    struct Bar {
        let stretches: [Stretch]
        let upto: Double
        let finding: Bool
        /// one speaker found, their turns at their own times (SpeakerBar.exact)
        var exact = false
    }
    /// the recording still not ready to play, a moment after it was asked for
    @State private var waited = false

    var body: some View {
        let t = Transcriber.shared
        let player = Player.shared
        let silent = review && why != nil
        let duration = t.duration
        let ticks = review && duration > 0 ? hits.map { $0.time / duration } : []
        let lead: CGFloat = bar != nil ? 18 : 0
        let wave: CGFloat = (ticks.isEmpty ? 64 : 56) + 18 - lead
        let gap: CGFloat = ticks.isEmpty ? 3 : 7
        let done = heard ?? t.done
        let at = scrub ?? (review ? (duration > 0 ? player.position / duration : 0) : done)
        // one gutter before play, between it and the waveform and after the
        // waveform (16, 24 and 16 read as uneven): 20,
        // where the speed under play keeps about 9 from the time's
        HStack(alignment: .top, spacing: 20) {
            if review && !silent {
                VStack {
                    Button {
                        player.toggle()
                    } label: {
                        Group {
                            if waited {
                                ProgressView().tint(Pk.termInk)
                            } else {
                                (player.playing ? PkIcon.pause : PkIcon.play)
                                    .opacity(player.ready ? 1 : 0.45)
                            }
                        }
                        .frame(width: 24, height: 24)
                        .foregroundStyle(Pk.termInk)
                        .frame(width: 48, height: 48)
                        .background(
                            Pk.termLine, in: RoundedRectangle(cornerRadius: Radius.radiusUi))
                    }
                    .buttonStyle(.plain)
                    .disabled(!player.ready)
                    // Space with a keyboard, as the desktop's (app.js); a
                    // field being typed in keeps its spaces
                    .keyboardShortcut(.space, modifiers: [])
                    .accessibilityLabel(
                        L(waited ? "play_preparing" : player.playing ? "pause" : "play")
                    )
                    // a recording not yet ready a moment after it's asked
                    // for spins in the button: iOS reads a long FLAC through
                    // for exact seeks first (Player.load): AliceBench's 12
                    // chapters as one FLAC (2:58:51) took 5.05 s from load to
                    // ready on the iPhone 16e (Player's traces, 2026-11-02),
                    // where a dim button alone looked hung (Peter); a short
                    // file's wait is over before it would show
                    .task(id: player.ready) {
                        waited = false
                        guard !player.ready else { return }
                        try? await Task.sleep(for: .milliseconds(300))
                        if !Task.isCancelled && !player.ready { waited = true }
                    }
                    Spacer(minLength: 0)
                    SpeedMenu().disabled(!player.ready).opacity(player.ready ? 1 : 0.45)
                }
                .padding(.top, lead + (wave - 48) / 2)
            } else if !review {
                Ring(done: done).padding(.top, lead + (wave - 48) / 2)
            }
            VStack(spacing: gap) {
                GeometryReader { g in
                    let x = { (v: DragGesture.Value) in
                        min(max(v.location.x / max(g.size.width, 1), 0), 1)
                    }
                    Waveform(peaks: t.peaks, seconds: duration, at: at, height: wave)
                        // to VoiceOver the waveform is the playhead's slider,
                        // Playback position, which a swipe up or down moves 5
                        // seconds (the desktop's arrows on it, app.js); drawn
                        // as it is. VoiceOver reads its value as it lands on
                        // it and after a swipe, not as the audio plays.
                        .accessibilityElement()
                        .accessibilityLabel(L("wave_position"))
                        .accessibilityValue(L("wave_at", spoken(player.position), spoken(duration)))
                        .accessibilityAdjustableAction { d in
                            guard player.ready, duration > 0 else { return }
                            let step = d == .increment ? 5.0 : d == .decrement ? -5.0 : 0
                            seek(min(max((player.position + step) / duration, 0), 1))
                        }
                        .accessibilityHidden(!review || silent || duration <= 0)
                        .opacity(review && !player.ready && !silent ? 0.45 : 1)
                        // the bar's place, a drag on which moves the playhead
                        // as one on the waveform does (app.css, #strip.spk)
                        .padding(.top, lead)
                        .contentShape(Rectangle())
                        .gesture(
                            review
                                ? DragGesture(minimumDistance: 0)
                                    .onChanged {
                                        scrub = x($0)
                                        onScrub?(x($0))
                                    }
                                    .onEnded { v in
                                        scrub = nil
                                        seek(x(v))
                                    } : nil)
                }
                .frame(height: wave + lead)
                // the bar in the lane's top 10, 8 over the waveform, fading in
                // and out as the waveform gives its place and takes it back
                .overlay(alignment: .top) {
                    if let bar, duration > 0 {
                        SpeakerBar(
                            stretches: bar.stretches, duration: duration, upto: bar.upto,
                            finding: bar.finding, exact: bar.exact
                        )
                        .allowsHitTesting(false)
                        .transition(.opacity)
                    }
                }
                Ticks(ticks: ticks, at: tickAt, onTick: onTick)
                    .frame(height: 18)
                if let why, silent {
                    HStack(spacing: 0) {
                        Text(why).lineLimit(2)
                        if let locate {
                            Text(" ·")
                            Button(L("play_locate"), action: locate).buttonStyle(.plain).padding(
                                .horizontal, 6)
                        }
                        Spacer(minLength: 0)
                    }
                    .font(tstamp)
                    .foregroundStyle(Pk.termInk)
                } else {
                    // the length under the time where the two don't fit on a
                    // line, still at the end: they name the waveform's ends
                    let time = Group {
                        if review, let note, !player.playing {
                            Text(note).font(tstamp).foregroundStyle(Pk.termInk)
                                .fixedSize(horizontal: false, vertical: true)
                        } else if review {
                            TimeMenu(
                                text: AppState.shared.base.with(duration: duration, video: t.fps)
                                    .at(scrub.map { $0 * duration } ?? player.position))
                        } else {
                            // whole, on two lines where one won't hold it: at AX2 on
                            // the iPhone SE it read "Loading the mod…" (the layout audit)
                            Text(left).font(tstamp).foregroundStyle(Pk.termInk)
                                .fixedSize(horizontal: false, vertical: true)
                        }
                    }
                    let length = Text(
                        duration > 0
                            ? AppState.shared.base.with(duration: duration, video: t.fps).length()
                            : ""
                    )
                    .font(tstamp)
                    .monospacedDigit()
                    .foregroundStyle(Pk.termInk)
                    .lineLimit(1)
                    ViewThatFits(in: .horizontal) {
                        HStack {
                            time
                            Spacer(minLength: 12)
                            length
                        }
                        // the length still at the end, under the waveform's end
                        VStack(alignment: .leading, spacing: 4) {
                            time
                            length.frame(maxWidth: .infinity, alignment: .trailing)
                        }
                    }
                }
            }
        }
        .animation(.easeInOut(duration: 0.15), value: bar != nil)
        // as tall as its lanes, play's column too, whose speed is then on
        // the times' line (Android's IntrinsicSize.Min)
        .fixedSize(horizontal: false, vertical: true)
        .padding(.horizontal, 20)
        .padding(.vertical, 12)
        .background(Pk.term, in: RoundedRectangle(cornerRadius: Radius.radiusUi))
    }
}

extension Timebase {
    func with(duration: Double, video: Double? = nil) -> Timebase {
        var b = self
        b.duration = duration
        if let video { b.video = video }
        return b
    }
}

/// The waveform the strip's width (ui/app.js, drawWave): bars 2 wide 1
/// apart, each the mean of the outline's slices under it, within the
/// outline's own range (range); the bars before the playhead in the played
/// color, the playhead the beak's, a point wider each side and alone
/// reaching the top. No outline yet: the empty strip's bars.
struct Waveform: View {
    let peaks: [UInt8]?
    /// the recording's length, for how long a stretch of it the range weighs
    let seconds: Double
    let at: Double
    var height: CGFloat = 64

    var body: some View {
        let range = Waveform.range(peaks, seconds)
        Canvas { ctx, size in
            let bar: CGFloat = 2
            let gap: CGFloat = 1
            let n = max(1, Int((size.width + gap) / (bar + gap)))
            let top = size.height
            let k = min(max(Int(at * Double(n)), 0), n - 1)
            for i in 0..<n {
                var v = 0.0
                if let peaks, !peaks.isEmpty {
                    let a = i * peaks.count / n
                    let b = max(a + 1, (i + 1) * peaks.count / n)
                    var sum = 0.0
                    for j in a..<b { sum += Double(peaks[j]) }
                    v = min(max((sum / Double(b - a) - range.0) / (range.1 - range.0), 0), 1)
                }
                let x = CGFloat(i) * (bar + gap)
                let h = 3 + (v * Double(top - 7)).rounded()
                let c = peaks == nil ? Pk.termLine : i < k ? Pk.wavePlayed : Pk.wave
                ctx.fill(
                    Path(CGRect(x: x, y: (top - h) / 2, width: bar, height: h)), with: .color(c))
            }
            // the playhead centred on its time, as a match's tick and a found
            // speaker's turn are (SpeakerBar, exact): on the bar it fell in, from
            // that bar's edge, it stood up to 1.5 off the tick of the same time
            // (Peter, Android's on the S25, 2026-11-18)
            let w = bar + 2 * gap
            let x = min(max(CGFloat(at) * size.width, w / 2), size.width - w / 2)
            ctx.fill(Path(CGRect(x: x - w / 2, y: 0, width: w, height: top)), with: .color(Pk.beak))
        }
        .frame(height: height)
        .accessibilityHidden(true)
    }

    /// The last outline's range, which a body drawn at each move of the
    /// playhead would otherwise work out again every time.
    @MainActor private static var last: (peaks: [UInt8], seconds: Double, range: (Double, Double))?

    /// The outline's range as the desktop's (ui/app.js, rangeOf, which says
    /// why): its 10th percentile to its 99.5th, the floor 3 dB under the
    /// quietest stretch of a tenth of it or 5 minutes, by its median, where
    /// that is lower and not silence (more than 36 dB under the top). Of
    /// the part read so far, while a recording is read: the outline up to
    /// its last slice over 0, the ones still to come being 0, which held
    /// the floor at 0 and the bars near the top until nine tenths were read
    /// (Peter's iPhone, 2026-12-05).
    @MainActor private static func range(_ all: [UInt8]?, _ seconds: Double) -> (Double, Double) {
        guard let all, !all.isEmpty else { return (0, 255) }
        if let last, last.seconds == seconds, last.peaks == all { return last.range }
        guard let end = all.lastIndex(where: { $0 > 0 }) else { return (0, 255) }
        let peaks = Array(all[...end])
        let part = seconds * Double(peaks.count) / Double(all.count)
        let s = peaks.sorted()
        var lo = Double(s[Int(Double(s.count) * 0.1)])
        let hi = Double(s[min(s.count - 1, Int(Double(s.count) * 0.995))])
        let n = peaks.count
        let half = Int(max(Double(n) / 20, part > 0 ? 150 * Double(n) / part : 0))
        var c = half
        while half > 0 && 2 * half < n && c + half <= n {
            let median = Double(peaks[(c - half)..<(c + half)].sorted()[half])
            if median > 64 { lo = min(lo, median - 16) }
            c += max(1, half / 5)
        }
        let range = (lo, max(hi, lo + 16))
        last = (all, seconds, range)
        return range
    }
}

/// A search's ticks in the lane under the waveform (app.css, .pk-ticks):
/// each match at its word's time, 2 wide in plume; the current one term-ink,
/// 3 wide and longer each way. A tap goes to the nearest tick within 16.
private struct Ticks: View {
    let ticks: [Double]
    let at: Int
    let onTick: (Int) -> Void

    var body: some View {
        GeometryReader { g in
            Canvas { ctx, size in
                for (k, t) in ticks.enumerated() where k != at {
                    ctx.fill(
                        Path(
                            CGRect(x: t * size.width - 1, y: 3, width: 2, height: size.height - 6)),
                        with: .color(Pk.plume))
                }
                if at >= 0 && at < ticks.count {
                    ctx.fill(
                        Path(
                            CGRect(
                                x: ticks[at] * size.width - 1.5, y: 0, width: 3, height: size.height
                            )),
                        with: .color(Pk.termInk))
                }
            }
            .contentShape(Rectangle())
            .onTapGesture { p in
                guard
                    let k = ticks.indices.min(by: {
                        abs(ticks[$0] * g.size.width - p.x) < abs(ticks[$1] * g.size.width - p.x)
                    }),
                    abs(ticks[k] * g.size.width - p.x) <= 16
                else { return }
                onTick(k)
            }
        }
    }
}

/// The progress, in play's place and size: a ring that fills with the
/// waveform's played color from the top, and the percent inside it
/// (app.css, .pk-prog).
private struct Ring: View {
    let done: Double
    @ScaledMetric(relativeTo: .caption2) private var label: CGFloat = 11

    /// the size at which "100%" fills the ring's 42 inside, 3 clear each side
    private static let full: CGFloat = {
        let font = UIFont(name: PkType.figure.face, size: 11) ?? .systemFont(ofSize: 11)
        return 11 * 36 / ("100%" as NSString).size(withAttributes: [.font: font]).width
    }()

    var body: some View {
        let d = min(max(done, 0), 1)
        ZStack {
            RoundedRectangle(cornerRadius: Radius.radiusUi).fill(Pk.termLine)
            RoundedRectangle(cornerRadius: Radius.radiusUi)
                .fill(
                    AngularGradient(
                        stops: [
                            .init(color: Pk.wavePlayed, location: 0),
                            .init(color: Pk.wavePlayed, location: d),
                            .init(color: .clear, location: d), .init(color: .clear, location: 1),
                        ],
                        center: .center, startAngle: .degrees(-90), endAngle: .degrees(270)))
            RoundedRectangle(cornerRadius: Radius.radiusUi - 3).fill(Pk.term).padding(3)
            // the ring's own label, growing with the text size until "100%"
            // fills the ring, which it never outgrows (as Android's)
            Text(verbatim: "\(percent(d))%")
                .font(.custom(PkType.figure.face, fixedSize: min(label, Ring.full)))
                .monospacedDigit()
                .foregroundStyle(Pk.termInk)
        }
        .frame(width: 48, height: 48)
        .accessibilityElement()
        .accessibilityValue("\(percent(d))%")
    }
}

/// The speed, a button on the times' line (app.css, .pk-speed), on
/// term-line when it isn't 1×; its menu the speeds, and Slower and Faster.
private struct SpeedMenu: View {
    var body: some View {
        let p = Player.shared
        Menu {
            Picker(L("speed_group"), selection: Binding(get: { p.speed }, set: { p.setSpeed($0) }))
            {
                ForEach(Player.speeds, id: \.self) { Text(rateWord($0)).tag($0) }
            }
            Divider()
            Button(L("speed_slower")) { step(-1) }
            Button(L("speed_faster")) { step(1) }
        } label: {
            Text(rateWord(p.speed))
                .font(tstamp)
                .foregroundStyle(Pk.termInk)
                .padding(6)
                .background(
                    p.speed != 1 ? Pk.termLine : .clear,
                    in: RoundedRectangle(cornerRadius: Radius.radiusSm)
                )
                // 44 to a finger round its 16 of words (HIG's least; it was 28)
                .contentShape(Rectangle().inset(by: -8))
        }
        .padding(-6)
        .accessibilityLabel(L("speed_label", rateWord(p.speed).dropLast()))
    }

    private func step(_ d: Int) {
        let s = Player.speeds
        let i = s.firstIndex(of: Player.shared.speed) ?? 1
        Player.shared.setSpeed(s[min(max(i + d, 0), s.count - 1)])
    }
}

/// The time, a button on the times' line, where the times' format is chosen
/// (app.js, timeMenu): seconds and hundredths, or frames, and under Frames
/// the rates, a video's own first.
private struct TimeMenu: View {
    let text: String

    var body: some View {
        let s = AppState.shared
        let t = Transcriber.shared
        let base = s.base.with(duration: t.duration, video: t.fps)
        let now = Player.shared.position
        Menu {
            // toggles, as the model menu's (Setup): a checkmark label lost its
            // check at AX sizes (the iOS sweep, 2026-12-07)
            Toggle(isOn: Binding(get: { !base.frames }, set: { if $0 { s.base.frames = false } })) {
                Text(L("times_seconds"))
                Text(stamp(now, base.duration))
            }
            Toggle(isOn: Binding(get: { base.frames }, set: { if $0 { s.base.frames = true } })) {
                Text(L("times_frames"))
                Text(
                    L(
                        base.own ? "times_frames_at_video" : "times_frames_at",
                        timecode(now, base.rate), rateLabel(base.rate)))
            }
            Menu(L("times_rates")) {
                if base.video > 0 {
                    Button(L("times_video_rate", rateLabel(base.video))) {
                        s.base.frames = true
                        s.base.videoRate = true
                    }
                }
                ForEach(rates, id: \.self) { r in
                    Button(rateLabel(r)) {
                        s.base.frames = true
                        s.base.fps = r
                        if base.video > 0 { s.base.videoRate = false }
                    }
                }
            }
        } label: {
            Text(text)
                .font(tstamp)
                .monospacedDigit()
                .foregroundStyle(Pk.termInk)
                .lineLimit(1)
                .padding(6)
                // 44 tall to a finger (it was 28)
                .contentShape(Rectangle().inset(by: -8))
        }
        .padding(-6)
        // its time in words, and after it what it is for: its label was
        // "Seconds or frames", and never the time; the time's digits, which
        // Apple's accessibility audit found not human-readable, are on the
        // screen
        .accessibilityLabel(spoken(now))
        .accessibilityHint(L("times_tip"))
    }
}
