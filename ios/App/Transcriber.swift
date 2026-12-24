import Foundation
import UIKit

/// The one transcription at a time, as the screen shows it (Android's
/// Transcriber and TranscribeService), in the steps the desktop's window
/// names: loading (the model), reading (the audio), transcribing, then
/// done, stopped or error; or a transcript of the recent list, opened
/// again, done. The work runs off the main thread and tells the state on
/// it, where the screen reads it.
/// The seconds of work before the pace is shown while a recording
/// transcribes, and before a step that has no progress of its own (loading
/// or preparing the model) counts its time (app.js, STEADY, which has the
/// measurements). The pace counts from the work's start the wait for the
/// first chunk, so a short run's rose from well under its end to it: 160x at
/// Ultra's first chunk of Alice's chapter 1 and 470x at its end, on the M4
/// Pro. Held to 3 s, the iPhone 16e (2B, chapter 12) showed 79.9x first, at
/// 33%, and 75x to 80x after. Under 3 s a load is quick enough to need no
/// count.
let steady = 3.0

@MainActor @Observable
final class Transcriber {
    static let shared = Transcriber()

    enum Step { case none, loading, reading, transcribing, done, stopped, error }

    /// its place on the recent list: the time it began, in ms (recent.rs, new_id)
    private(set) var id = ""
    /// the recording it reads
    private(set) var url: URL?
    private(set) var name = ""
    private(set) var step = Step.none {
        didSet {
            if step == .loading && oldValue != .loading {
                loadingSince = Date()
                tick()
            }
        }
    }
    /// the fraction of the audio transcribed
    private(set) var done = 0.0
    /// the audio's length in seconds, once it is read
    private(set) var duration = 0.0
    /// its loudness for the strip (audio.rs's peaks), once it is read
    private(set) var peaks: [UInt8]?
    private(set) var segments: [Segment] = []
    /// with speakers: the names given, speaker n's at n - 1, "" for Speaker
    /// n (Speakers.nameOf); and each one's stretches of speech, for the bar
    private(set) var names: [String] = []
    /// Its speakers hidden by the Speakers switch on it, kept with it
    /// (recent.rs, hidden): this transcript's alone, never the start
    /// screen's switch (Speakers.on), which decides whether a new
    /// transcription finds them.
    private(set) var hidden = false
    private(set) var stretches: [Stretch] = []
    /// whether this run finds the speakers as it goes, the switch on and
    /// their model here: the strip keeps the bar's place for them
    private(set) var diarizing = false
    /// what went wrong, in the engine's words or the system's
    private(set) var error: String?
    /// the seconds spent transcribing so far, for the pace
    private(set) var transcribed = 0.0
    /// the pace now, seconds of audio a second over about the last 10 seconds
    /// of work, while it transcribes; the finished transcript's is the whole
    /// run's (transcribed), which while it ran was slow to show a change:
    /// speakers turned off partway, at 20x after 15x, read 17x a minute later
    /// (Peter, the S24, 2026-11-18; Android's Transcriber.pace)
    private(set) var pace = 0.0
    /// (seconds spent, seconds of audio done) at each chunk, back 10 seconds,
    /// and before the first the work's start, (0, 0): two chunks that come
    /// together are reckoned from there, not from one to the next (Android's
    /// Transcriber.lately: 5424x for a moment, the S24, 2026-11-20)
    private var lately: [(Double, Double)] = []

