import PiquitoCore
import SwiftUI
import UniformTypeIdentifiers

/// The formats Share offers, the desktop's Save as's, in its order.
struct Format: Identifiable {
    let ext: String
    let label: String
    let withTimes: String
    var id: String { ext }

    static let all = [
        Format(ext: "txt", label: "format_txt", withTimes: "format_txt_times"),
        Format(ext: "srt", label: "format_srt", withTimes: "format_srt"),
        Format(ext: "vtt", label: "format_vtt", withTimes: "format_vtt"),
        Format(ext: "md", label: "format_md", withTimes: "format_md_times"),
        Format(ext: "json", label: "format_json", withTimes: "format_json"),
    ]
}

/// What the screen keeps beside the transcription (Android's MainActivity):
/// the choices kept between runs, the toast, About and Manage models over
/// the screen, a recording opened before there was a model to transcribe
/// it with, and the search.
@MainActor @Observable
final class AppState {
    static let shared = AppState()

    /// Share's choice: each sentence's time before it in .txt and .md
    var times: Bool { didSet { UserDefaults.standard.set(times, forKey: "times") } }
    /// The model menu's Transcript choice: new transcripts written clean,
    /// without "uh", "um" and repeated words, by a model that writes both
    /// ways (engine.rs, style_for); one choice for every such model, and
    /// verbatim to begin with, as a transcript is the words said unless
    /// someone asks for less (model.rs, Prefs::clean).
    var clean: Bool { didSet { UserDefaults.standard.set(clean, forKey: "clean") } }
    /// the strip's choice of how times are written
    var base: Timebase {
        didSet {
            let d = UserDefaults.standard
            d.set(base.frames, forKey: "frames")
            d.set(base.fps, forKey: "fps")
            d.set(base.videoRate, forKey: "video_rate")
        }
    }
    var toast: String?
    /// the toast says something went wrong: its alert in the check's place
    var toastErr = false
    /// an edit of the speakers that Undo takes back, and what its toast says
    var undo: (text: String, before: Speakers.Before)?
    /// the last edit undo was, kept past its toast for the Speakers menu
    /// (People.undo) until the next edit or another transcript (a move made by mistake, and no Undo seen; Android's last)
    var last: (text: String, before: Speakers.Before)?
    /// the speaker Rename is up for
    var renaming: Int?
    /// What the speaker model's download is asked for.
    enum SpeakerAsk {
        /// the start screen's switch, turned on
        case setting
        /// the Speakers switch on a transcript, to find its speakers
        case find
    }
    /// the speaker model's download, asked about, and for which
    var askSpeakers: SpeakerAsk?
    /// the speaker model downloading for the switch on a transcript: its
    /// speakers found once it is here (Root)
    var findAfter = false
    var about = false
    var managing = false
    /// Manage models to open on Add a model, the one thing the start
    /// screen's line offered being a model not here (Models.noticeAdds)
    var manageAdding = false
    /// Transcribe again's sheet, up for the transcript shown (Again)
    var again: Again.Open?
    /// the transcript's earlier versions, its sheet up
    var versions = false
    /// a file to pick: a recording, a model file, or the recording of the
    /// transcript open found again (Locate…)
    var pick: Pick?
    /// a recording opened before there was a model: transcribed once there is
    var waiting: URL?
    let finder = Finder()

    enum Pick { case media, model, locate }

    private init() {
        let d = UserDefaults.standard
        times = d.bool(forKey: "times")
        clean = d.bool(forKey: "clean")
        base = Timebase(
            frames: d.bool(forKey: "frames"), fps: d.object(forKey: "fps") as? Double ?? 24,
            videoRate: d.object(forKey: "video_rate") as? Bool ?? true)
    }

    /// Whether the screen is the setup screen's: no model yet, or one
    /// coming, or Core ML compiling the one in use for this device.
    var setup: Bool {
        #if DEBUG
            if pretendSetup { return true }
        #endif
        // the speaker model's download is the work screen's (Downloads.speakers)
        // but for the one setup's first model brings (Downloads.withSetup),
        // a retired model's successor's, which comes while the retired one
        // transcribes (Models.retire), a model here's, Manage models'
        // (Downloads.faster), and Transcribe again's, its sheet's
        // (Downloads.only)
        return !Models.shared.ready
            || (Downloads.shared.state != nil
                && (!Downloads.shared.speakers || Downloads.shared.withSetup)
                && Downloads.shared.state?.name != Models.shared.successor
                && !Downloads.shared.faster
                && Downloads.shared.only == nil)
            || Models.shared.copying != nil || Transcriber.shared.preparing
    }

    #if DEBUG
        /// the setup screen's choice with a model at hand, for the simulator's
        /// screenshots (Root, -pretend setup)
        var pretendSetup = false
    #endif

