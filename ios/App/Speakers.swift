import Foundation
import UIKit

/// Who said what (PKT-27; the speakers design, page version 7, every call
/// Peter's of 2026-11-09), as the desktop's window and Android's app have it
/// (ui/app.js, speakers; Speakers.kt). A segment says its speaker, numbered
/// from 1 by first word as piquito-c numbers them, eight at most, the
/// diarizer's; a change of speaker ends a sentence, so a turn is a speaker's
/// segments in a row. The names are the file's own, speaker n's at n - 1, ""
/// for Speaker n; a speaker named is recognized in other recordings, and
/// named there (Voices). The start
/// screen's switch (on) alone decides whether a new transcription finds
/// them; the Speakers switch on a transcript finds, hides or shows that
/// transcript's alone (Transcriber.hidden), and every format shared or
/// copied has them while they show. The transcript
/// itself is Transcriber's; this changes its speakers and keeps them on the
/// recent list (Core.keepSpeakers).
@MainActor @Observable
final class Speakers {
    static let shared = Speakers()

    /// The diarizer's most, and the colors' (the tokens' speaker1 to speaker8).
    nonisolated static let most = 8

    /// The speaker models a build offers, a set (ios.rs, pkapp_diarizer; the
    /// model that tells speakers apart, and the one that recognizes them in
    /// other recordings): the first's file in the models folder, whether the
    /// whole set is here (have) or part of it (some: an update of the app
    /// added to the set), and the files still to download, bytes together,
    /// or the set's size once it is here.
    struct Offer: Decodable, Equatable {
        struct File: Decodable, Equatable {
            let file: String
            let bytes: Int64
            let url: String
        }
        let name: String
        let license: String
        let file: String
        let bytes: Int64
        let parts: [File]
        let kept: Int64
        let have: Bool
        let some: Bool

        /// the files to download, for URLSession (Downloader)
        var wanted: [Part] {
            parts.map { Part(file: $0.file, bytes: $0.bytes, sha256: "", url: URL(string: $0.url)) }
        }
    }

    /// The turn starting at segment from: its segments, from through to,
    /// its speaker, its times.
    struct Turn: Equatable {
        let from: Int
        let to: Int
        let speaker: Int
        let start: Double
        let end: Double
    }

    /// What an edit changed, for its toast's Undo to put back.
    struct Before {
        let segments: [Segment]
        let names: [String]
        let stretches: [Stretch]
    }

    /// A sentence a move made one again (rejoin): the sentence, its words
    /// from words on the ones joined to it, their speaker, and when, for its
    /// row to light them a moment (Sentence).
    struct Joined: Equatable {
        let seg: Segment
        let words: Int
        let speaker: Int
        let at: Date
    }

    /// The start screen's Speakers switch: whether a new transcription finds
    /// the speakers, a recording shared in from another app too. Off at first
    /// on a phone, where the speaker model takes as long again as the words
    /// or more (the S25: 54 to 57 s with, 20 to 28 s without, 2026-11-19);
    /// the desktop's is on. Nothing else turns it on or off, not the switch
    /// on a transcript nor the menu while one runs.
    private(set) var on = false
    /// The last move's sentence made one again, its row lit a moment; nil
    /// after an Undo.
    private(set) var joined: Joined?
    /// The speaker model this build offers, nil where none.
    private(set) var offer: Offer?
    /// Finding the speakers of a transcript from before (find).
    private(set) var finding = false
    /// Of its recording, how much the diarizer has heard while finding, 0
    /// to 1: the strip's ring.
    private(set) var heard = 0.0
    /// while finding: its recording is being read still, nothing of it
    /// heard (a video's audio takes seconds: 3 for ten minutes of one on
    /// an iPhone 16e), the strip's words then
    private(set) var reading = false
    /// While finding, the speaker bar so far: the stretches the diarizer has
    /// told apart, those ended and those going where it has got to, for the
    /// bar to fill in as they are heard.
    private(set) var growing: [Stretch] = []