    /// A chunk done: spent seconds in, audio seconds of the recording transcribed.
    private func chunk(_ spent: Double, _ audio: Double) {
        transcribed = spent
        if lately.isEmpty { lately.append((0, 0)) }
        lately.append((spent, audio))
        while lately.count > 2 && spent - lately[1].0 >= 10 { lately.removeFirst() }
        let (s0, a0) = lately[0]
        pace = spent > s0 ? (audio - a0) / (spent - s0) : 0
    }
    /// the finished transcript, for the formats
    private(set) var transcript: Transcript?
    /// the passages where the model likely failed, each a line in the rows
    /// with Try another model (Work, Again), and the language of its words,
    /// which Transcribe again starts on (transcribe.rs, Mark; main.rs,
    /// language)
    private(set) var marks: [Unheard] = []
    private(set) var language = ""
    /// Transcribe again's: the passages another model heard again in it,
    /// and the transcripts it took the place of, its earlier versions
    /// (recent.rs, opened)
    private(set) var passages: [Passage] = []
    private(set) var earlier: [Earlier] = []
    /// a video's frame rate, for times in frames; 0 for audio
    private(set) var fps = 0.0
    /// opened from the recent list, not transcribed in this run
    private(set) var reopened = false
    /// why the recording doesn't play, in the screen's words, and whether
    /// Locate… can find it again (Recents.source)
    var why: String?
    var locate = false
    /// the edition the transcription ran on ("coreml", "cpu"), for the stats
    private(set) var edition: String?
    /// Core ML compiling the Neural Engine's encoder for this device: the
    /// first load after an install or an update, or of a model just
    /// downloaded, about 16 s on an M1 iPad, and 15 to 20 s on an iPhone
    /// 16e for one downloaded in Transcribe again's sheet; the setup
    /// screen's, or a run's status where it would say Loading or Reading
    /// (status_preparing)
    private(set) var preparing = false {
        didSet {
            if preparing != oldValue {
                preparedAt = Date()
                tick()
            }
        }
    }
    /// when the run's loading began, and when preparing last began or
    /// ended, for the count on a step with no progress of its own (counted):
    /// it starts again with each, as the desktop's (app.js, loadingText)
    private var loadingSince: Date?
    private var preparedAt: Date?
    /// the time now, set at each whole second of the count while it loads
    /// or prepares, so that what says the count is drawn again
    private var beat = Date()
    private var ticking: Task<Void, Never>?

    /// The count's start for the step shown: Loading or Preparing the
    /// model from the later of loading's start and preparing's change;
    /// Preparing while the audio is read from preparing's change; nil for
    /// a step with progress of its own.
    private var countFrom: Date? {
        if step == .loading {
            return [loadingSince, preparedAt].compactMap { $0 }.max()
        }
        return preparing ? preparedAt : nil
    }

    /// A step's text with its time so far once that passes steady:
    /// "Preparing the model · 0:07" (app.js, counted), so that a long load
    /// is seen to go on, where a spinner looks the same whether anything is
    /// happening or not.
    func counted(_ text: String) -> String {
        let c = count
        return c.isEmpty ? text : text + dot + c
    }

    /// The time the step shown has taken, "0:07", once that passes steady;
    /// "" before then, or for a step with progress of its own. Whole
    /// seconds gone, as a timer counts.
    var count: String {
        guard let from = countFrom else { return "" }
        let secs = beat.timeIntervalSince(from).rounded(.down)
        return secs >= steady ? clock(secs) : ""
    }

    /// Once a second while it loads or prepares, at each whole second of
    /// the count, beat set to now.
    private func tick() {
        guard ticking == nil else { return }
        ticking = Task { [weak self] in
            while let self, let from = self.countFrom {
                self.beat = Date()
                let gone = self.beat.timeIntervalSince(from)
                let next = 1 - gone.truncatingRemainder(dividingBy: 1)
                try? await Task.sleep(for: .seconds(max(next, 0.05)))
            }
            self?.ticking = nil
        }
    }

    var running: Bool { step == .loading || step == .reading || step == .transcribing }

    /// The model at work, from a run's first moment (runs): a catalog
    /// model's name or the own file's path, for the line under the name
    /// while it runs (Work's Header); the transcript's own word for its
    /// model is what the screen gives once it is done.
    private(set) var using = ""

    /// Whether a transcription running has the catalog model name in its
    /// hands: the one loaded, or the one it is loading, with none loaded
    /// meanwhile. Manage models' Delete refuses it.
    func has(_ name: String) -> Bool { running && (loadedName == name || using == name) }

    /// What a run transcribes with: Transcribe again's model, else the one
    /// in use (Models.usable), named as model() loads it.
    private func runs(_ again: String?) -> String {
        if let again { return again }
        switch Models.shared.usable() {
        case .own(let url): return url.path
        case .catalog(let name): return name
        case nil: return ""
        }
    }