    /// s as a toast, up for 2 s, or a second for each 20 characters of a
    /// longer one, about the pace it is read at: a notice of two sentences,
    /// such as prepare_slow's 86 characters, stays 4.3 s (Android's toast)
    func say(_ s: String, err: Bool = false) {
        toast = s
        toastErr = err
        Task {
            try? await Task.sleep(for: .seconds(max(2, Double(s.count) / 20)))
            if toast == s { toast = nil }
        }
    }

    /// A recording to transcribe: now, or once there is a model; shown at
    /// work, About put away.
    func start(_ url: URL) {
        let t = Transcriber.shared
        guard !t.running else { return }
        about = false
        if setup {
            waiting = url
            return
        }
        leave(keeping: url)
        t.start(url)
    }

    /// Transcribe again's whole recording (Again): the transcript shown's
    /// recording transcribed with the catalog model name, for that run
    /// alone, the transcript kept as an earlier version of the new one. Its
    /// recording as the list finds it, where it was opened from there; told
    /// language unless "", and written clean or verbatim as the sheet's
    /// Transcript switch says, whatever the model menu's choice.
    func transcribeAgain(with name: String, language: String = "", clean: Bool) {
        let t = Transcriber.shared
        guard !t.running else { return }
        var url = t.url
        if t.reopened, let item = Recents.shared.items.first(where: { $0.id == t.id }) {
            let src = Recents.shared.source(item)
            url = src.url
            if let why = src.why {
                say(why, err: true)
                return
            }
        }
        guard let url else { return }
        undo = nil
        last = nil
        renaming = nil
        Player.shared.release()
        finder.clear()
        t.start(url, again: name, told: language, clean: clean)
    }

    /// A recording sent to Piquito from another app: Open in, or the share
    /// sheet's Piquito, which iOS gives as a copy. Held out of the backups
    /// (Recents.hold) and transcribed; not while a transcription runs, when
    /// the copy is let go, as Android lets a share go then (onNewIntent).
    func received(_ url: URL) {
        guard url.isFileURL else { return }
        if Transcriber.shared.running {
            try? FileManager.default.removeItem(at: url)
            return
        }
        guard let held = Recents.hold(url) else {
            say(L("problem_unexpected"), err: true)
            return
        }
        start(held)
    }

    /// A transcript of the recent list on the screen again.
    func openRecent(_ id: String) {
        if Transcriber.shared.step != .none { leave() }
        guard let r = Recents.shared.open(id) else {
            say(L("recent_unreadable"), err: true)
            return
        }
        Transcriber.shared.reopen(r)
    }

    /// The transcript let go, its search and its player with it.
    func leave(keeping url: URL? = nil) {
        // an edit's Undo is the transcript's that goes
        undo = nil
        last = nil
        renaming = nil
        Player.shared.release()
        finder.clear()
        Transcriber.shared.clear()
        // a recording sent to Piquito that no transcript kept
        Recents.shared.letGoHeld(except: [url, waiting])
    }

    /// A delete of Manage models' done, and what it said, if anything: the
    /// model now in use, or that it failed. With no model left, Manage
    /// models goes, and the screen is the setup's, its choice of a model to
    /// download, a transcript open let go first: it needs no model to be
    /// read, but would to be transcribed again (manage.ask_text_last).
    func deleted(_ said: String?) {
        if let said { say(said, err: said == L("manage_cant_delete")) }
        if Models.shared.ready { return }
        managing = false
        if Transcriber.shared.step != .none && !Transcriber.shared.running { leave() }
    }

    /// The last edit taken back, from its toast or the Speakers menu.
    func undoLast() {
        guard let u = last ?? undo else { return }
        undo = nil
        last = nil
        Speakers.shared.undo(u.before)
    }

    /// The back button: out of the transcript, whatever is sought in it. A
    /// search is let go by the Find field's own button; Android's system
    /// Back, which lets go of a search first (MainActivity, BackHandler),
    /// has no counterpart in a button on the screen.
    func back() {
        if !Transcriber.shared.running { leave() }
    }

    /// An edit of the speakers done, said in a toast whose Undo takes it
    /// back, for as long as undoWait says.
    func offerUndo(_ text: String, _ before: Speakers.Before) {
        undo = (text, before)
        last = undo
        Task {
            try? await Task.sleep(for: undoWait())
            if undo?.text == text { undo = nil }
        }
    }

    /// Whether the formats name the speakers: a voice or more found, and not
    /// hidden by the transcript's switch. format.rs leaves a lone one out of the text, as the screen
    /// does, and the JSON keeps it.
    private var spoken: Bool {
        !Transcriber.shared.hidden && !Speakers.present(Transcriber.shared.segments).isEmpty
    }

