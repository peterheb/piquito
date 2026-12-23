import SwiftUI

/// (languageName: Again.swift's, in the screen's language.)

/// The setup screen (ui/app.js, renderSetup; Android's Setup.kt): choose a
/// speech model and download it, or use a model file of one's own; a
/// download under way or paused, one that failed; a model file being copied
/// in; and iOS's own, the Neural Engine's encoder being compiled for this
/// device, the first time after an install or an update.
struct Setup: View {
    let waiting: Int

    var body: some View {
        let m = Models.shared
        if let c = m.copying {
            Copying(c: c)
        } else if let raw = Downloads.shared.state {
            // setup's model and the speaker models after it as one download,
            // one page, its figure going on where the model's ended
            // (Downloads.shown); any other a page of its own, its bar
            // starting empty, not drawn back from full
            let d = Downloads.shared.shown(raw)
            if d.step == .failed {
                Failed(d: d)
            } else {
                Downloading(d: d, waiting: waiting)
                    .id(Downloads.shared.setupModel?.name ?? d.name)
            }
        } else if Transcriber.shared.preparing {
            Preparing()
        } else {
            Choose(waiting: waiting)
        }
    }
}

/// The screen's frame (app.css, .pk-center > .pk-screen): a column 640 wide
/// at most, 20 in from a narrow window's sides and 40 from a wider one's,
/// what it says at its top and its foot at its bottom; taller than the
/// window, it scrolls, a phone's foot staying in sight (Footed).
private struct Screen<Top: View, Foot: View>: View {
    @ViewBuilder let top: Top
    @ViewBuilder let foot: Foot
    /// under the window's controls, where the column's top is under them
    @State private var clear = Clearance()

    var body: some View {
        GeometryReader { g in
            if g.size.width < 600 { phone } else { wide(g) }
        }
    }

    /// The whole window, its foot where a thumb is: the wordmark on the start
    /// screen's line (SetupWordmark), 16 in from the sides as every screen's
    /// (the layout audit, 2026-11-01), the foot at least 24 under the rest, 16
    /// of them its own.
    private var phone: some View {
        Footed {
            VStack(alignment: .leading, spacing: Space.space4) { top }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.top, clear.top)
                .windowControls($clear)
                .padding(.horizontal, 16)
                .padding(.top, 11)
                .padding(.bottom, Space.space2)
        } foot: {
            VStack(alignment: .leading, spacing: 0) { foot }
                .padding(.horizontal, 16)
                .padding(.top, Space.space3)
                .padding(.bottom, Space.space4)
        }
    }

    private func wide(_ g: GeometryProxy) -> some View {
        ScrollView {
            // its foot at the bottom of a box at least 520 tall, the box in
            // the window's middle while it fits and from its top where it
            // doesn't (app.css, .pk-screen): on the iPad Pro 13 the foot sat
            // at the window's bottom, 450 under the words.
            AtLeast(height: min(g.size.height, 520)) {
                // the screen's parts 24 apart (space-4), its foot at
                // least that under them and 24 from the bottom
                VStack(alignment: .leading, spacing: 0) {
                    VStack(alignment: .leading, spacing: Space.space4) { top }
                    Spacer(minLength: Space.space4)
                    VStack(alignment: .leading, spacing: 0) { foot }
                }
                .frame(maxWidth: 640, alignment: .leading)
                .padding(.top, clear.top)
                .windowControls($clear)
                // the wordmark on the start screen's line (SetupWordmark)
                .padding(.horizontal, 40)
                .padding(.top, 11)
                .padding(.bottom, Space.space4)
            }
            .frame(maxWidth: .infinity, minHeight: g.size.height)
        }
    }
}

/// Its one view at its own height, or at `height` where that is more, which
/// a Spacer in it fills: a box that grows with its words but never shrinks
/// under its least, whatever is offered round it.
private struct AtLeast: SwiftUI.Layout {
    let height: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: LayoutSubviews, cache: inout ())
        -> CGSize
    {
        guard let v = subviews.first else { return .zero }
        let own = v.sizeThatFits(ProposedViewSize(width: proposal.width, height: nil))
        // its own width, which the frame round it centres
        return CGSize(width: own.width, height: max(own.height, height))
    }

    func placeSubviews(
        in bounds: CGRect, proposal: ProposedViewSize, subviews: LayoutSubviews, cache: inout ()
    ) {
        subviews.first?.place(at: bounds.origin, proposal: ProposedViewSize(bounds.size))
    }
}