    private var engine: Engine?
    /// what the engine was loaded from: a catalog model's name or the own file's path
    private(set) var loadedName: String?
    /// the model file the engine loaded, for Core.ran
    private var loadedModel: URL?
    private var loading: Task<Engine, Error>?
    /// an update put in place outside a load (settleIfFree), which a load
    /// waits for, so that none loads a model while its files are replaced
    private var settling: Task<Void, Never>?

    private init() {}

    private func begin(_ name: String, _ url: URL?) {
        id = url == nil ? "" : String(Int64(Date().timeIntervalSince1970 * 1000))
        self.url = url
        self.name = name
        step = .reading
        done = 0
        duration = 0
        peaks = nil
        segments = []
        names = []
        stretches = []
        hidden = false
        diarizing = false
        error = nil
        transcribed = 0
        pace = 0
        lately = []
        transcript = nil
        marks = []
        language = ""
        passages = []
        earlier = []
        fps = 0
        reopened = false
        why = nil
        locate = false
        Voices.shared.reset()
    }

    #if DEBUG
        /// A state as it would be, for the simulator's screenshots, which no
        /// one taps to (Root, -pretend): nothing is read or transcribed.
        func pretend(preparing p: Bool) { preparing = p }

        func pretend(
            _ step: Step, name: String, done: Double, duration: Double = 0, error: String? = nil
        ) {
            begin(name, nil)
            self.step = step
            self.done = done
            self.duration = duration
            self.error = error
        }
    #endif

    /// The recording found again where it is now (Locate…), to play.
    func relocated(_ url: URL) {
        self.url = url
        why = nil
        locate = false
    }

    /// Back to the start screen, the transcript let go.
    func clear() {
        begin("", nil)
        step = .none
    }

    /// A transcript of the recent list on the screen again, as it was when
    /// it finished, to play from its recording.
    func reopen(_ t: RecentTranscript) {
        begin(t.item.name, Recents.shared.recording(t.item))
        id = t.item.id
        duration = t.item.duration
        fps = t.item.fps
        peaks = t.peaks
        segments = t.segments
        names = t.names
        stretches = t.stretches
        hidden = t.hidden
        transcribed = t.item.transcribed
        transcript = Transcript(
            duration: t.item.duration, complete: true, model: t.item.model, segments: t.segments,
            names: t.names, stretches: t.stretches, diarizer: t.diarizer, hidden: t.hidden,
            marks: t.marks, language: t.language, made: t.made)
        marks = t.marks
        language = t.language
        passages = t.passages
        earlier = t.earlier
        done = 1
        reopened = true
        step = .done
        Voices.shared.opened(id)
    }

    /// The transcript's speakers as Speakers changed or found them: its
    /// sentences, their names and stretches, and its JSON with them, which
    /// the formats and the recent list take; with diarizer, the model that
    /// found them, where a find did, and what made the transcript with it.
    func respeak(
        _ segments: [Segment], names: [String], stretches: [Stretch], diarizer: String? = nil,
        made: JSONValue? = nil
    ) {
        self.segments = segments
        self.names = names
        self.stretches = stretches
        transcript?.segments = segments
        transcript?.names = names
        transcript?.stretches = stretches
        if let diarizer { transcript?.diarizer = diarizer }
        if let made { transcript?.made = made }
    }

    /// Its speakers hidden, or shown again (Speakers.hide).
    func hide(_ value: Bool) {
        hidden = value
        transcript?.hidden = value
    }

    /// The model loaded from name (a catalog model's, or the own file's
    /// path) let go, its files being deleted: the engine maps them, and a
    /// deleted file keeps its blocks while it is mapped.
    func letGo(_ name: String) {
        guard loadedName == name, !running else { return }
        engine = nil
        loadedName = nil
        loadedModel = nil
    }