    /// The start screen's Speakers switch (Speakers.on): whether a new
    /// transcription finds the speakers. On, the first time it asks to
    /// download the speaker model, and is on once the download is asked for;
    /// while that download has failed, it tries again. It finds none for a
    /// transcript from before: the switch on that transcript does
    /// (toggleSpeakers).
    func switchSpeakers(_ on: Bool) {
        let spk = Speakers.shared
        let d = Downloads.shared
        if on && d.speakers && d.state?.step == .failed {
            spk.set(true)
            d.retry()
            return
        }
        if on && spk.offer?.have == false && !d.speakers {
            askSpeakers = .setting
            return
        }
        spk.set(on)
    }

    /// Download, the answer to the speaker model's question (Root): the
    /// start screen's switch is on once its download is asked for; a
    /// transcript's finds its speakers once the model is here (findAfter).
    func downloadSpeakers(for ask: SpeakerAsk) {
        switch ask {
        case .setting: Speakers.shared.set(true)
        case .find: findAfter = true
        }
        Downloads.shared.startSpeakers()
    }

    /// The Speakers switch on a finished transcript (app.js, the switch's
    /// click), that transcript's alone, never the start screen's: with none found yet, it finds them, which takes seconds,
    /// not a transcription again, the first time asking to download the
    /// speaker model; with speakers, it hides them from the screen and the
    /// formats, or shows them again, kept with the transcript
    /// (Transcriber.hidden). While their model's download has failed, it
    /// tries again.
    func toggleSpeakers() {
        let t = Transcriber.shared
        let spk = Speakers.shared
        guard t.step == .done || t.step == .stopped, !spk.finding else { return }
        if Downloads.shared.speakers {
            if Downloads.shared.state?.step == .failed { Downloads.shared.retry() }
            return
        }
        if !Speakers.present(t.segments).isEmpty {
            spk.hide(!t.hidden)
            return
        }
        if spk.offer?.have == false {
            askSpeakers = .find
            return
        }
        spk.find { self.say($0, err: true) }
    }

    /// A turn given to a speaker in Who's speaking, a new one where fresh;
    /// its toast's Undo.
    func moveSpeaker(_ u: Speakers.Turn, to: Int, fresh: Bool) {
        guard let before = Speakers.shared.move(u, to: to, fresh: fresh) else { return }
        let name = Speakers.nameOf(Transcriber.shared.names, to)
        offerUndo(L("speakers_moved", name), before)
    }

    /// Rename's name for speaker n: where it is another's, the two join, and
    /// Undo parts them.
    func renameSpeaker(_ n: Int, _ v: String) {
        guard let (other, before) = Speakers.shared.rename(n, v), let other else { return }
        offerUndo(L("speakers_joined", Speakers.nameOf(Transcriber.shared.names, other)), before)
    }

    /// What the speakers' work says at the screen's foot while it goes on
    /// (app.js's toasts): their model's download and how far it has got, or
    /// why it failed. Finding them says so in the strip (Work, the ring).
    var speakersNote: String? {
        guard Downloads.shared.speakers, let d = Downloads.shared.state else { return nil }
        if d.step == .failed, let p = d.problem { return p.localizedDescription }
        return L("speakers_downloading", percent(Double(d.got) / Double(max(d.total, 1))))
    }

    /// The transcript as text on the clipboard, as the desktop's Copy.
    func copy() {
        guard let t = Transcriber.shared.transcript else { return }
        if let text = try? Core.format(
            t, ext: "txt", name: Transcriber.shared.name, times: false, speakers: spoken)
        {
            UIPasteboard.general.string = text
            say(L("copied"))
        }
    }

    /// The transcript as a file of ext's kind, for the share sheet: in the
    /// app's temporary folder, named as the recording is, its extension the
    /// format's.
    func file(_ ext: String) -> URL? {
        let t = Transcriber.shared
        guard let tr = t.transcript,
            let text = try? Core.format(tr, ext: ext, name: t.name, times: times, speakers: spoken)
        else { return nil }
        let stem = (t.name as NSString).deletingPathExtension
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(
            "shared", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let url = dir.appendingPathComponent((stem.isEmpty ? "transcript" : stem) + "." + ext)
        do {
            try Data(text.utf8).write(to: url)
            return url
        } catch {
            say(L("share_failed", url.lastPathComponent), err: true)
            return nil
        }
    }
}

/// How long a transcription took: "3.42s" under ten seconds, "12.3s" under a
/// minute, then the clock's (app.js, statsHtml).
func took(_ secs: Double) -> String {
    secs < 60
        ? L(
            "time_seconds",
            String(format: secs < 10 ? "%.2f" : "%.1f", locale: Locale.current, secs))
        : clock(secs)
}

/// Work's pace, as the desktop's says it (app.js, pace): "12.3× real time",
/// its decimal the locale's.
func pace(_ audio: Double, _ took: Double) -> String {
    guard took > 0 else { return "" }
    return L("real_time", String(format: "%.1f", locale: Locale.current, audio / took))
}