/// The screen's heading, and the words under it (.pk-intro).
private struct Intro: View {
    let title: String
    var text: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title).pk(PkType.lead).foregroundStyle(Pk.ink).accessibilityAddTraits(.isHeader)
            if let text {
                Text(text).font(PkType.body.font(15)).foregroundStyle(Pk.ink)
            }
        }
        // the title's line over and under its letters outside the 24 the
        // screen's parts stand apart: 24 ink to ink from the wordmark and to
        // the languages line
        .padding(.top, -6)
        .padding(.bottom, -5)
    }
}

/// The wordmark where the start screen's top row has it (TopRow: 11 down, in
/// the middle of the model menu's 40), so that it stays where it is as setup
/// gives way to the start screen: 24 down, setup's had sat 4 lower (the
/// iPhone 17e Simulator, 2026-12-21). Its line ends with the wordmark, so
/// that the parts under it keep their 24.
private struct SetupWordmark: View {
    var body: some View { OnLine { WordmarkButton() } }
}

/// Its one view in the middle of a 40 line, the line ending with it.
private struct OnLine: SwiftUI.Layout {
    private func down(_ h: CGFloat) -> CGFloat { max(0, (40 - h) / 2) }

    func sizeThatFits(proposal: ProposedViewSize, subviews: LayoutSubviews, cache: inout ())
        -> CGSize
    {
        guard let v = subviews.first else { return .zero }
        let own = v.sizeThatFits(.unspecified)
        return CGSize(width: own.width, height: down(own.height) + own.height)
    }

    func placeSubviews(
        in bounds: CGRect, proposal: ProposedViewSize, subviews: LayoutSubviews, cache: inout ()
    ) {
        guard let v = subviews.first else { return }
        let own = v.sizeThatFits(.unspecified)
        v.place(
            at: CGPoint(x: bounds.minX, y: bounds.minY + down(own.height)),
            proposal: ProposedViewSize(own))
    }
}

/// The wordmark as each screen's way to About (app.css, button.pk-wm).
struct WordmarkButton: View {
    var body: some View {
        Button {
            AppState.shared.about = true
        } label: {
            Wordmark().padding(.horizontal, 6).padding(.vertical, 4)
        }
        .buttonStyle(.plain)
        .padding(.horizontal, -6)
        .padding(.vertical, -4)
        .accessibilityLabel(L("about_open"))
    }
}

/// The choice (app.js, chooseHtml; Android's Setup): the person's
/// languages, with Change; one card, the model the core recommends for them
/// (editions.rs, recommend), with who made it, the languages it covers and
/// its details a tap away, and under it why it is recommended; its button;
/// and "Choose a different model", every model in the core's order as a
/// choice, with its accuracy in each of the person's languages and its
/// speed here (RankLine), the chosen one open, and under them the way to a
/// model file of one's own. Under either, How do I select a model? opens
/// the sheet that says how the list is ranked (RankHelp). The choice
/// follows the recommendation when the languages change, unless the person
/// picked another since.
private struct Choose: View {
    let waiting: Int
    @State private var choice: String?
    @State private var all = false
    @State private var editing = false
    @State private var helping = false