    /// One diarizer at work at a time: a transcription's or a find's (with).
    nonisolated private static let working = NSLock()
    /// The recent list's writes of speakers, in the order they were made.
    /// and the saved speakers' reads and writes among them (Voices)
    nonisolated static let keeper = DispatchQueue(label: "net.piquito.app.speakers")

    private init() {}

    /// The start screen's switch as it was kept, and the offer as the
    /// models folder has it. The switch is off where the set is not whole,
    /// after an update of the app that added to it: turned on, it asks for
    /// what is missing ("they come as a set"). Not while
    /// a download of the set that a run before began goes on
    /// (Downloads.resumeAfterLaunch): that one was asked for.
    func load() {
        let d = UserDefaults.standard
        on = d.bool(forKey: "speakers")
        refresh()
        if on, let o = offer, !o.have, d.string(forKey: "downloading") != o.name { set(false) }
    }

    func set(_ value: Bool) {
        on = value
        UserDefaults.standard.set(value, forKey: "speakers")
    }

    /// The transcript's speakers hidden or shown again, kept with it.
    func hide(_ value: Bool) {
        Transcriber.shared.hide(value)
        keep()
    }

    /// The offer again, after a download or a delete.
    func refresh() {
        do {
            offer = try Core.diarizer()
        } catch {
            trace("the speaker model's offer: \(error.localizedDescription)")
            offer = nil
        }
    }

    /// The speaker model's file, where it is downloaded.
    var file: URL? {
        guard let o = offer, o.have else { return nil }
        return Store.models.appendingPathComponent(o.file)
    }

    /// The speaker model deleted for Manage models, or with part what a
    /// download of it that stopped kept, and what it said, if anything: that
    /// a transcription or a find has it (with), whose Delete is dimmed then,
    /// or that it failed. The names found already stay with their
    /// transcripts; either switch asks for the model again.
    func delete(part: Bool) -> String? {
        guard Speakers.working.try() else { return L("manage_speakers_busy") }
        var failed = false
        do {
            try Core.deleteDiarizer(part: part)
        } catch {
            trace("deleting the speaker model: \(error.localizedDescription)")
            failed = true
        }
        Speakers.working.unlock()
        if let o = offer { for p in o.parts { Downloader.shared.forget(p.file) } }
        refresh()
        return failed ? L("manage_cant_delete") : nil
    }

    /// block with a diarizer for the speaker model at file, loaded for it and
    /// let go after, one at a time, on the thread that calls it.
    nonisolated static func with<T>(_ file: URL, _ block: (Diarizer) throws -> T) throws -> T {
        working.lock()
        defer { working.unlock() }
        // the diarizer let go inside the lock, as its scope ends
        return try { () throws -> T in try block(try Diarizer(file: file)) }()
    }

    /// The speakers of segs, in the order they first speak: not "other"
    /// (0), a voice the held run kept from a number (libpiquito
    /// pk_held_others), who is no one to find, rename or give sentences to
    /// (PKT-49).
    static func present(_ segs: [Segment]) -> [Int] {
        var seen: [Int] = []
        for s in segs { if let n = s.speaker, n > 0, !seen.contains(n) { seen.append(n) } }
        return seen
    }

    /// Whether a numbered speaker is left with turn u given to Other: with
    /// none, no speakers show.
    static func leaves(_ segs: [Segment], _ u: Turn) -> Bool {
        segs.enumerated().contains { k, s in (s.speaker ?? 0) > 0 && (k < u.from || k > u.to) }
    }

    /// Speaker n's name: the one given, else Speaker n; 0's, Other: the
    /// voices the held run kept from a number, named at their turns as a
    /// speaker is and a choice in Who's speaking, but not one voice, so no
    /// one to find or rename (app.js, slotOf).
    nonisolated static func nameOf(_ names: [String], _ n: Int) -> String {
        if n == 0 { return L("speakers_other") }
        let given =
            n >= 1 && n <= names.count ? names[n - 1].trimmingCharacters(in: .whitespaces) : ""
        return given.isEmpty ? L("speakers_default", n) : given
    }