    /// The model in use loaded now, ahead of the first recording: Core ML
    /// compiles a Neural Engine edition's encoder the first time, which the
    /// setup screen says while it lasts.
    /// Not while a transcription runs, whose engine a load would sit beside,
    /// two models in memory, and whose files an update waiting would replace
    /// under it (model): the next transcription loads it then.
    /// others, models just downloaded that take a language's recordings from
    /// the one in use (Models.besides): each first, where Core ML has yet to
    /// compile its encoder here, and the one in use after them, which stays.
    func prepare(with others: [String] = []) {
        guard !running else { return }
        let new = others.filter { name in
            Models.shared.offer(name).map {
                $0.entry.runs?.neuralEngine == true && !Editions.compiled($0.entry)
            } ?? false
        }
        preparingMore = !new.isEmpty
        Task {
            for name in new { _ = try? await engine(named: name) }
            preparingMore = false
            _ = try? await model()
        }
    }

    /// More than one model to prepare, one after another (prepare): the
    /// setup screen stays from the first to the last, not left for the
    /// moment between them.
    private(set) var preparingMore = false

    /// An update of name that checked put in place now (Core.settle), where
    /// no engine holds name's files: another model is loaded or none, and
    /// none is loading. Manage models then shows the new file's size alone,
    /// where until name's next load it showed the old file's and the new
    /// one's together (958 MB for nano's 479 on the Galaxy S24 Ultra, by the
    /// same rule, 2026-12-16), and the old file's room comes back. The model
    /// loaded keeps its update waiting until its next load (model).
    func settleIfFree(_ name: String) async {
        guard loadedName != name, loading == nil, settling == nil, Core.pending(name) else {
            return
        }
        let task = Task.detached(priority: .userInitiated) {
            do {
                try Core.settle(name)
                trace("\(name): the update in place, the model not loaded")
            } catch {
                // as model's: the old files stay, and settle is tried at the next load
                trace("\(name): the update not put in place: \(error.localizedDescription)")
            }
        }
        settling = task
        await task.value
        settling = nil
    }

    /// At launch: the updates a run before left waiting, of models no engine
    /// holds, put in place (settleIfFree) once the load under way is done,
    /// and the list read again: an update of the model loaded waits for its
    /// next load, which may not come before the app ends.
    func settleWaiting() async {
        if let loading { _ = try? await loading.value }
        let names = Models.shared.offers.map(\.name).filter { Core.pending($0) }
        for name in names { await settleIfFree(name) }
        if !names.isEmpty { Models.shared.refresh() }
    }

    /// The model in use prepared now where Core ML has yet to compile its
    /// encoder here: at launch, after an install or an update, and back on
    /// the screen after a download ended while the app was away.
    func prepareIfNew() {
        guard case .catalog(let name)? = Models.shared.usable(),
            let v = Models.shared.offer(name)?.entry, v.runs?.neuralEngine == true,
            !Editions.compiled(v)
        else { return }
        prepare()
    }

