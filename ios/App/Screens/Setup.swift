import SwiftUI

/// (languageName: Again.swift's, the screen's language, English.)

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
        } else if let d = Downloads.shared.state {
            if d.step == .failed { Failed(d: d) } else { Downloading(d: d, waiting: waiting) }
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
/// window, it scrolls.
private struct Screen<Top: View, Foot: View>: View {
    @ViewBuilder let top: Top
    @ViewBuilder let foot: Foot
    /// under the window's controls, where the column's top is under them
    @State private var clear = Clearance()

    var body: some View {
        GeometryReader { g in
            let narrow = g.size.width < 600
            ScrollView {
                // its foot at the bottom of a box at least 520 tall, the box in
                // the window's middle while it fits and from its top where it
                // doesn't (app.css, .pk-screen): on the iPad Pro 13 the foot sat
                // at the window's bottom, 450 under the words. A phone's box is
                // the window's height, its foot where a thumb is.
                AtLeast(height: narrow ? g.size.height : min(g.size.height, 520)) {
                    VStack(alignment: .leading, spacing: 0) {
                        // 24, as the start screen's (20 before; the desktop's .pk-screen)
                        VStack(alignment: .leading, spacing: 24) { top }
                        Spacer(minLength: 20)
                        VStack(alignment: .leading, spacing: 0) { foot }
                    }
                    .frame(maxWidth: 640, alignment: .leading)
                    .padding(.top, clear.top)
                    .windowControls($clear)
                    // a phone's 16, as every screen's (the layout audit, 2026-11-01)
                    .padding(.horizontal, narrow ? 16 : 40)
                    .padding(.top, 28)
                    .padding(.bottom, 24)
                }
                .frame(maxWidth: .infinity, minHeight: g.size.height)
            }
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

/// The choice (app.js, chooseHtml; the 1.0 mocks' PhoneFirstRun): the
/// person's languages, with Change; one card, the model the core's best_for
/// starts the first of them on here (ModelView.best_in), with the languages
/// it covers and its other size; its button; and "Choose a different
/// model", every model as a choice with its accuracy in the first language,
/// and under them the way to a model file of one's own.
private struct Choose: View {
    let waiting: Int
    @State private var choice = ""
    @State private var all = false
    @State private var editing = false

    var body: some View {
        let m = Models.shared
        let langs = m.languages
        let first = langs.first ?? "en"
        let rec = m.best(for: first) ?? m.offers.first
        let list = m.models(for: first) + m.offers.filter { !$0.entry.languages.contains(first) }
        let chosen = all ? (list.first { $0.name == choice } ?? rec) : rec
        Screen {
            WordmarkButton()
            Intro(title: L("setup_title"))
            VStack(alignment: .leading, spacing: 10) {
                HStack(alignment: .firstTextBaseline) {
                    Text(L("setup_your_langs", languageList(langs)))
                        .pk(PkType.small).foregroundStyle(Pk.inkMuted)
                    Spacer(minLength: 12)
                    LinkButton(text: L("setup_change")) { editing = true }
                }
                if !all, let rec {
                    Recommended(
                        o: rec, covers: langs.filter { rec.entry.languages.contains($0) },
                        note: m.otherSize(rec, first))
                } else {
                    VStack(spacing: 12) {
                        ForEach(list) { o in
                            Card(o: o, lang: first, on: o.name == chosen?.name) { choice = o.name }
                        }
                    }
                    .accessibilityElement(children: .contain)
                    .accessibilityLabel(L("setup_legend"))
                }
            }
        } foot: {
            if let chosen {
                let name = label(chosen.key)
                let go =
                    chosen.have
                    ? L("setup_use", name)
                    : chosen.partial > 0
                        ? L("setup_download_rest", sizeText(chosen.bytes - chosen.partial))
                        : L("setup_download", sizeText(chosen.bytes))
                VStack(alignment: .leading, spacing: 16) {
                    PkButton(
                        text: go, kind: .primary, large: true, stretch: true,
                        leading: chosen.have ? .check : .download
                    ) {
                        if chosen.have {
                            Models.shared.use(chosen.name)
                            Transcriber.shared.prepare()
                        } else {
                            Downloads.shared.start(chosen, speakers: true)
                        }
                    }
                    // what else the button downloads, said where it does (the
                    // desktop's go-note)
                    if !chosen.have, let o = Speakers.shared.offer, !o.have {
                        Text(L("setup_then_speakers", mb(o.bytes)))
                            .pk(PkType.small).foregroundStyle(Pk.inkMuted)
                    }
                    ViewThatFits(in: .horizontal) {
                        HStack {
                            other
                            Spacer(minLength: 16)
                            waitingLine
                        }
                        VStack(alignment: .leading, spacing: 16) {
                            other
                            waitingLine
                        }
                    }
                }
            }
        }
        .sheet(isPresented: $editing) { LanguagesSheet() }
    }

    /// "Choose a different model" under the card; under the list, a model
    /// file of one's own
    @ViewBuilder private var other: some View {
        if all {
            LinkButton(text: L("models_open_file")) { AppState.shared.pick = .model }
        } else {
            LinkButton(text: L("setup_other")) {
                choice = Models.shared.best(for: Models.shared.languages.first ?? "en")?.name ?? ""
                all = true
            }
        }
    }

    @ViewBuilder private var waitingLine: some View {
        if waiting > 0 {
            Text(L("setup_waiting", count: waiting)).pk(PkType.small).foregroundStyle(Pk.inkMuted)
        }
    }
}

/// First run's one card (.pk-choice.pk-rec): the model's name, its size or
/// that it is here, and the languages of the person's it covers, with the
/// line on its family's other size; in an ink ring, as a choice made.
private struct Recommended: View {
    let o: Offer
    let covers: [String]
    let note: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            ViewThatFits(in: .horizontal) {
                HStack(alignment: .firstTextBaseline) {
                    title.fixedSize()
                    Spacer(minLength: 12)
                    size
                }
                VStack(alignment: .leading, spacing: 2) {
                    title
                    size
                }
            }
            Text(
                ([L("setup_covers", languageList(covers))] + (note.map { [$0] } ?? []))
                    .joined(separator: " ")
            )
            .pk(PkType.small)
            .foregroundStyle(Pk.inkMuted)
            .fixedSize(horizontal: false, vertical: true)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 16)
        .padding(.vertical, 18)
        .background(Pk.ground, in: RoundedRectangle(cornerRadius: Radius.radiusUi))
        .overlay { RoundedRectangle(cornerRadius: Radius.radiusUi).stroke(Pk.ink, lineWidth: 2) }
        .accessibilityElement(children: .combine)
    }

    private var title: some View {
        Text(label(o.key)).font(PkType.figure.font(18)).tracking(-0.18).foregroundStyle(Pk.ink)
    }

    private var size: some View {
        Text(o.have ? L("models_downloaded") : sizeText(o.bytes))
            .font(PkType.stamp.font(13)).foregroundStyle(Pk.inkMuted).lineLimit(1)
    }
}

/// A model's card in the list (.pk-choice): its radio, its name, its size
/// or that it is here; under them its accuracy in the first language as
/// dots, and its languages, the count of several. The one chosen on the
/// ground in an ink ring, the others on surface.
private struct Card: View {
    let o: Offer
    let lang: String
    let on: Bool
    let choose: () -> Void

    var body: some View {
        let size = Text(o.have ? L("models_downloaded") : sizeText(o.bytes))
            .font(PkType.stamp.font(13))
            .foregroundStyle(Pk.inkMuted)
            .lineLimit(1)
        VStack(alignment: .leading, spacing: 4) {
            // the size under the name where there is no room beside it
            ViewThatFits(in: .horizontal) {
                HStack(alignment: .firstTextBaseline, spacing: 12) {
                    radio
                    title.fixedSize()
                    Spacer()
                    size
                }
                VStack(alignment: .leading, spacing: 2) {
                    HStack(alignment: .firstTextBaseline, spacing: 12) {
                        radio
                        title
                    }
                    size.padding(.leading, 30)
                }
            }
            HStack(spacing: 10) {
                Dots(n: Again.dots(o.entry, lang))
                Text(languagesOf(o)).pk(PkType.small).foregroundStyle(Pk.inkMuted)
            }
            .padding(.leading, 30)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 16)
        .padding(.vertical, 14)
        .background(
            on ? Pk.ground : Pk.surface, in: RoundedRectangle(cornerRadius: Radius.radiusUi)
        )
        .overlay {
            if on { RoundedRectangle(cornerRadius: Radius.radiusUi).stroke(Pk.ink, lineWidth: 2) }
        }
        .contentShape(Rectangle())
        .onTapGesture(perform: choose)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(on ? [.isButton, .isSelected] : [.isButton])
        .accessibilityAction { choose() }
    }

    private var radio: some View {
        Radio(on: on).frame(width: 18).alignmentGuide(.firstTextBaseline) {
            $0[VerticalAlignment.center] + 5
        }
    }

    private var title: some View {
        Text(label(o.key))
            .font(PkType.figure.font(16))
            .tracking(-0.16)
            .foregroundStyle(Pk.ink)
    }
}

/// What a model transcribes, in a few words: "14 languages", or its one.
func languagesOf(_ o: Offer) -> String {
    o.entry.languages.count > 1
        ? L("models_n_languages", o.entry.languages.count)
        : languageName(o.entry.languages.first ?? "en")
}

/// A radio button in ink, as the desktop's takes the accent color, 16 across.
private struct Radio: View {
    let on: Bool

    var body: some View {
        ZStack {
            Circle().stroke(on ? Pk.ink : Pk.inkMuted, lineWidth: 1.5)
            if on { Circle().fill(Pk.ink).frame(width: 8, height: 8) }
        }
        .frame(width: 16, height: 16)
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
/// the figure where the line hasn't room (.pk-spread).
private struct Spread<A: View, B: View>: View {
    @ViewBuilder let a: A
    @ViewBuilder let b: B

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(alignment: .bottom) {
                a
                Spacer(minLength: 16)
                b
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
        let name = Models.shared.offers.first { $0.name == d.name }.map { label($0.key) } ?? d.name
        let done = d.total > 0 ? Double(d.got) / Double(d.total) : 0
        let paused = d.step == .paused
        Screen {
            WordmarkButton()
            Intro(
                title: Downloads.shared.speakers
                    ? L("download_title_speakers") : L("download_title", name),
                text: L("download_from", d.name, "models.pktito.net"))
            VStack(spacing: 12) {
                Spread {
                    Figure(percent: percent(d.step == .checking ? 1 : done))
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
                    String(format: "%.1f", locale: Locale.current, d.speed / 1e6),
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
            WordmarkButton()
            Intro(title: words(d.problem?.key, host: "models.pktito.net"))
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
        PkButton(text: L("models_open_file"), large: true) { AppState.shared.pick = .model }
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
            WordmarkButton()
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
            WordmarkButton()
            Intro(title: L("prepare_title", deviceKind), text: L("prepare_why"))
            Spinner().scaleEffect(2).padding(.top, 16).padding(.leading, 8)
        } foot: {
            EmptyView()
        }
    }
}

/// The model in use on the start screen's top edge, a ghost button whose
/// menu is the desktop's (app.js, modelMenu): each catalog model for what
/// it is for and whether it is here, the one in use checked; a model file
/// of one's own while it is in use; Open a model file; and Manage models.
/// A model that is not here is downloaded.
struct ModelMenu: View {
    var body: some View {
        let m = Models.shared
        let title =
            m.own?.lastPathComponent ?? m.offers.first { $0.name == m.model }.map {
                label($0.key)
            } ?? ""
        Menu {
            ForEach(m.offers) { o in
                let on = m.own == nil && o.name == m.model
                // a toggle, as the speakers' menu has (Who, WhoItems): the
                // chosen one's check in the menu's own column, at every text
                // size; a checkmark label indented it 36 pt, and at AX sizes
                // iOS drops a label's icon, which left none chosen (the iOS
                // sweep, 2026-12-07)
                Toggle(
                    isOn: Binding(
                        get: { on },
                        set: { _ in
                            guard !on else { return }
                            if o.have {
                                Models.shared.use(o.name)
                                Transcriber.shared.prepare()
                                AppState.shared.say(L("models_using", label(o.key)))
                            } else {
                                Downloads.shared.start(o)
                            }
                        })
                ) {
                    Text(label(o.key))
                    // a retired model in use is its successor's row, and is here
                    Text(
                        about(o.key) + dot
                            + (o.have || (on && o.name == m.successor)
                                ? L("models_downloaded") : sizeText(o.bytes)))
                }
            }
            if let own = m.own {
                Toggle(own.lastPathComponent, isOn: .constant(true))
            }
            Divider()
            Button(L("models_open_file")) { AppState.shared.pick = .model }
            Button(L("models_manage")) { AppState.shared.managing = true }
        } label: {
            HStack(spacing: 6) {
                Text(title).font(PkType.ui.font(14)).lineLimit(2)
                PkIcon.down.frame(width: 16, height: 16)
            }
            .foregroundStyle(Pk.ink)
            .padding(.horizontal, 12)
            .frame(minHeight: 40)
        }
        // its padding outside it, and the chevron's own 3.5 of its 16 (its stroke's
        // cap in): the chevron's ink on the column's edge, as the desktop's (the
        // layout audit: at -12 it stood 3.5 in)
        .padding(.trailing, -15.5)
    }
}