    /// Whether segment i starts a turn.
    static func turnStarts(_ segs: [Segment], _ i: Int) -> Bool {
        segs[i].speaker != nil && (i == 0 || segs[i - 1].speaker != segs[i].speaker)
    }

    static func turnAt(_ segs: [Segment], _ i: Int) -> Turn {
        let s = segs[i].speaker ?? 1
        var j = i
        while j + 1 < segs.count && segs[j + 1].speaker == s { j += 1 }
        return Turn(from: i, to: j, speaker: s, start: segs[i].start, end: segs[j].end)
    }

    /// New speaker's number: the lowest not in use, so that no two share a
    /// color; none past eight.
    static func fresh(_ present: [Int]) -> Int? { (1...most).first { !present.contains($0) } }

    /// The speaker already called v, other than s: renaming s to it joins
    /// the two.
    static func joinee(_ segs: [Segment], _ names: [String], _ s: Int, _ v: String) -> Int? {
        let v = v.trimmingCharacters(in: .whitespaces)
        return present(segs).first {
            $0 != s && nameOf(names, $0).caseInsensitiveCompare(v) == .orderedSame
        }
    }

    /// The transcript's speakers as an edit changes them (edit).
    private struct Draft {
        var segments: [Segment]
        var names: [String]
        var stretches: [Stretch]
    }

    /// Turn u given to speaker to, a new one where fresh: what it was
    /// before, for Undo; nil where it is that speaker's already.
    func move(_ u: Turn, to: Int, fresh: Bool) -> Before? {
        guard to != u.speaker else { return nil }
        var lit: Joined?
        let before = edit { d in
            if fresh { d.names = Speakers.named(d.names, to, "") }
            for k in u.from...u.to { d.segments[k] = d.segments[k].by(to) }
            d.stretches = Speakers.moved(d.stretches, u.speaker, to, u.start, u.end)
            if let (at, words) = Speakers.rejoin(&d.segments, u.from, u.to) {
                lit = Joined(seg: d.segments[at], words: words, speaker: to, at: Date())
            }
        }
        joined = lit
        return before
    }

    /// Speaker n's name as it was given, "" for none.
    static func given(_ names: [String], _ n: Int) -> String {
        n >= 1 && n <= names.count ? names[n - 1].trimmingCharacters(in: .whitespaces) : ""
    }

    /// Speaker s named v by hand, "" taking their name away (app.js,
    /// rename): a name of its own, or where v is another speaker's, the two
    /// joined, the other's number with what it was before for Undo. Nil
    /// where nothing changes. The name is theirs by hand then, not a
    /// recognized one, and the saved person of that name is told this voice
    /// is theirs (keep; voices.rs, renamed_by_hand): a join names the joined
    /// speaker first, which alone would have told no one.
    func rename(_ s: Int, _ v: String) -> (other: Int?, before: Before)? {
        let t = Transcriber.shared
        let name = v.trimmingCharacters(in: .whitespaces)
        if name.isEmpty && Speakers.given(t.names, s).isEmpty { return nil }
        let other = name.isEmpty ? nil : Speakers.joinee(t.segments, t.names, s, name)
        if other == nil && name == Speakers.nameOf(t.names, s) { return nil }
        Voices.shared.named(s)
        guard let other else {
            return (nil, edit { d in Speakers.nameAll(&d, s, name) })
        }
        return (
            other,
            edit { d in
                d.names = Speakers.named(d.names, s, Speakers.given(d.names, other))
                Speakers.join(&d, s, into: other)
            }
        )
    }

    /// Speaker s named v, and with them the speakers joined into them: those
    /// with no turn left who had s's name (app.js, nameAll). Told apart
    /// again, they would be a saved person's voice under a name the
    /// transcript no longer has.
    private static func nameAll(_ d: inout Draft, _ s: Int, _ v: String) {
        let old = given(d.names, s).lowercased()
        let here = present(d.segments)
        d.names = named(d.names, s, v)
        if old.isEmpty { return }
        for k in d.names.indices
        where !here.contains(k + 1) && given(d.names, k + 1).lowercased() == old {
            d.names[k] = v
        }
    }