    var body: some View {
        let m = Models.shared
        let langs = m.languages
        let list = m.ranked(langs).filter(\.takes)
        let rec = list.first { $0.recommended } ?? list.first
        let pick = all ? (list.first { $0.name == choice } ?? rec) : rec
        let chosen = pick.flatMap { m.offer($0.name) }
        // beside the recommended one, a model for a language of its own
        // (editions.rs, recommend_set), downloaded with it
        let beside = list.filter { $0.beside != nil }
        let others = all ? [] : beside.compactMap { m.offer($0.name) }
        Screen {
            SetupWordmark()
            Intro(title: L("setup_title"))
            // the languages a part of their own (LanguagesLine's 24), the
            // switch between the recommendation and every model 16 over
            // what it shows (space-3), the cards 8 apart (space-2), the
            // card's note 16 under it
            VStack(alignment: .leading, spacing: 0) {
                LanguagesLine(text: L("setup_your_langs", languageList(langs))) {
                    editing = true
                }
                Picker(L("setup_legend"), selection: $all) {
                    Text(L("setup_show_recommended")).tag(false)
                    Text(L("setup_show_all")).tag(true)
                }
                .pickerStyle(.segmented)
                .labelsHidden()
                // 16 to the card's edge (space-3), past the 1 its border
                // stands outside it: 15 at 16
                .padding(.bottom, Space.space3 + 1)
                if !all, let rec, m.offer(rec.name) != nil {
                    VStack(spacing: Space.space2) {
                        ForEach([rec] + beside) { r in
                            if let o = m.offer(r.name) {
                                ModelChoice(o: o, on: true, radio: false, details: true) {
                                    Text(covers(o, r, langs, lacks: r.beside == nil))
                                        .fixedSize(horizontal: false, vertical: true)
                                }
                            }
                        }
                    }
                    let why = beside.isEmpty ? whyLine(rec, inList: false) : pairLine(rec, beside)
                    if !why.isEmpty {
                        Text(why)
                            .pk(PkType.small)
                            .font(PkType.small.font(14))
                            .foregroundStyle(Pk.inkMuted)
                            .fixedSize(horizontal: false, vertical: true)
                            // 16 from the card's edge to its ink (space-3),
                            // less the 1 its border stands outside it and the
                            // note's line over its letters: 18 at 14
                            .padding(.top, 12)
                            .padding(.horizontal, 2)
                    }
                    // 16 under the note, its target's 8 outside the stack
                    RankHelpLink { helping = true }.padding(.top, Space.space3)
                } else {
                    VStack(spacing: Space.space2) {
                        ForEach(list) { r in
                            if let o = m.offer(r.name) {
                                let on = r.name == pick?.name
                                ModelChoice(o: o, on: on, open: on, tap: { choice = r.name }) {
                                    RankLine(r: r, paired: !beside.isEmpty)
                                }
                            }
                        }
                    }
                    .accessibilityElement(children: .contain)
                    .accessibilityLabel(L("setup_legend"))
                    // 16 under the cards, its target's 8 outside the stack
                    RankHelpLink { helping = true }.padding(.top, Space.space3)
                    // a model file of one's own under every model's list, as
                    // the desktop's, 16 under the link over it
                    LinkButton(text: L("models_open_file")) { AppState.shared.pick = .model }
                        .padding(.horizontal, -4)
                        .padding(.vertical, -Space.space2)
                        .padding(.top, Space.space3)
                }
            }
        } foot: {
            if let chosen {
                let name = label(chosen.key)
                let get = ([chosen] + others).filter { !$0.have }
                let bytes = get.reduce(Int64(0)) { $0 + $1.bytes }
                let kept = get.reduce(Int64(0)) { $0 + $1.partial }
                let go =
                    get.isEmpty
                    ? L("setup_use", name)
                    : kept > 0
                        ? L("setup_download_rest", sizeText(bytes - kept))
                        : L("setup_download", sizeText(bytes))
                // the note and what waits 16 under the button and each other,
                // ink to ink: 16 less the line each has over its letters
                let note = !get.isEmpty && Speakers.shared.offer.map { !$0.have } == true
                VStack(alignment: .leading, spacing: 0) {
                    PkButton(
                        text: go, kind: .primary, large: true, stretch: true,
                        leading: get.isEmpty ? .check : .download
                    ) {
                        if get.isEmpty {
                            // of setup's two, for Automatic
                            Models.shared.use(chosen.name, alone: false)
                            Transcriber.shared.prepare()
                        } else {
                            Downloads.shared.start(chosen, with: others)
                        }
                    }
                    // what else the button downloads, said where it does (the
                    // desktop's go-note)
                    if note, let o = Speakers.shared.offer {
                        Text(L("setup_then_speakers", mb(o.bytes)))
                            .pk(PkType.small).foregroundStyle(Pk.inkMuted)
                            .padding(.top, 12)
                    }
                    if waiting > 0 {
                        Text(L("setup_waiting", count: waiting))
                            .pk(PkType.small).foregroundStyle(Pk.inkMuted)
                            .frame(maxWidth: .infinity, alignment: .trailing)
                            .padding(.top, note ? 11 : 13)
                    }
                }
            }
        }
        .sheet(isPresented: $editing) { LanguagesSheet() }
        .sheet(isPresented: $helping) { RankHelp() }
        // the choice follows the recommendation for the new languages, and
        // the switch's either way starts from it: the list with the
        // recommended one chosen, first
        .onChange(of: langs) { choice = nil }
        .onChange(of: all) { choice = nil }
    }