    /// The model in use, loaded once, and again once another is chosen or a
    /// download of it waits to be put in place (Core.pending), the engine
    /// that holds the files it replaces let go first: the old files ran
    /// until then (Core.settle). It runs as the core says it runs here
    /// (Editions.engine): where Core ML refuses its encoder, the whole .pkf
    /// goes on with it where that is here, a toast saying why; where only
    /// the slim file was, the transcription stops with why, and the setup
    /// screen offers the whole file, which downloads only when asked.
    private func model() async throws -> Engine {
        if let settling { await settling.value }
        guard let use = Models.shared.usable() else { throw CoreError(L("no_model")) }
        let key: String
        switch use {
        case .own(let url): key = url.path
        case .catalog(let name): key = name
        }
        if case .catalog(let name) = use, loading == nil, Core.pending(name) {
            engine = nil
            loadedName = nil
            loadedModel = nil
        }
        if let engine, loadedName == key { return engine }
        if let loading { return try await loading.value }
        engine = nil
        loadedName = nil
        loadedModel = nil
        // a compile, not a load of what Core ML compiled before: a new
        // system or build, or an encoder that a download waiting to be put
        // in place brings
        if case .catalog(let name) = use, let v = Models.shared.offer(name)?.entry {
            preparing =
                v.runs?.neuralEngine == true && (!Editions.compiled(v) || Core.pending(name))
            Continued.update()
        }
        let task = Task.detached(priority: .userInitiated) { () throws -> Editions.Loaded in
            switch use {
            case .own(let url):
                return Editions.Loaded(
                    engine: try Engine(file: url), edition: "cpu", model: url, refusedNow: false)
            case .catalog(let name):
                if Core.pending(name) {
                    do {
                        try Core.settle(name)
                        trace("\(name): the update in place")
                    } catch {
                        // the old files run on, and settle is tried at the next load
                        trace("\(name): the update not put in place: \(error.localizedDescription)")
                    }
                }
                guard let v = try Core.catalog().first(where: { $0.name == name }) else {
                    throw CoreError(L("no_model"))
                }
                return try Editions.engine(for: v)
            }
        }
        let wrapped = Task { try await task.value.engine }
        loading = wrapped
        defer {
            loading = nil
            preparing = false
        }
        do {
            let l = try await task.value
            engine = l.engine
            loadedName = key
            loadedModel = l.model
            edition = l.edition
            if l.refusedNow { Models.shared.warning = L("prepare_cpu", deviceKind) }
            if l.slowNow { Models.shared.warning = L("prepare_slow", deviceKind) }
            Models.shared.refresh()
            return l.engine
        } catch let r as Editions.Refused {
            // the processor's model, which the setup screen now offers
            Models.shared.refresh()
            guard r.holds else { throw CoreError(L("model_file_damaged")) }
            let bytes = Models.shared.offer(key)?.bytes ?? 0
            throw CoreError(L("prepare_cpu_get", deviceKind, mb(bytes)))
        } catch {
            Models.shared.refresh()
            throw error
        }
    }

    /// A catalog model other than the one in use, for Transcribe again's run
    /// alone (Again), loaded in the engine's place as the desktop's
    /// ensure_engine does: the one in use is let go first, a phone keeping
    /// one model in memory, and loaded again for the next transcription
    /// (model). It runs as the core says it runs here, on the Neural Engine
    /// where its edition is that one's, as every load does (Editions.engine).
    private func engine(named name: String) async throws -> Engine {
        if let settling { await settling.value }
        if let engine, loadedName == name { return engine }
        if let loading { _ = try? await loading.value }
        engine = nil
        loadedName = nil
        loadedModel = nil
        // a compile, as model's: a model downloaded in Transcribe again's
        // sheet has never been compiled here, and its 15 to 20 s on the 16e
        // showed as Reading the audio, a run that looked stuck
        if let v = Models.shared.offer(name)?.entry {
            preparing =
                v.runs?.neuralEngine == true && (!Editions.compiled(v) || Core.pending(name))
            Continued.update()
        }
        defer { preparing = false }
        let task = Task.detached(priority: .userInitiated) { () throws -> Editions.Loaded in
            if Core.pending(name) { try? Core.settle(name) }
            guard let v = try Core.catalog().first(where: { $0.name == name }) else {
                throw CoreError(L("no_model"))
            }
            return try Editions.engine(for: v)
        }
        do {
            let l = try await task.value
            engine = l.engine
            loadedName = name
            loadedModel = l.model
            edition = l.edition
            if l.refusedNow { Models.shared.warning = L("prepare_cpu", deviceKind) }
            if l.slowNow { Models.shared.warning = L("prepare_slow", deviceKind) }
            Models.shared.refresh()
            return l.engine
        } catch let r as Editions.Refused {
            Models.shared.refresh()
            guard r.holds else { throw CoreError(L("model_file_damaged")) }
            let bytes = Models.shared.offer(name)?.bytes ?? 0
            throw CoreError(L("prepare_cpu_get", deviceKind, mb(bytes)))
        } catch {
            Models.shared.refresh()
            throw error
        }
    }