    /// Speaker s's turns given to speaker other: the two are one.
    private static func join(_ d: inout Draft, _ s: Int, into other: Int) {
        let changed = d.segments.indices.filter { d.segments[$0].speaker == s }
        for k in changed { d.segments[k] = d.segments[k].by(other) }
        d.stretches = d.stretches.map {
            $0.speaker == s ? Stretch(start: $0.start, end: $0.end, speaker: other) : $0
        }
        // no row of the reader's to light: the whole transcript's turns
        if let a = changed.first, let b = changed.last {
            _ = rejoin(&d.segments, a, b)
        }
    }

    /// Two speakers recognized as one person are one speaker (app.js,
    /// joinRecognized): each speaker of recognized whose
    /// name another speaker has joins that one, one named by hand before
    /// one recognized, else the lower number. Kept, with no Undo: the names
    /// came with it.
    func joinRecognized(_ recognized: [Int]) {
        let t = Transcriber.shared
        guard t.transcript != nil, !t.running else { return }
        var d = Draft(segments: t.segments, names: t.names, stretches: t.stretches)
        var any = false
        for s in Speakers.present(d.segments).sorted() where recognized.contains(s) {
            let name = Speakers.given(d.names, s).lowercased()
            if name.isEmpty { continue }
            let same = Speakers.present(d.segments).filter {
                $0 != s && Speakers.given(d.names, $0).lowercased() == name
            }
            guard
                let to = same.first(where: { !recognized.contains($0) })
                    ?? same.filter({ $0 < s }).min()
            else { continue }
            Speakers.join(&d, s, into: to)
            any = true
        }
        guard any else { return }
        t.respeak(d.segments, names: d.names, stretches: d.stretches)
        keep()
    }

    func undo(_ b: Before) {
        joined = nil
        Transcriber.shared.respeak(b.segments, names: b.names, stretches: b.stretches)
        keep()
    }

    /// Who said what in the transcript on the screen, one from before the
    /// switch: the diarizer over its recording, which takes seconds, not a
    /// transcription again (Diarizer.find), which keeps it on the recent
    /// list with the names its speakers had by hand, if they were found
    /// before; then they are heard, and named where recognized (Voices).
    /// failed hears why it could not, in the app's words.
    func find(failed: @escaping (String) -> Void) {
        let t = Transcriber.shared
        guard let tr = t.transcript, let url = t.url, let file, !finding else { return }
        let id = t.id
        let name = t.name
        finding = true
        // found to be shown, whatever its switch hid before
        t.hide(false)
        heard = 0
        reading = true
        growing = []
        // as a transcription: the screen stays on, and iOS is asked to let
        // it go on if the person leaves
        UIApplication.shared.isIdleTimerDisabled = true
        Continued.begin(id: id)
        // the strip's ring has play's place until they are found (Work)
        Player.shared.pause()
        let heard = Diarizer.Heard()
        // the bar's stretches ended so far, on the find's thread
        var ended: [Stretch] = []
        heard.done = { d, closed, open, again in
            if again { ended = [] }
            ended += closed
            let now = ended + open
            Task { @MainActor in
                self.heard = d
                self.reading = false
                self.growing = now
                Continued.update()
            }
        }
        let began = Date()
        Task {
            let got = await Task.detached(priority: .userInitiated) {
                Result { () throws -> Transcript in
                    let scoped = url.startAccessingSecurityScopedResource()
                    defer { if scoped { url.stopAccessingSecurityScopedResource() } }
                    return try Speakers.with(file) {
                        try $0.find(url, name: name, id: id, transcript: tr, heard: heard)
                    }
                }
            }.value
            UIApplication.shared.isIdleTimerDisabled = false
            if case .success = got {
                trace(String(format: "speakers: found, %.1f s", Date().timeIntervalSince(began)))
                self.heard = 1
                Continued.end(done: true)
            } else {
                Continued.end(done: false)
            }
            finding = false
            reading = false
            growing = []
            switch got {
            case .success(let found):
                // the screen's transcript still, not one opened since: the
                // list has what was found either way
                if t.id == id, t.segments == tr.segments {
                    t.respeak(
                        found.segments, names: found.names, stretches: found.stretches,
                        diarizer: found.diarizer, made: found.made)
                }
                Voices.shared.hear(id)
            case .failure(let e):
                trace("finding the speakers of \(name): \(e.localizedDescription)")
                if let e = e as? CoreError, let key = e.key {
                    failed(words(key))
                } else {
                    failed(e.localizedDescription)
                }
            }
        }
    }