    /// Which of the two transcribes what (app.js, pairLine)
    private func pairLine(_ rec: Ranked, _ beside: [Ranked]) -> String {
        let m = Models.shared
        return L(
            "setup_why_pair", listed(beside.map { m.labelOf($0.name) }),
            languageList(beside.compactMap(\.beside)), m.labelOf(rec.name))
    }

    /// The languages of the person's it covers, then how many more, and
    /// those it lacks, but for one beside the recommended one, which is for
    /// its own language: "Covers English, Chinese and 12 more languages."
    private func covers(_ o: Offer, _ r: Ranked, _ langs: [String], lacks: Bool) -> String {
        let covered = langs.filter { o.entry.languages.contains($0) }
        let more = o.entry.languages.count - covered.count
        // "English, Chinese and 12 more": the person's languages listed with
        // commas, the sentence's own "and" before the count
        let line =
            more > 0
            ? L("setup_covers_more", count: more, covered.map(languageName).joined(separator: ", "))
            : L("setup_covers", languageList(covered))
        return r.lacks.isEmpty || !lacks
            ? line : line + " " + L("setup_lacks", languageList(r.lacks))
    }
}

/// How far, as the desktop's figure is set (.pk-figure, 700 64/0.9), at
/// the person's text size.
private struct Figure: View {
    let percent: Int
    @Environment(\.dynamicTypeSize) private var type

    var body: some View {
        Text(verbatim: "\(percent)%")
            .font(PkType.figure.font(64))
            .monospacedDigit()
            .foregroundStyle(Pk.ink)
            .frame(height: PkType.figure.scaled(type, 64) * 0.9)
    }
}

/// A download's bar (.pk-bar): 6 tall on sunk, its fill the waveform's blue
/// in the light theme and plume in the dark, ink-muted while stopped.
private struct Bar: View {
    let done: Double
    let stopped: Bool
    let label: String
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        GeometryReader { g in
            ZStack(alignment: .leading) {
                Capsule().fill(Pk.sunk)
                Capsule()
                    .fill(stopped ? Pk.inkMuted : scheme == .dark ? Pk.plume : Pk.wave)
                    .frame(width: g.size.width * min(max(done, 0), 1))
                    .animation(.easeOut(duration: 0.3), value: done)
            }
        }
        .frame(height: 6)
        .accessibilityElement()
        .accessibilityLabel(label)
        .accessibilityValue("\(percent(done))%")
    }
}

/// A figure and the words beside it, their feet level, or the words under
/// the figure where the line hasn't room (.pk-spread). Where widest is given,
/// a download's line at its widest beside 100% decides it, never shown: the
/// line, beside its figure, went under it as the speed and time left came,
/// and back as they went (the Android sweep, 2026-12-07).
private struct Spread<A: View, B: View>: View {
    var widest: String? = nil
    @ViewBuilder let a: A
    @ViewBuilder let b: B