    /// Transcribe again for the passage of mark (Again): its words heard
    /// again by the catalog model name, told language unless "", and put in
    /// place of the transcript's there, the rest as it was and the
    /// transcript before kept as an earlier version (recent.rs, hear_again).
    /// A mark is a minute or two, seconds of work, which the sheet waits
    /// for. Throws what went wrong in the screen's words.
    func hearAgain(_ mark: Unheard, model name: String, language: String) async throws {
        guard step == .done, !id.isEmpty, let url else { throw CoreError(L("play_moved")) }
        let id = self.id
        trace("transcribe again: \(name) for \(clock(mark.start))-\(clock(mark.end))")
        do {
            let engine = try await engine(named: name)
            let r = try await Task.detached(priority: .userInitiated) {
                () throws -> RecentTranscript in
                let scoped = url.startAccessingSecurityScopedResource()
                defer { if scoped { url.stopAccessingSecurityScopedResource() } }
                return try engine.hearAgain(
                    url, id: id, start: mark.start, end: mark.end, language: language)
            }.value
            // still the transcript it was asked for
            guard self.id == id else { return }
            reopen(r)
            Recents.shared.refresh()
        } catch let e as CoreError where e.key != nil {
            trace("can't transcribe again: \(e.localizedDescription)")
            throw CoreError(words(e.key))
        }
    }

    /// The transcript's earlier version n shown in its place, what it showed
    /// kept where n was (recent.rs, use_version).
    func useVersion(_ n: Int) async throws {
        let id = self.id
        let r = try await Task.detached(priority: .userInitiated) { try Core.useVersion(id, n) }
            .value
        guard self.id == id else { return }
        reopen(r)
        Recents.shared.refresh()
    }

    /// Whether a run with again, a catalog model's name (else the model in
    /// use), loads its engine first: none is loaded, another is, or the one
    /// in use has a download waiting to be put in place (model).
    private func loads(_ again: String?) -> Bool {
        let key: String?
        if let again {
            key = again
        } else {
            switch Models.shared.usable() {
            case .own(let url)?: key = url.path
            case .catalog(let name)?: key = Core.pending(name) ? nil : name
            case nil: key = nil
            }
        }
        return engine == nil || key == nil || loadedName != key
    }