    /// A sentence's end: its stop, and the quotes and brackets closing after
    /// it (app.js, ENDS).
    private static let ends = #/[.?!…。．？！؟۔։]["”’')\]»›」』〉》】〕）］｝]*$/#

    /// The longest a sentence made one again runs: pk_sentences' 30 s, a
    /// caption's most.
    private static let longest = 30.0

    /// The sentences from from - 1 through to + 1 that a change left one
    /// speaker's in a row made one again, where the first has no end of its
    /// own, up to 30 s (app.js, rejoin): a word given to another speaker cut
    /// its sentence in two (a change of speaker ends one), and put back with
    /// the speaker around it, the sentence is whole again. The last sentence
    /// that grew and how many words it had before, for its row to light
    /// those after them; nil where none did.
    static func rejoin(_ segs: inout [Segment], _ from: Int, _ to: Int) -> (Int, Int)? {
        var joined: (Int, Int)?
        var k = max(0, from - 1)
        var last = min(segs.count - 1, to + 1)
        while k < last {
            let a = segs[k]
            let b = segs[k + 1]
            let open = a.text.trimmingCharacters(in: .whitespaces).firstMatch(of: ends) == nil
            if a.speaker != nil && a.speaker == b.speaker && open && b.end - a.start <= longest {
                if joined?.0 != k { joined = (k, a.words.count) }
                // no space in Japanese or Chinese (Word's glued)
                let between = b.words.first?.glued == true ? "" : " "
                segs[k] = Segment(
                    start: a.start, end: b.end, text: a.text + between + b.text,
                    words: a.words + b.words, speaker: a.speaker)
                segs.remove(at: k + 1)
                last -= 1
            } else {
                k += 1
            }
        }
        return joined
    }

    /// A change made to the transcript's speakers, then drawn and kept:
    /// what it was before.
    private func edit(_ change: (inout Draft) -> Void) -> Before {
        let t = Transcriber.shared
        let before = Before(segments: t.segments, names: t.names, stretches: t.stretches)
        var d = Draft(segments: t.segments, names: t.names, stretches: t.stretches)
        change(&d)
        t.respeak(d.segments, names: d.names, stretches: d.stretches)
        keep()
        return before
    }

    /// The transcript on the screen kept on the recent list with its
    /// speakers as they are now, the writes in the order they were made.
    func keep() {
        let t = Transcriber.shared
        guard !t.id.isEmpty, let tr = t.transcript else { return }
        let id = t.id
        Speakers.keeper.async {
            do {
                // a speaker named by hand is a saved person now, who may be
                // recognized here too, under another number
                let changed = try Core.keepSpeakers(id, tr)
                if !changed.isEmpty { Task { @MainActor in Voices.shared.apply(changed) } }
            } catch {
                trace("keeping the speakers of \(id): \(error.localizedDescription)")
            }
        }
    }

    /// names with speaker n's set, those before it kept as they are.
    private static func named(_ names: [String], _ n: Int, _ name: String) -> [String] {
        var out = names
        while out.count < n { out.append("") }
        out[n - 1] = name
        return out
    }