    var body: some View {
        ViewThatFits(in: .horizontal) {
            ZStack {
                if let widest {
                    HStack(spacing: 16) {
                        Figure(percent: 100)
                        Text(verbatim: widest).font(PkType.stamp.font(13))
                    }
                    .hidden()
                    .accessibilityHidden(true)
                }
                HStack(alignment: .bottom) {
                    a
                    Spacer(minLength: 16)
                    b
                }
            }
            VStack(alignment: .leading, spacing: 16) {
                a
                b
            }
            // the column's width, the figure on its edge: narrower, the stack
            // was centred, 15 in from the words above (the layout audit)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

/// A download under way (app.js, downloadHtml): the model's, from where, how
/// far in a figure and in megabytes, at what speed and how long is left, its
/// bar, and the buttons to pause it or let it go.
private struct Downloading: View {
    let d: DownloadState
    let waiting: Int

    var body: some View {
        // the speaker models after setup's model, under its title
        let of = Downloads.shared.speakers ? Downloads.shared.setupModel?.name : nil
        let model = of ?? d.name
        // setup's several models as one: the general one, then the others
        let set = Downloads.shared.together
        let name = Models.shared.labelOf(of ?? set?.general ?? model)
        let others = (set?.others ?? (of == nil ? [] : Downloads.shared.setupOthers))
            .map(Models.shared.labelOf)
        let done = d.total > 0 ? Double(d.got) / Double(d.total) : 0
        let paused = d.step == .paused
        Screen {
            SetupWordmark()
            Intro(
                title: Downloads.shared.speakers && of == nil
                    ? L("download_title_speakers")
                    : others.isEmpty
                        ? L("download_title", name)
                        : L("download_title_pair", name, listed(others)),
                text: L("download_from", d.name, "models.piquito.net"))
            VStack(spacing: 12) {
                Spread(widest: widestLine(d)) {
                    // how much has come, while a file is checked as well: an
                    // edition's first file checked read 100% before the next
                    // took it back to its share (nano's slim .pkf, 30% of the
                    // Neural Engine's edition; Android's on Peter's S25, rc.3)
                    Figure(percent: percent(done))
                } b: {
                    Text(progressLine(d))
                        .font(PkType.stamp.font(13))
                        .foregroundStyle(Pk.inkMuted)
                        .padding(.bottom, 4)
                }
                Bar(done: done, stopped: d.step != .downloading, label: L("download_bar"))
            }
            .padding(.top, 8)
        } foot: {
            HStack(spacing: 8) {
                PkButton(
                    text: L(paused ? "download_resume" : "download_pause"),
                    kind: paused ? .primary : .plain, large: true
                ) {
                    if paused { Downloads.shared.retry() } else { Downloads.shared.pause() }
                }
                .disabled(d.step == .checking)
                PkButton(text: L("download_cancel"), kind: .ghost, large: true) {
                    Downloads.shared.cancel()
                }
                Spacer()
                if waiting > 0 {
                    Text(L("setup_waiting", count: waiting)).pk(PkType.small).foregroundStyle(
                        Pk.inkMuted)
                }
            }
        }
    }

    /// The line at its widest for this download, which Spread lays out by so
    /// that the line doesn't move as it changes: its total for what has come,
    /// three figures of speed and of minutes left (888.8 MB/s, 999 min), in
    /// the stamp's figures of one width. A gigabit line passes 100 MB/s and a
    /// slow one 100 minutes (Copilot's review of PR #26); past 999 minutes
    /// the line may still go under.
    private func widestLine(_ d: DownloadState) -> String {
        let total = mb(d.total)
        return L(
            "download_progress_speed", total, total,
            String(format: "%.1f", locale: AppLanguage.shared.locale, 888.8), timeLeft(999 * 60))
    }

    /// How far a download has got, in the desktop's words (app.js,
    /// updateDownload): "262 of 559 MB · 12.3 MB/s · about 30 s left".
    private func progressLine(_ d: DownloadState) -> String {
        let got = mb(d.got)
        let total = mb(d.total)
        switch d.step {
        case .checking: return L("download_checking")
        case .paused: return L("download_progress_paused", got, total)
        default:
            if d.step == .downloading && !Downloads.shared.online {
                return L("download_waiting")
            }
            if d.speed > 0 {
                return L(
                    "download_progress_speed", got, total,
                    String(format: "%.1f", locale: AppLanguage.shared.locale, d.speed / 1e6),
                    timeLeft(Double(d.total - d.got) / d.speed))
            }
            return L("download_progress", got, total)
        }
    }
}

/// A download that stopped (app.js, failedHtml): what stopped it, what it
/// has kept, whether it is trying again by itself, the particulars folded
/// away, and the ways on: try again, a model file of one's own, or let it go.
private struct Failed: View {
    let d: DownloadState
    @State private var open = false

    var body: some View {
        let done = d.total > 0 ? Double(d.got) / Double(d.total) : 0
        Screen {
            SetupWordmark()
            Intro(title: words(d.problem?.key, host: "models.piquito.net"))
            VStack(spacing: 10) {
                Bar(done: done, stopped: true, label: L("download_bar_stopped"))
                HStack {
                    HStack(spacing: 6) {
                        PkIcon.alert.frame(width: 16, height: 16)
                        Text(
                            d.got > 0
                                ? L("download_stopped_at", mb(d.got), mb(d.total))
                                : L("download_nothing_yet")
                        )
                        .pk(PkType.small)
                    }
                    .foregroundStyle(Pk.err)
                    Spacer()
                    if d.retry && !d.trying {
                        Text(L("download_retrying")).pk(PkType.small).foregroundStyle(Pk.inkMuted)
                    }
                }
            }
            if let detail = d.problem?.detail, !detail.isEmpty {
                VStack(alignment: .leading, spacing: 8) {
                    Button {
                        open.toggle()
                    } label: {
                        HStack(spacing: 6) {
                            PkIcon.down.frame(width: 16, height: 16).rotationEffect(
                                .degrees(open ? 0 : -90))
                            Text(L("download_details")).pk(PkType.ui)
                        }
                        .foregroundStyle(Pk.ink)
                    }
                    .buttonStyle(.plain)
                    if open {
                        Text(detail)
                            .font(PkType.stamp.font(13))
                            .foregroundStyle(Pk.ink)
                            .textSelection(.enabled)
                    }
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 12)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Pk.sunk, in: RoundedRectangle(cornerRadius: Radius.radiusUi))
            }
        } foot: {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 8) { buttons }
                VStack(alignment: .leading, spacing: 8) { buttons }
            }
        }
    }