    /// The recording at url transcribed, as Piquito transcribes one on every
    /// platform; finished, it goes on the recent list. With again, a catalog
    /// model's name: Transcribe again's whole recording, with that model for
    /// this run alone, the transcript it takes the place of kept in it as an
    /// earlier version (Recents.keep), told the language told unless "". It
    /// is written clean where clean says so, else as the model menu's
    /// Transcript choice says (AppState.clean), for a model that writes both
    /// ways (engine.rs, style_for). The screen stays on
    /// while it runs, and it goes on when the person leaves the app, where
    /// the system lets it (Continued).
    func start(_ url: URL, again: String? = nil, told: String = "", clean: Bool? = nil) {
        guard !running else { return }
        let clean = clean ?? AppState.shared.clean
        // the name the transcript had, again: a copy's file is the same
        let named = again != nil && !name.isEmpty ? name : url.lastPathComponent
        // again, the speakers as the transcript showed them, whatever the
        // start screen's switch says (app.js, redoGo),
        // read before begin lets its rows go
        let spoken = !hidden && !Speakers.present(segments).isEmpty
        // again, the path the list has for the transcript it takes the place
        // of, which the core finds it by (ios.rs, pkapp_keep): iOS gives the
        // app's container a new path at an update, and the recording is found
        // by its bookmark or copy, by id, wherever that is (Recents.recording)
        let path =
            again == nil
            ? url.path : Recents.shared.items.first { $0.id == self.id }?.path ?? url.path
        begin(named, url)
        using = runs(again)
        let id = self.id
        let name = self.name
        // with the switch on (or, again, as the transcript had them) and the
        // speaker model here, who said what, heard in the same pass (Speakers)
        let diarizer = (again != nil ? spoken : Speakers.shared.on) ? Speakers.shared.file : nil
        // the models here that take a language's recordings from the one in
        // use (Models.takers), by how the recording begins; none where the
        // person chose this run's model or said its language
        let besides = again == nil && told.isEmpty ? Models.shared.takers : []
        UIApplication.shared.isIdleTimerDisabled = true
        Continued.begin(id: id)
        trace("transcribe: \(name)")
        Task {
            defer {
                trace(
                    "transcribe: \(step), \(String(format: "%.1f", transcribed)) s for \(String(format: "%.1f", duration)) s of audio"
                )
                UIApplication.shared.isIdleTimerDisabled = false
                Continued.end(done: step == .done)
            }
            let began = Date()
            // the model the recording's language is, once a pass has heard it
            var its: String?
            do {
                // one pass of the recording, by the model named, or the one in
                // use: nil where it begins in a language another model here
                // transcribes (others), which the next pass is by
                @MainActor func pass(by: String?, others: String) async throws
                    -> (Transcript, URL?, RecentTranscript?)?
                {
                    // Loading wherever the run loads an engine: Transcribe again
                    // with another model loaded said Reading the audio through
                    // that model's load and compile
                    if loads(by) {
                        step = .loading
                        Continued.update()
                    }
                    let engine: Engine
                    if let by {
                        engine = try await self.engine(named: by)
                    } else {
                        engine = try await model()
                    }
                    step = .reading
                    Continued.update()
                    let progress = Engine.Progress()
                    // the clock starts with the engine's call (below), as
                    // Android's does, not with the first chunk's audio, which
                    // comes once that chunk is done: a 2 min WAV on the Neural
                    // Engine, whose chunks end together, read 0.17 s and 700x
                    // real time for nano (the 16e, 2026-12-16)
                    let box = TimeBox()
                    // with each chunk while the recording is read (the length the
                    // track gives, the loudness so far) and at the end with its own
                    progress.audio = { duration, fps, peaks in
                        Task { @MainActor in
                            self.duration = duration
                            self.fps = fps
                            self.peaks = peaks
                            self.diarizing = diarizer != nil
                            self.step = .transcribing
                            Continued.update()
                        }
                    }
                    progress.update = { done, segs in
                        let spent = box.since()
                        Task { @MainActor in
                            self.done = done
                            // a chunk under way when speakers were turned off comes with them still (quiet)
                            self.segments += self.diarizing ? segs : segs.map { $0.by(nil) }
                            self.chunk(spent, done * self.duration)
                            Continued.update()
                        }
                    }
                    let ran = Task.detached(priority: .userInitiated) {
                        () throws -> (Transcript, URL?, RecentTranscript?) in
                        let scoped = url.startAccessingSecurityScopedResource()
                        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
                        let v = try? url.resourceValues(forKeys: [
                            .fileSizeKey, .contentModificationDateKey,
                        ])
                        // a copy sent to Piquito is kept itself (Recents.keep)
                        let bookmark = Recents.held(url) ? nil : try? url.bookmarkData()
                        var t =
                            try diarizer.map { file in
                                try Speakers.with(file) {
                                    box.start()
                                    return try engine.transcribe(
                                        url, name: name, diar: $0, language: told, others: others,
                                        clean: clean, progress: progress)
                                }
                            }
                            ?? {
                                box.start()
                                return try engine.transcribe(
                                    url, name: name, diar: nil, language: told, others: others,
                                    clean: clean, progress: progress)
                            }()
                        if t.complete {
                            let item = RecentItem(
                                id: id, path: path, name: name, duration: t.duration,
                                finished: UInt64(Date().timeIntervalSince1970),
                                took: Date().timeIntervalSince(began),
                                transcribed: box.since(), model: t.model, fps: progress.fps,
                                size: UInt64(v?.fileSize ?? 0),
                                modified: UInt64(
                                    v?.contentModificationDate?.timeIntervalSince1970 ?? 0)
                            )
                            let kept = Recents.keep(
                                item, transcript: t, peaks: progress.peaks, recording: url,
                                bookmark: bookmark, again: again != nil)
                            // the names its speakers were given by hand in the
                            // transcript of this file it takes the place of
                            if let c = kept.carried {
                                t.segments = c.segments
                                t.names = c.names
                                t.stretches = c.stretches
                            }
                            return (t, kept.moved, kept.opened)
                        }
                        return (t, nil, nil)
                    }
                    do {
                        return try await ran.value
                    } catch let o as Engine.Other {
                        // in a language another model here transcribes: again from
                        // the start with that one, for this run alone; or, where
                        // it was deleted since the run began, with the one in use
                        // after all (Android's TranscribeService)
                        guard let b = besides.first(where: { $0.language == o.language }) else {
                            throw CoreError(L("no_model"))
                        }
                        let here = (try? Core.catalog())?.first { $0.name == b.name }?.runs != nil
                        trace("transcribe: in \(o.language), by \(here ? b.name : self.using)")
                        if here { (its, self.using) = (b.name, b.name) }
                        (self.done, self.transcribed, self.pace, self.lately) = (0, 0, 0, [])
                        return nil
                    }
                }
                let others = besides.map(\.language).joined(separator: ",")
                var last = try await pass(by: again, others: others)
                if last == nil { last = try await pass(by: its, others: "") }
                guard let (t, moved, opened) = last else { throw CoreError(L("no_model")) }
                if let moved { self.url = moved }
                transcript = t
                marks = t.marks
                language = t.language
                // Transcribe again's: the one it took the place of, now an
                // earlier version of this one
                if let opened {
                    passages = opened.passages
                    earlier = opened.earlier
                }
                // the transcript as it ended, in place of the sentences
                // shown as it went: made again from the speakers as they
                // ended, a voice held late "other" (transcribe.rs, run_with;
                // Android's TranscribeService)
                segments = t.segments
                names = t.names
                stretches = t.stretches
                done = t.complete ? 1 : done
                step = t.complete ? .done : .stopped
                if t.complete {
                    ran()
                    // its speakers heard, and named where recognized
                    if !t.stretches.isEmpty { Voices.shared.hear(id) }
                }
            } catch {
                // the app's words where the core gave a key: not the core's
                // English, nor the file's name the header has, nor the
                // system's "(Cannot Open)" (the layout audit, 2026-11-01)
                if let e = error as? CoreError, let key = e.key {
                    self.error = words(key)
                    trace("can't transcribe: \(e.localizedDescription)")
                } else {
                    self.error = error.localizedDescription
                }
                step = .error
            }
        }
    }