    /// The stretches of speaker from between a and b given to speaker to.
    private static func moved(_ list: [Stretch], _ from: Int, _ to: Int, _ a: Double, _ b: Double)
        -> [Stretch]
    {
        var out: [Stretch] = []
        for g in list {
            if g.speaker != from || g.end <= a || g.start >= b {
                out.append(g)
                continue
            }
            if g.start < a { out.append(Stretch(start: g.start, end: a, speaker: g.speaker)) }
            out.append(Stretch(start: max(g.start, a), end: min(g.end, b), speaker: to))
            if g.end > b { out.append(Stretch(start: b, end: g.end, speaker: g.speaker)) }
        }
        return out
    }

    /// A line of the speaker bar: each speaker's part of it, from a to b seconds.
    struct BarPart {
        let speaker: Int
        let a: Double
        let b: Double
    }

    /// The bar's parts (the desktop's barParts): each speaker's stretches up
    /// to upto seconds, those that meet made one, and where two overlap (the
    /// diarizer's can), the one who was talking keeps the line until they
    /// stop.
    nonisolated static func parts(_ stretches: [Stretch], upto: Double) -> [BarPart] {
        var by: [Int: [(Double, Double)]] = [:]
        for g in stretches {
            let b = min(g.end, upto)
            if b <= g.start { continue }
            by[g.speaker, default: []].append((g.start, b))
        }
        var all: [(s: Int, a: Double, b: Double)] = []
        for s in by.keys.sorted() {
            var cur: Int?
            for (a, b) in by[s]!.sorted(by: { $0.0 < $1.0 }) {
                if let c = cur, a <= all[c].b {
                    all[c].b = max(all[c].b, b)
                } else {
                    all.append((s, a, b))
                    cur = all.count - 1
                }
            }
        }
        all.sort { $0.a != $1.a ? $0.a < $1.a : $0.b < $1.b }
        var main: [BarPart] = []
        var holder: (s: Int, a: Double, b: Double)?
        for u in all {
            if let h = holder, u.a < h.b {
                if u.b > h.b {
                    main.append(BarPart(speaker: u.s, a: h.b, b: u.b))
                    holder = u
                }
            } else {
                main.append(BarPart(speaker: u.s, a: u.a, b: u.b))
                holder = u
            }
        }
        return main
    }

    /// Each of px points' speaker, per seconds a point: whoever talks most
    /// of it; 0 none. With everyTurn, a part that wins no point takes the one
    /// at its middle, so that a word given to another speaker shows on the
    /// bar, to be found and put right (app.js, pixels).
    nonisolated static func pixels(
        _ parts: [BarPart], _ px: Int, _ per: Double, everyTurn: Bool = false
    )
        -> [Int]
    {
        // each point's speaker as their color's slot plus one ("other"'s
        // slot is 0), 0 for none
        var time = Array(repeating: Array(repeating: 0.0, count: px), count: most + 2)
        // the points a part is over, none where it is past the end
        func span(_ p: BarPart) -> StrideThrough<Int> {
            stride(from: max(0, Int(p.a / per)), through: min(px - 1, Int(p.b / per)), by: 1)
        }
        for p in parts {
            let n = slotOf(p.speaker) + 1
            for x in span(p) {
                let t = min(p.b, Double(x + 1) * per) - max(p.a, Double(x) * per)
                if t > 0 { time[n][x] += t }
            }
        }
        var who = Array(repeating: 0, count: px)
        for x in 0..<px {
            var top = 0.0
            for n in 1...most + 1 where time[n][x] > top {
                top = time[n][x]
                who[x] = n
            }
        }
        if everyTurn {
            for p in parts {
                let n = slotOf(p.speaker) + 1
                if !span(p).contains(where: { who[$0] == n }) {
                    who[min(max(Int((p.a + p.b) / 2 / per), 0), px - 1)] = n
                }
            }
        }
        return who
    }

    /// Speaker n's color, 1 to 8; "other"'s, 0.
    nonisolated static func slotOf(_ n: Int) -> Int {
        n > 0 ? ((n - 1) % most + most) % most + 1 : 0
    }
}