    @ViewBuilder private var buttons: some View {
        PkButton(
            text: L(d.trying ? "download_trying" : "download_try_again"), kind: .primary,
            large: true
        ) {
            Downloads.shared.retry()
        }
        .disabled(d.trying)
        // a model file of one's own is no way on for the speaker models
        if !Downloads.shared.speakers {
            PkButton(text: L("models_open_file"), large: true) { AppState.shared.pick = .model }
        }
        PkButton(text: L("download_cancel"), kind: .ghost, large: true) {
            Downloads.shared.cancel()
        }
    }
}

/// A model file of one's own on its way in (Models.open), as a download is shown.
private struct Copying: View {
    let c: Copy

    var body: some View {
        let done = c.checking ? 1 : c.total > 0 ? Double(c.got) / Double(c.total) : 0
        Screen {
            SetupWordmark()
            Intro(title: L("copy_title"), text: c.name)
            VStack(spacing: 12) {
                Spread {
                    Figure(percent: percent(done))
                } b: {
                    Text(
                        c.checking
                            ? L("download_checking")
                            : c.total > 0
                                ? L("download_progress", mb(c.got), mb(c.total))
                                : L("setup_size", mb(c.got))
                    )
                    .font(PkType.stamp.font(13))
                    .foregroundStyle(Pk.inkMuted)
                    .padding(.bottom, 4)
                }
                Bar(done: done, stopped: false, label: L("copy_title"))
            }
            .padding(.top, 8)
        } foot: {
            PkButton(text: L("download_cancel"), kind: .ghost, large: true) {
                Models.shared.stopCopying()
            }
            .disabled(c.checking)
        }
    }
}

/// iOS's own: the Neural Engine's encoder compiled for this device, the
/// first time after an install or an update, about half a minute; the
/// spinner turns, there being no progress to show.
private struct Preparing: View {
    var body: some View {
        Screen {
            SetupWordmark()
            Intro(title: L("prepare_title", deviceKind), text: L("prepare_why"))
            // and from steady seconds the time it has taken, 15 to 20 s on
            // an iPhone 16e (Transcriber.preparing), so that the compile is
            // seen to go on (Transcriber.count); 20 apart, the spinner drawn
            // 7 past its 14 at twice its size
            HStack(spacing: 20) {
                Spinner().scaleEffect(2)
                Text(Transcriber.shared.count)
                    .font(PkType.body.font(15)).monospacedDigit().foregroundStyle(Pk.inkMuted)
            }
            .padding(.top, 16).padding(.leading, 8)
        } foot: {
            EmptyView()
        }
    }
}

