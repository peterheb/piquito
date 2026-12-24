import SwiftUI
import UniformTypeIdentifiers

/// The app's window (Android's MainActivity, App): About; the setup screen
/// while there is no model, one is coming, or Core ML compiles the one in
/// use; the start screen; or a file at work and then its transcript; where
/// a list and what it opens fit side by side, the start screen's list
/// beside them (Side). Over it the toast, Manage models, and the picker of
/// a recording, a model file, or a recording found again (Locate…).
struct Root: View {
    @Environment(\.scenePhase) private var phase
    /// what the picker was opened for, kept for when it answers
    @State private var picked = AppState.Pick.media
    /// the window's height as if the keyboard weren't up
    @State private var tall: CGFloat = 0
    /// the name Rename's field holds while it is up

    /// What the player loads anew for.
    private struct Playing: Equatable {
        let step: Transcriber.Step
        let id: String
        let url: URL?
    }

    var body: some View {
        let s = AppState.shared
        let t = Transcriber.shared
        GeometryReader { g in
            // the side where a list and what it opens fit side by side:
            // 840 wide, which leaves the work 540, where its rows stack
            // (Rows, under 620) and Find keeps its field (FindLine); and 480
            // tall, which keeps a phone on its side one column.
            // The window's height, not what the keyboard leaves of it, which
            // on an 11-inch iPad on its side (834 tall) can be under 480 and
            // would change the layout under the field being typed in (as in
            // Android's app, b5cfeda)
            let sided = g.size.width >= 840 && max(g.size.height, tall) >= 480
            ZStack(alignment: .bottom) {
                Group {
                    if s.about {
                        About()
                    } else if t.step == .none && s.setup {
                        Setup(waiting: s.waiting != nil ? 1 : 0)
                    } else if sided {
                        Side()
                    } else if t.step == .none {
                        Ready()
                    } else {
                        Work()
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                // over Manage models while it is up, which has it too: an
                // edit's Undo first, then what was said, then the speaker
                // model's download as it goes, but for on the setup screen,
                // whose own title and bar say it
                let onSetup = !s.about && t.step == .none && s.setup
                // a transcription said to VoiceOver as it goes
                Telling()
                if !s.managing {
                    if let gone = Recents.shared.parting {
                        UndoToast(text: L("recent_deleted", gone.name)) { Recents.shared.keep() }
                            .padding(.horizontal, 16)
                            .padding(.bottom, 24)
                    } else if let u = s.undo {
                        UndoToast(text: u.text) { s.undoLast() }
                            .padding(.horizontal, 16)
                            .padding(.bottom, 24)
                    } else if let toast = s.toast ?? (onSetup ? nil : s.speakersNote) {
                        Toast(text: toast, err: s.toast != nil && s.toastErr)
                            .padding(.horizontal, 16)
                            .padding(.bottom, 24)
                            .allowsHitTesting(false)
                    }
                }
            }
        }
        .background {
            GeometryReader { w in
                Color.clear.onChange(of: w.size.height, initial: true) { _, h in tall = h }
                    #if DEBUG
                        .onChange(of: "\(w.size) \(w.safeAreaInsets)", initial: true) { _, s in
                            trace("window: \(s)")
                        }
                    #endif
            }
            .ignoresSafeArea(.keyboard)
        }
        // the ground to the window's every edge, its safe areas too: a window
        // on the iPad showed the system's grey under the rows (2026-11-01)
        .background { Pk.ground.ignoresSafeArea() }
        .tint(Pk.ink)
        .fileImporter(
            isPresented: Binding(get: { s.pick != nil }, set: { if !$0 { s.pick = nil } }),
            // a .pkf has no type of its own to ask for
            allowedContentTypes: s.pick == .model ? [.item] : [.audio, .movie]
        ) { r in
            if case .success(let url) = r { opened(url) }
        }
        .onChange(of: s.pick) { if let p = s.pick { picked = p } }
        // a recording sent to Piquito from another app
        .onOpenURL { s.received($0) }
        .sheet(isPresented: Binding(get: { s.managing }, set: { s.managing = $0 })) {
            Manage().presentationBackground(Pk.ground)
        }
        // Select language (AppLanguage), from its keys on any screen with no
        // sheet up, or from the L on About's garden
        .background {
            Button("") { AppLanguage.shared.asking = true }
                .keyboardShortcut("l", modifiers: [.control, .option, .shift])
                .opacity(0)
                .accessibilityHidden(true)
        }
        .sheet(
            isPresented: Binding(
                get: { AppLanguage.shared.asking }, set: { AppLanguage.shared.asking = $0 })
        ) {
            SelectLanguage().presentationBackground(Pk.ground)
        }
        // Rename, from the Speakers menu and Who's speaking: the speaker's
        // card (SpeakerCard), a sheet, where iOS's alert had a field alone
        .sheet(
            item: Binding(
                get: { s.renaming.map(Renaming.init) }, set: { if $0 == nil { s.renaming = nil } })
        ) {
            SpeakerCard(n: $0.id).presentationBackground(Pk.ground)
        }
        // Transcribe again, from a mark or the model's menu under the name
        .sheet(item: Binding(get: { s.again }, set: { s.again = $0 })) {
            AgainSheet(open: $0).presentationBackground(Pk.ground)
        }
        // Saved speakers, from the Speakers menu and the line under the strip
        .sheet(
            isPresented: Binding(
                get: { Voices.shared.showing }, set: { Voices.shared.showing = $0 })
        ) {
            SavedSpeakers().presentationBackground(Pk.ground)
        }
        // the speaker model, asked for the first time either switch needs it:
        // the start screen's is on once its download is asked for, cancelled
        // it stays off; a transcript's finds its speakers once it is here
        .alert(
            L("speakers_ask_title"),
            isPresented: Binding(
                get: { s.askSpeakers != nil }, set: { if !$0 { s.askSpeakers = nil } }),
            presenting: s.askSpeakers
        ) { ask in
            Button(L("ask_cancel"), role: .cancel) {}
            Button(L("speakers_download")) { s.downloadSpeakers(for: ask) }
        } message: { _ in
            // after an update of the app that added to the set: what is
            // missing, in words that hold whatever the set holds
            let o = Speakers.shared.offer
            Text(
                o?.some == true
                    ? L("speakers_ask_more", mb(o?.bytes ?? 0))
                    : L("speakers_ask_about", mb(o?.bytes ?? 0), Speakers.most))
        }
        // the speaker model downloaded for the switch on a transcript: the
        // speakers of the transcript shown found, where it has none (app.js,
        // diarizerDownload). One downloaded for the start screen's switch
        // finds none: that switch is for the next transcription
        .onChange(of: Speakers.shared.offer?.have == true) { had, has in
            let review = t.step == .done || t.step == .stopped
            if has && !had && s.findAfter && review && Speakers.present(t.segments).isEmpty {
                Speakers.shared.find { s.say($0, err: true) }
            }
            if has { s.findAfter = false }
        }
        // the finished transcript's recording, ready to play; another's let
        // go. Where it can't be played, the strip says why in its times'
        // place, and Locate… finds it again
        .onChange(of: Playing(step: t.step, id: t.id, url: t.url), initial: true) { load() }
        // a model downloaded, said so
        .onChange(of: Models.shared.news, initial: true) {
            if let n = Models.shared.news {
                s.say(n)
                Models.shared.news = nil
            }
        }
        // the model running other than it should, said so
        .onChange(of: Models.shared.warning, initial: true) {
            if let w = Models.shared.warning {
                s.say(w, err: true)
                Models.shared.warning = nil
            }
        }
        // the recording that waited for a model, once there is one
        .onChange(of: s.setup, initial: true) { startWaiting() }
        .onChange(of: s.waiting) { startWaiting() }
        // the transcript's audio stops with the screen; the transcription
        // goes on. Back on the screen, a model a download brought while the
        // app was away is prepared
        .onChange(of: phase) {
            if phase == .background {
                Player.shared.pause()
                // a transcript deleted with its Undo still offered goes now,
                // while the app can still do it: one left for later came back
                // if iOS ended the app meanwhile
                Recents.shared.letGo()
            }
            if phase == .active {
                Transcriber.shared.prepareIfNew()
                // a model list ranked before the speed probe's answer
                Models.shared.checkSpeeds()
            }
        }
        // the models folder put right (Models.start); a download a run before
        // began goes on; Core ML compiles a Neural Engine edition's encoder
        // the first time after an install or an update, which the setup
        // screen says
        .task {
            await Models.shared.start()
            Speakers.shared.load()
            Voices.shared.refresh()
            Downloads.shared.resumeAfterLaunch()
            Transcriber.shared.prepareIfNew()
            await Transcriber.shared.settleWaiting()
            #if DEBUG
                debugArguments()
            #endif
        }
    }

    #if DEBUG
        /// For a device or a Simulator with no one tapping, through devicectl
        /// or simctl: -open NAME transcribes Application Support/bench/NAME,
        /// and -receive NAME a copy of it as iOS sends one (Open in);
        /// -recent opens the newest transcript of the list; -play SECONDS plays
        /// it from there, and -seek SECONDS puts the playhead there, two
        /// seconds on, at rest; -find WORDS searches it, and with -typing as typed,
        /// the keyboard up; -landscape turns a phone on its side; -show about
        /// or manage opens that, and with about, -sheet privacy or notices one
        /// of its sheets;
        /// -download english or multilingual downloads that model (its server
        /// PIQUITO_MODEL_BASE, where the environment gives one), and with it
        /// -pauseAfter S pauses it S seconds on, and -resumeAfter S goes on S
        /// seconds after that; -pretend setup, download, checking, paused,
        /// failed, preparing, loading, transcribing, error or toast shows that
        /// state, with nothing downloaded or transcribed. With speakers
        /// (-speakers YES turns the switch on for the run): -findSpeakers finds
        /// those of the transcript opened; -who N finds speaker N; -moveRow I N
        /// gives sentence I to speaker N, as Change speaker does; -rename N
        /// asks to rename speaker N, their card, and with -typed TEXT that in
        /// its field; -name N NAME, as often as there are speakers to name,
        /// names speaker N once the transcript is done and its speakers
        /// heard; -show voices opens Saved speakers; -askSpeakers asks to
        /// download their model. -switch YES or NO sets the start screen's switch as a tap
        /// does, and -acceptAsk answers its question with Download;
        /// -dropSpeakers deletes the speaker model first; -toggleSpeakers
        /// presses the switch on the transcript opened, after -findSpeakers
        /// where both; -quietAfter S turns the speakers off S seconds into a
        /// run that is finding them. -only turns Only matches on once the search is set, and
        /// -flipOnly S turns it again S seconds on, -flips N that many times,
        /// S seconds apart. -awake keeps the screen on for the run, for a
        /// phone driven from a Mac (a UI test), where a transcription's end
        /// would let it lock again; -unsee has the line about the recognized
        /// mark shown again, after a test answered it. (A default's own -key
        /// value, as -times YES, sets it for the run.)
        private func debugArguments() {
            let args = CommandLine.arguments
            let s = AppState.shared
            if args.contains("-unsee") {
                UserDefaults.standard.removeObject(forKey: "recognizedSeen")
            }
            if args.contains("-awake") {
                UIApplication.shared.isIdleTimerDisabled = true
                Timer.scheduledTimer(withTimeInterval: 5, repeats: true) { _ in
                    Task { @MainActor in UIApplication.shared.isIdleTimerDisabled = true }
                }
            }
            func value(_ flag: String) -> String? {
                guard let i = args.firstIndex(of: flag), i + 1 < args.count else { return nil }
                return args[i + 1]
            }
            let bench = FileManager.default.urls(
                for: .applicationSupportDirectory, in: .userDomainMask)[0]
                .appendingPathComponent("bench")
            if let name = value("-open") { s.start(bench.appendingPathComponent(name)) }
            // as iOS sends a file: a copy in Documents/Inbox
            if let name = value("-receive") {
                let inbox = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[
                    0
                ]
                .appendingPathComponent("Inbox", isDirectory: true)
                try? FileManager.default.createDirectory(
                    at: inbox, withIntermediateDirectories: true)
                let copy = inbox.appendingPathComponent(name)
                try? FileManager.default.removeItem(at: copy)
                try? FileManager.default.copyItem(at: bench.appendingPathComponent(name), to: copy)
                s.received(copy)
            }
            if args.contains("-recent"), let first = Recents.shared.items.first {
                s.openRecent(first.id)
            }
            if let t = value("-play").flatMap(Double.init) {
                Task {
                    while !Player.shared.ready { try? await Task.sleep(for: .milliseconds(100)) }
                    Player.shared.seek(t, play: true)
                }
            }
            if let t = value("-seek").flatMap(Double.init) {
                Task {
                    while !Player.shared.ready { try? await Task.sleep(for: .milliseconds(100)) }
                    try? await Task.sleep(for: .seconds(2))
                    Player.shared.seek(t, play: false)
                }
            }
            if args.contains("-landscape"),
                let scene = UIApplication.shared.connectedScenes.first(where: {
                    $0 is UIWindowScene
                }) as? UIWindowScene
            {
                scene.requestGeometryUpdate(.iOS(interfaceOrientations: .landscapeRight)) {
                    trace("landscape: \($0.localizedDescription)")
                }
            }
            if let q = value("-find") {
                s.finder.open = true
                if args.contains("-typing") {
                    // the field opened empty takes the keyboard, as the glass's does; then the words
                    Task {
                        try? await Task.sleep(for: .seconds(1))
                        s.finder.query = q
                    }
                } else {
                    s.finder.query = q
                }
            }
            if let key = value("-download"),
                let o = Models.shared.offers.first(where: { $0.key == key })
            {
                Downloads.shared.start(o)
                let pause = value("-pauseAfter").flatMap(Double.init)
                let resume = value("-resumeAfter").flatMap(Double.init)
                Task {
                    if let pause {
                        try? await Task.sleep(for: .seconds(pause))
                        Downloads.shared.pause()
                    }
                    if let resume {
                        try? await Task.sleep(for: .seconds(resume))
                        Downloads.shared.start(o)
                    }
                }
            }
            // the speakers' steps, once the transcript opened is on the screen
            let who = value("-who").flatMap(Int.init)
            let move = value("-moveRow").flatMap(Int.init)
            let to = args.firstIndex(of: "-moveRow").flatMap {
                $0 + 2 < args.count ? Int(args[$0 + 2]) : nil
            }
            let rename = value("-rename").flatMap(Int.init)
            let flip = value("-flipOnly").flatMap(Double.init)
            if args.contains("-dropSpeakers") { _ = Speakers.shared.delete(part: false) }
            if let on = value("-switch") {
                s.switchSpeakers(on == "YES")
                if args.contains("-acceptAsk"), let ask = s.askSpeakers {
                    s.askSpeakers = nil
                    s.downloadSpeakers(for: ask)
                }
            }
            if let after = value("-quietAfter").flatMap(Double.init) {
                Task {
                    while !(Transcriber.shared.running && Transcriber.shared.diarizing) {
                        try? await Task.sleep(for: .milliseconds(100))
                    }
                    try? await Task.sleep(for: .seconds(after))
                    Transcriber.shared.quiet()
                }
            }
            let toggle = args.contains("-toggleSpeakers")
            // -name N NAME, each: once the transcript is done, and five
            // seconds on for its speakers to be heard (Voices.hear)
            let naming = args.indices.filter { args[$0] == "-name" && $0 + 2 < args.count }
                .compactMap { i in Int(args[i + 1]).map { ($0, args[i + 2]) } }
            if !naming.isEmpty {
                Task {
                    let t = Transcriber.shared
                    try? await Task.sleep(for: .seconds(1))
                    while t.running { try? await Task.sleep(for: .milliseconds(100)) }
                    try? await Task.sleep(for: .seconds(5))
                    for (n, name) in naming {
                        s.renameSpeaker(n, name)
                        try? await Task.sleep(for: .seconds(1))
                    }
                }
            }
            SpeakerCard.typed = value("-typed")
            if args.contains("-findSpeakers") || who != nil || move != nil || rename != nil
                || args.contains("-only") || flip != nil || toggle
            {
                Task {
                    try? await Task.sleep(for: .seconds(1))
                    if args.contains("-findSpeakers") {
                        Speakers.shared.find { s.say($0, err: true) }
                        while Speakers.shared.finding {
                            try? await Task.sleep(for: .milliseconds(100))
                        }
                    }
                    let t = Transcriber.shared
                    // with -open, once its transcription is done and three seconds on
                    if toggle, t.running {
                        while t.running { try? await Task.sleep(for: .milliseconds(100)) }
                        try? await Task.sleep(for: .seconds(3))
                    }
                    if toggle { s.toggleSpeakers() }
                    if let who { s.finder.findWho(who) }
                    if let move, let to, move < t.segments.count, let n = t.segments[move].speaker {
                        let seg = t.segments[move]
                        s.moveSpeaker(
                            Speakers.Turn(
                                from: move, to: move, speaker: n, start: seg.start, end: seg.end),
                            to: to, fresh: !Speakers.present(t.segments).contains(to))
                    }
                    if let rename { s.renaming = rename }
                    if args.contains("-only") { s.finder.only = true }
                    if let flip {
                        for _ in 0..<(value("-flips").flatMap(Int.init) ?? 1) {
                            try? await Task.sleep(for: .seconds(flip))
                            s.finder.only.toggle()
                        }
                    }
                }
            }
            if args.contains("-askSpeakers") { s.askSpeakers = .setting }
            switch value("-show") {
            case "about": s.about = true
            case "manage": s.managing = true
            case "voices": Voices.shared.showing = true
            default: break
            }
            // a state as it would be, which no one taps to, for the screenshots
            let english = "parakeet-tdt-0.6b-v2"
            let size: Int64 = 624_480_196
            switch value("-pretend") {
            case "setup": s.pretendSetup = true
            case "download":
                Downloads.shared.pretend(
                    DownloadState(
                        name: english, step: .downloading, got: 262_000_000, total: size,
                        speed: 14_200_000))
            case "checking":
                Downloads.shared.pretend(
                    DownloadState(name: english, step: .checking, got: size, total: size))
            case "paused":
                Downloads.shared.pretend(
                    DownloadState(name: english, step: .paused, got: 262_000_000, total: size))
            case "failed":
                Downloads.shared.pretend(
                    DownloadState(
                        name: english, step: .failed, got: 262_000_000, total: size,
                        problem: DownloadProblem(key: "download.not_answering")))
            case "preparing": Transcriber.shared.pretend(preparing: true)
            case "loading":
                Transcriber.shared.pretend(.loading, name: "Interview with the author.m4a", done: 0)
            case "transcribing":
                Transcriber.shared.pretend(
                    .transcribing, name: "Interview with the author.m4a", done: 0.37, duration: 2712
                )
            case "error":
                Transcriber.shared.pretend(
                    .error, name: "Interview with the author.m4a", done: 0,
                    error: L("problem_unexpected"))
            case "toast": s.toast = L("models_using", L("catalog_english"))
            default: break
            }
        }
    #endif

    /// A file the picker gave, for what it was opened for.
    private func opened(_ url: URL) {
        let s = AppState.shared
        let t = Transcriber.shared
        switch picked {
        case .media:
            s.start(url)
        case .model:
            Models.shared.open(url) { said, ok in s.say(said, err: !ok) }
        case .locate:
            // the transcript's recording, picked again where it is now, if it
            // is the one transcribed (Recents.relink); the player then loads it
            if Recents.shared.relink(t.id, url) {
                t.relocated(url)
            } else {
                s.say(L("play_not_it"), err: true)
            }
        }
    }

    private func load() {
        let t = Transcriber.shared
        guard t.step == .done || t.step == .stopped else {
            Player.shared.release()
            return
        }
        var url = t.url
        if t.reopened, let item = Recents.shared.items.first(where: { $0.id == t.id }) {
            let src = Recents.shared.source(item)
            t.why = src.why
            t.locate = src.locate
            url = src.url
        }
        guard let url else { return }
        let key = "\(t.id) \(url.path)"
        if Player.shared.loaded == key { return }
        Player.shared.load(key, url) {
            t.why = L("play_cant_ios")
            t.locate = false
        }
    }

    private func startWaiting() {
        let s = AppState.shared
        if !s.setup, let w = s.waiting, Transcriber.shared.step == .none {
            s.waiting = nil
            s.start(w)
        }
    }
}

/// The speaker whose card is up (AppState.renaming), for the sheet.
private struct Renaming: Identifiable {
    let id: Int
}

/// A transcription said to VoiceOver as it goes (the desktop's, app.js,
/// tell; Android's in MainActivity), which the ring's percentage did only to
/// one who went to it: its start; 25, 50 and 75%, each at least 20 s after
/// the last thing said, so that a short one says little more than its start
/// and end and a long one about every quarter; and its end, finished or
/// failed, but not stopped, which the person did. A transcript opened again
/// is done without having run.
private struct Telling: View {
    @State private var teller = Teller()

    var body: some View {
        let t = Transcriber.shared
        Color.clear
            .frame(width: 0, height: 0)
            .accessibilityHidden(true)
            .onChange(of: t.step) { teller.heard(t) }
            .onChange(of: t.done) { teller.heard(t) }
    }
}

/// What Telling has said of the transcription under way so far.
@MainActor private final class Teller {
    private var was = Transcriber.Step.none
    private var told = 0
    private var at = Date.distantPast

    func heard(_ t: Transcriber) {
        let step = t.step
        let running = t.running
        let wasRunning = was == .loading || was == .reading || was == .transcribing
        if running && !wasRunning {
            say(L("say_transcribing", t.name))
            told = 0
            at = Date()
        } else if wasRunning && step == .done {
            say(L("say_done", t.name))
        } else if wasRunning && step == .error {
            say(L("say_failed", t.name))
        } else if step == .transcribing {
            let q = min(Int(t.done * 4), 3)
            if q > told && Date().timeIntervalSince(at) >= 20 {
                told = q
                at = Date()
                say(L("say_part", q * 25))
            }
        }
        was = step
    }
}