    /// The transcription running ends before its next chunk.
    func stop() { Engine.stop() }

    /// The transcription running goes on without its speakers, from its next
    /// chunk (Engine.quiet): this run's alone, the start screen's switch as
    /// it was set.
    func quiet() {
        Engine.quiet()
        diarizing = false
        // what was found so far goes too, as the desktop's does (app.js,
        // spkWhileRunning): the transcript is one without speakers, which the
        // switch finds again once it is done; kept, they were saved with it
        // and the switch only hid them (Peter, Android's on the S25, 2026-11-19)
        segments = segments.map { $0.by(nil) }
    }

    /// A transcription finished with the catalog model loaded: the core
    /// hears so (Core.ran), and once the Neural Engine's edition has run from
    /// its own slim file, the whole .pkf goes, 624 MB for English, as on
    /// every platform. The engine holds the slim file,
    /// not the whole one.
    private func ran() {
        guard let name = loadedName, let model = loadedModel, let edition,
            Models.shared.offer(name) != nil
        else { return }
        Task.detached(priority: .utility) {
            guard Core.ran(name, edition: edition, model: model) else { return }
            trace("\(name): the whole file deleted, the Neural Engine's edition in its place")
            await MainActor.run { Models.shared.refresh() }
        }
    }
}

/// When a transcription began, at the engine's call, for the seconds it spent
/// transcribing, on the work's thread.
private final class TimeBox: @unchecked Sendable {
    private let lock = NSLock()
    private var at: Date?

    func mark() {
        lock.lock()
        at = Date()
        lock.unlock()
    }

    /// mark, the first time only
    func start() {
        lock.lock()
        if at == nil { at = Date() }
        lock.unlock()
    }

    func since() -> Double {
        lock.lock()
        defer { lock.unlock() }
        return at.map { Date().timeIntervalSince($0) } ?? 0
    }
}