/// The model in use on the start screen's top edge, a ghost button whose
/// menu is the desktop's (app.js, modelMenu): what the model in use is
/// asked, the models here to choose from, and Manage models. First,
/// Transcript, Verbatim or Clean, where the model in use writes both ways
/// (the catalog's clean, model.rs): one choice for every such model,
/// verbatim to begin with (AppState.clean). Then Automatic, where models
/// here divide the languages between them (Models.automatic), and each model
/// here by its full name, the one in use checked, and a model file of one's own while
/// it is in use. What each model is for, the others to download and Open a
/// model file are Manage models' (Add a model), where there is room to say
/// so.
struct ModelMenu: View {
    var body: some View {
        let m = Models.shared
        let s = AppState.shared
        let title =
            m.own.map { m.labelOf($0.path) } ?? m.offers.first { $0.name == m.model }.map {
                // both on Automatic: "Cohere nano + Haas"
                m.takers.reduce(label($0.key)) {
                    L("models_pair", $0, m.labelOf($1.name))
                }
            } ?? ""
        // the catalog model in use; a file of one's own is none's here, since
        // one that is a catalog model's .pkf byte for byte is taken in as
        // that model (Models.open), so its Transcript choice isn't offered
        let using = m.own == nil ? m.model.flatMap { m.offer($0) } : nil
        let auto = m.automatic
        let onAuto = !m.takers.isEmpty
        Menu {
            if using?.entry.clean == true {
                Section(L("models_transcript")) {
                    style(L("models_verbatim"), clean: false, on: !s.clean)
                    style(L("models_clean"), clean: true, on: s.clean)
                }
            }
            Section {
                // Automatic, where models here divide the languages, and
                // which it uses for which
                if let auto {
                    Toggle(
                        isOn: Binding(get: { onAuto }, set: { _ in if !onAuto { m.choose(nil) } })
                    ) {
                        Text(L("models_auto"))
                        Text(m.automaticLine(auto))
                    }
                }
                // the models here, and the one in use even where it isn't:
                // a retired model in use shows as its successor's row
                ForEach(m.offers.filter { $0.have || (m.own == nil && $0.name == m.model) }) { o in
                    let on = m.own == nil && !onAuto && o.name == m.model
                    // a toggle, as the speakers' menu has (Who, WhoItems): the
                    // chosen one's check in the menu's own column, at every
                    // text size; a checkmark label indented it 36 pt, and at
                    // AX sizes iOS drops a label's icon, which left none
                    // chosen (the iOS sweep, 2026-12-07)
                    Toggle(
                        isOn: Binding(
                            get: { on },
                            set: { _ in
                                guard !on, o.have else { return }
                                m.choose(o)
                            })
                    ) {
                        Text(full(o.key))
                        // a menu's own second line, small under the first:
                        // one's only language, or that it is for them all
                        if auto != nil {
                            Text(
                                o.entry.languages.count == 1 ? about(o.key) : L("models_for_all"))
                        }
                    }
                }
                if let own = m.own {
                    Toggle(m.labelOf(own.path), isOn: .constant(true))
                }
            }
            Section {
                Button(L("models_manage")) { AppState.shared.managing = true }
            }
        } label: {
            HStack(spacing: 6) {
                Text(title).font(PkType.ui.font(14)).lineLimit(2)
                PkIcon.down.frame(width: 16, height: 16)
            }
            .foregroundStyle(Pk.ink)
            .padding(.horizontal, 12)
            .frame(minHeight: 40)
        }
        // "Model: Cohere 2B": the name alone said nothing of what it was
        .accessibilityLabel(L("model_label", title))
        // its padding outside it, and the chevron's own 3.5 of its 16 (its stroke's
        // cap in): the chevron's ink on the column's edge, as the desktop's (the
        // layout audit: at -12 it stood 3.5 in)
        .padding(.trailing, -15.5)
    }

    /// Verbatim or Clean, a toggle as the models are; a choice that changes
    /// it says what it does.
    private func style(_ text: String, clean: Bool, on: Bool) -> some View {
        Toggle(
            text,
            isOn: Binding(
                get: { on },
                set: { _ in
                    guard !on else { return }
                    AppState.shared.clean = clean
                    AppState.shared.say(L(clean ? "models_clean_on" : "models_verbatim_on"))
                }))
    }
}
