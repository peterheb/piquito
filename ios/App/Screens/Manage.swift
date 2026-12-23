import SwiftUI

/// One thing the app keeps as a row of Manage models: its id (its kind and
/// its name, "have:", "part:", "own:", "retired:" or "more:"), its name, its
/// size, the line under it (its dots in the person's languages, or words),
/// what is offered for it on a line of its own under that, whether it is a
/// choice (a model here, the one in use chosen), the button a download has
/// in place of the menu, its Delete and the question before it, and what
/// it takes on the device, for the total.
private struct Row: Identifiable {
    let id: String
    let title: String
    var size = ""
    var ranked: Ranked?
    /// under the ranked line, what it takes from the model in use
    var takes: String?
    var note = ""
    var line: Line?
    var offer: Offer?
    var on = false
    var choose: (() -> Void)?
    var act: (label: String, run: () -> Void)?
    var delete: (title: String, text: String, run: () -> Void)?
    var deletable = true
    var bytes: Int64 = 0
}

/// What is offered for a model, or how the download asked for goes, as a
/// line of its row (PKT-69; app.js, offerLine): its words, and the small
/// button beside them, if any; quiet, a button that stops, at rest in sunk
/// where an offer's is plume (offer).
private struct Line {
    let text: String
    var button: (label: String, run: () -> Void)?
    var quiet = false
}

/// Manage models, from the model menu (the 1.0 review's design; the
/// desktop's and Android's the same inside, each platform's own frame):
/// the person's languages, with Change; Update all, where two or more
/// models have newer files, and the one figure of the downloads asked for
/// while two or more go; the models on this device as choices, the one
/// chosen the one new transcriptions use, each with its dots in those
/// languages, a menu of its details and its Delete, and on its row what
/// the core offers for it (a newer build, the Neural Engine's edition, a
/// retired model's successor) and how that download goes; a download under
/// way with Stop, or one that stopped with Delete; a model file of the
/// person's own; Add a model…, the ranked list
/// setup has, to download another; the speaker models; and what they all
/// take, with the room left. Here on iOS a system sheet, its title and its
/// close button in its bar, Add a model pushed inside it. While a
/// transcription runs, the model in use and the one it loaded, if another
/// was chosen since, keep their Delete dimmed: the second is mapped under
/// the transcription (Models.delete), the first will be the next one's.
/// The toast is shown here while this is up, over the screen's.
struct Manage: View {
    /// the row whose question is up, by its id
    @State private var asking: String?
    /// the row whose details are open, by its id
    @State private var open: String?
    @State private var adding = false
    @State private var editing = false
    @Environment(\.horizontalSizeClass) private var size

    var body: some View {
        let s = AppState.shared
        let m = Models.shared
        let all = rows()
        let speakers = speakerRow()
        let total = (all + (speakers.map { [$0] } ?? [])).reduce(0) { $0 + $1.bytes }
        // a row gone while its question was up (a download that ended) takes
        // it with it, and so does one whose Delete a transcription begun
        // since has dimmed: that model is in the transcription's hands
        let k = (all + (speakers.map { [$0] } ?? [])).first {
            $0.id == asking && $0.deletable && $0.delete != nil
        }
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    // the sheet's parts 24 apart (space-4; the languages
                    // line's is its own), each heading 8 over its list
                    // (space-2), rows joined 2 apart, a list's link and the
                    // total 16 under what they belong to (space-3)
                    LanguagesLine(text: L("setup_your_langs", languageList(m.languages))) {
                        editing = true
                    }
                    if let bar = updatesBar() {
                        // a part of its own, 24 over the list's label
                        UpdatesBar(line: bar).padding(.bottom, Space.space4)
                    }
                    GroupLabel(text: L("manage_here_ios", deviceKind))
                    if all.isEmpty {
                        Text(L("manage_none"))
                            .pk(PkType.small)
                            .foregroundStyle(Pk.inkMuted)
                            .padding(.vertical, 12)
                    } else {
                        VStack(spacing: 2) {
                            ForEach(all) { r in line(r) }
                        }
                        .clipShape(RoundedRectangle(cornerRadius: Radius.radiusUi))
                        .padding(.top, Space.space2)
                    }
                    Button {
                        adding = true
                    } label: {
                        HStack(spacing: 10) {
                            Text(verbatim: "+")
                                .font(PkType.ui.font(15))
                                .frame(width: 22, height: 22)
                                .background(Pk.sunk, in: Circle())
                            Text(L("manage_add")).font(PkType.ui.font(15))
                        }
                        .foregroundStyle(Pk.ink)
                        .padding(.horizontal, 2)
                        .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    // its 44 to a finger reaches 11 above its 22 circle, which
                    // stands 18 under the list, the 17.5 a list's link takes
                    .padding(.top, Space.space3 - 9)
                    .padding(.bottom, -11)
                    if let speakers {
                        GroupLabel(text: L("manage_speakers_heading"))
                            .padding(.top, Space.space4)
                        VStack(spacing: 2) { line(speakers) }
                            .clipShape(RoundedRectangle(cornerRadius: Radius.radiusUi))
                            .padding(.top, Space.space2)
                    }
                    // one line, its type's own height, as the languages line
                    Text(used(total, m.free()))
                        .font(PkType.small.font)
                        .foregroundStyle(Pk.inkMuted)
                        .padding(.top, Space.space4)
                }
                .padding(.horizontal, sheetEdge(size))
                .padding(.vertical, Space.space3)
            }
            .scrollBounceBehavior(.basedOnSize)
            .background(Pk.ground)
            .sheetBar(L("manage_title")) { s.managing = false }
            .navigationDestination(isPresented: $adding) {
                AddModel { adding = false }
            }
            .onAppear {
                if s.manageAdding {
                    s.manageAdding = false
                    adding = true
                }
            }
        }
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
        .background(Pk.ground)
        .overlay(alignment: .bottom) {
            if let toast = s.toast { Toast(text: toast, err: s.toastErr).padding(.bottom, 24) }
        }
        .alert(
            k?.delete?.title ?? "",
            isPresented: Binding(get: { k != nil }, set: { if !$0 { asking = nil } }),
            presenting: k
        ) { k in
            Button(L("manage_delete"), role: .destructive) {
                asking = nil
                k.delete?.run()
            }
            Button(L("ask_cancel"), role: .cancel) { asking = nil }
        } message: { k in
            Text(k.delete?.text ?? "")
        }
        .sheet(isPresented: $editing) { LanguagesSheet() }
    }

    /// A row: its radio where it is a choice, its name and size, the line
    /// under it, its details where they are open; at its end its menu, or
    /// the button its download has; and under all that, from the name's
    /// edge to the row's end, what is offered for it (offer).
    private func line(_ r: Row) -> some View {
        VStack(alignment: .leading, spacing: Space.space2) {
            head(r)
            if let l = r.line {
                // under the name, the radio's 16 and its 12 in
                offer(l).padding(.leading, r.choose != nil || r.on ? 28 : 0)
            }
        }
        .padding(.leading, 14)
        .padding(.trailing, 6)
        .padding(.vertical, Space.space3)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(r.on ? Pk.ground : Pk.surface)
        .overlay {
            if r.on {
                RoundedRectangle(cornerRadius: Radius.radiusUi).strokeBorder(Pk.ink, lineWidth: 2)
            }
        }
        .clipShape(RoundedRectangle(cornerRadius: r.on ? Radius.radiusUi : 0))
        .contentShape(Rectangle())
        .onTapGesture { if !r.on { r.choose?() } }
        .accessibilityElement(children: .contain)
        .accessibilityAddTraits(r.on ? .isSelected : [])
    }

    /// A row's line (app.css, .pk-mrow-line): its words, small, in ink,
    /// wrapping beside its small button at the row's end, the button's
    /// edge 14 in as the name's is. The button is plume, the primary
    /// button's, where no bar over the list leads and it offers or goes on
    /// (Update, Get, Try again); Stop, and every row's under a bar, at rest
    /// in sunk. In sunk alone, Update was lost among the rows' gray (the
    /// S24's Manage models, 2026-12-16; app.js, rowBtn).
    private func offer(_ l: Line) -> some View {
        HStack(spacing: 12) {
            Text(l.text).pk(PkType.small).foregroundStyle(Pk.ink)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
            if let b = l.button {
                PkButton(
                    text: b.label, kind: l.quiet || updatesBar() != nil ? .plain : .primary,
                    small: true, action: b.run
                ).fixedSize()
            }
        }
        .frame(minHeight: 32)
        .padding(.trailing, 8)
    }

    /// A row's name line and what is under it, its radio before them and
    /// its menu or button after.
    private func head(_ r: Row) -> some View {
        // the radio and the menu on the name's line, the menu's 44 to a
        // finger round its centre
        HStack(alignment: .top, spacing: 12) {
            if r.choose != nil || r.on {
                ChoiceRadio(on: r.on).padding(.top, 3)
            }
            // the name 10 over the dots or the note, ink to ink, as a
            // card's name over its byline
            VStack(alignment: .leading, spacing: 5) {
                ViewThatFits(in: .horizontal) {
                    HStack(alignment: .firstTextBaseline, spacing: 10) {
                        title(r).fixedSize()
                        Spacer(minLength: 0)
                        sized(r)
                    }
                    VStack(alignment: .leading, spacing: 2) {
                        title(r)
                        sized(r)
                    }
                }
                if let ranked = r.ranked {
                    VStack(alignment: .leading, spacing: Space.space1) {
                        RankLine(r: ranked, tag: false)
                        if let takes = r.takes { Text(takes) }
                    }
                    .font(PkType.small.font(14))
                    .foregroundStyle(Pk.inkMuted)
                } else if !r.note.isEmpty {
                    // in figures of one width, as Again's: a download's sizes, proportional,
                    // moved the line's end at each update (the Android sweep, 2026-12-07)
                    Text(r.note)
                        .pk(PkType.small)
                        .monospacedDigit()
                        .foregroundStyle(Pk.inkMuted)
                        .fixedSize(horizontal: false, vertical: true)
                }
                if open == r.id, let o = r.offer {
                    ModelDetails(o: o).padding(.top, 10)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if let act = r.act {
                PkButton(text: act.label, minWidth: 72, action: act.run).fixedSize()
                    .padding(.vertical, -8)
            } else if r.offer != nil || r.delete != nil {
                menu(r).padding(.vertical, -12)
            }
        }
    }

    private func title(_ r: Row) -> some View {
        Text(r.title)
            .font(PkType.figure.font(16))
            .foregroundStyle(Pk.ink)
            .lineLimit(1)
            .truncationMode(.middle)
    }

    private func sized(_ r: Row) -> some View {
        Text(r.size).font(PkType.stamp.font(13)).foregroundStyle(Pk.inkMuted).lineLimit(1)
    }

    /// The row's menu, ⋯: its details, and its Delete, which asks first.
    private func menu(_ r: Row) -> some View {
        Menu {
            if r.offer != nil {
                Button(L("setup_details")) { open = open == r.id ? nil : r.id }
            }
            if r.delete != nil {
                Button(L("manage_delete_ask"), role: .destructive) { asking = r.id }
                    .disabled(!r.deletable)
            }
        } label: {
            PkIcon.dots.frame(width: 18, height: 18)
                .foregroundStyle(Pk.inkMuted)
                .frame(width: 44, height: 44)
                .contentShape(Rectangle())
        }
        .accessibilityLabel(L("manage_row_more", r.title))
    }

    /// The question before a model's delete: what it frees, and the model
    /// Piquito uses next where it is the one in use.
    private func ask(_ name: String, _ bytes: Int64, inUse: Bool, deleting: String) -> (
        String, String
    ) {
        let m = Models.shared
        let text: String
        if !inUse {
            text = L("manage_ask_text", sizeText(bytes))
        } else if let then = m.next(model: m.model, deleting: deleting) {
            text = L("manage_ask_text_switch", sizeText(bytes), label(then.key))
        } else {
            text = L("manage_ask_text_last", sizeText(bytes))
        }
        return (L("manage_ask_title", name), text)
    }

    private func rows() -> [Row] {
        let s = AppState.shared
        let m = Models.shared
        let t = Transcriber.shared
        let d = Downloads.shared.state
        // the job's bar has the Stop of two or more (updatesBar)
        let single = Downloads.shared.job.count < 2
        let ranked = m.ranked()
        var out: [Row] = []
        for r in ranked {
            guard let o = m.offer(r.name) else { continue }
            // the row's name is the full one, the model menu's; a sentence's the short
            let name = label(o.key)
            let title = full(o)
            let dl = d?.name == o.name ? d : nil
            // a retired model in use, which the catalog's list no longer
            // has: its row where its successor's would be, and on it the
            // successor offered, with Download, even after Not now on the
            // start screen's line (Android's Manage); once asked for, how
            // its download goes, there and not in a row of its own (app.js)
            let successor = m.retiredInUse?.entry.retired_by == o.name
            if let old = m.retiredInUse, successor {
                let inUse = m.own == nil && o.name == m.model
                let bytes = old.entry.bytes
                let q = ask(label(old), bytes, inUse: inUse, deleting: o.name)
                let better: Line? =
                    o.have
                    ? nil
                    : going(
                        o.name, dl, bytes: Downloads.shared.asked(o.name)?.bytes ?? o.bytes,
                        updating: false)
                        ?? Line(
                            text: L("manage_better_row", name, sizeText(o.bytes)),
                            button: (L("manage_get"), { Downloads.shared.ask(o) }))
                out.append(
                    Row(
                        id: "retired:" + old.name, title: full(old),
                        size: sizeText(bytes), note: old.name, line: better, offer: old,
                        on: inUse,
                        delete: (q.0, q.1, { s.deleted(m.delete(old)) }),
                        deletable: !(t.running && (inUse || t.loadedName == old.name)),
                        bytes: bytes))
            }
            if o.have {
                let inUse = m.own == nil && o.name == m.model
                let bytes = o.entry.bytes
                let q = ask(name, bytes, inUse: inUse, deleting: o.name)
                out.append(
                    Row(
                        id: "have:" + o.name, title: title, size: sizeText(bytes), ranked: r,
                        takes: m.takesLine(o.name), line: more(o, dl), offer: o, on: inUse,
                        choose: {
                            Models.shared.use(o.name)
                            Transcriber.shared.prepare()
                            s.say(L("models_using", name))
                        },
                        delete: (q.0, q.1, { s.deleted(m.delete(o)) }),
                        deletable: !(t.running && (inUse || t.loadedName == o.name)),
                        bytes: bytes))
            } else if successor && dl != nil {
                // said on the retired model's row, above
                continue
            } else if let dl, dl.going {
                out.append(
                    Row(
                        id: "part:" + o.name, title: title, size: sizeText(o.bytes),
                        note: L("manage_downloading", sizeText(dl.got), sizeText(dl.total)),
                        act: single
                            ? (
                                L("stop"),
                                {
                                    Downloads.shared.cancel()
                                    s.deleted(nil)
                                }
                            ) : nil, bytes: dl.got))
            } else if dl != nil || o.partial > 0 {
                let got = dl?.got ?? o.partial
                out.append(
                    Row(
                        id: "part:" + o.name, title: title, size: sizeText(o.bytes),
                        note: L("manage_paused", sizeText(got), sizeText(o.bytes)),
                        delete: (
                            L("manage_ask_part_title"), L("manage_ask_part_text", sizeText(got)),
                            {
                                if dl != nil {
                                    Downloads.shared.cancel()
                                } else {
                                    Downloads.shared.forget(o.name)
                                    m.refresh()
                                }
                                s.deleted(nil)
                            }
                        ), bytes: got))
            }
        }
        // the own file is the one in use whenever it is here (Models.use deletes it)
        if let own = m.own {
            let bytes = Int64((try? own.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0)
            let text =
                m.next(model: m.model, deleting: nil).map {
                    L("manage_ask_own_switch", sizeText(bytes), label($0.key))
                }
                ?? L("manage_ask_own_last", sizeText(bytes))
            let name = m.labelOf(own.path)
            out.append(
                Row(
                    id: "own:" + own.lastPathComponent, title: name, size: sizeText(bytes),
                    note: own.lastPathComponent, on: true,
                    delete: (L("manage_ask_own_title", name), text, { s.deleted(m.deleteOwn()) }),
                    deletable: !t.running, bytes: bytes))
        }
        return out
    }

    /// The speaker models: downloaded, coming, or what a download of them
    /// kept, counted in the total with the models, their Delete dimmed while
    /// a transcription with speakers or a find has them (Speakers.with).
    private func speakerRow() -> Row? {
        let s = AppState.shared
        let t = Transcriber.shared
        guard let o = Speakers.shared.offer else { return nil }
        let d = Downloads.shared.state
        let title = L("manage_speakers")
        let dl = d?.name == o.name ? d : nil
        let held = Speakers.shared.finding || (t.running && t.diarizing)
        let kept = Downloads.shared.kept(o)
        let single = Downloads.shared.job.count < 2
        if o.some && !o.have {
            // part of the set is here and an update of the app needs more:
            // Speakers is off until it comes, asked for on the row, which
            // says how it goes once asked for
            let line =
                going(
                    o.name, dl, bytes: Downloads.shared.asked(o.name)?.bytes ?? o.bytes,
                    updating: true)
                ?? (kept > 0
                    ? Line(
                        text: L("manage_paused", sizeText(kept), sizeText(o.bytes)),
                        button: (L("download_resume"), { Downloads.shared.askSpeakers() }))
                    : Line(
                        text: L("manage_speakers_more", sizeText(o.bytes)),
                        button: (L("manage_update_get"), { Downloads.shared.askSpeakers() })))
            return Row(id: "more:" + o.name, title: title, line: line, bytes: dl?.got ?? kept)
        }
        if o.have {
            return Row(
                id: "have:" + o.name, title: title,
                note: L("manage_downloaded_size", sizeText(o.bytes)),
                delete: (
                    L("manage_ask_speakers_title"),
                    L("manage_ask_speakers_text", sizeText(o.bytes)),
                    { s.deleted(Speakers.shared.delete(part: false)) }
                ), deletable: !held, bytes: o.bytes)
        }
        if let dl, dl.going {
            return Row(
                id: "part:" + o.name, title: title,
                note: L("manage_downloading", sizeText(dl.got), sizeText(dl.total)),
                act: single
                    ? (
                        L("stop"),
                        {
                            Downloads.shared.cancel()
                            s.deleted(nil)
                        }
                    ) : nil, bytes: dl.got)
        }
        if dl != nil || kept > 0 {
            let got = dl?.got ?? kept
            return Row(
                id: "part:" + o.name, title: title,
                note: L("manage_paused", sizeText(got), sizeText(o.bytes)),
                delete: (
                    L("manage_ask_part_title"), L("manage_ask_speakers_part_text", sizeText(got)),
                    {
                        if dl != nil {
                            Downloads.shared.cancel()
                        } else {
                            s.deleted(Speakers.shared.delete(part: true))
                        }
                    }
                ), bytes: got)
        }
        return nil
    }

    /// What Manage models offers for a model here (Offer.entry.offer), on its
    /// row (PKT-69: the rows of their own below it were each titled Update,
    /// with an Update button, the model named again in small type under
    /// them): the catalog's newer build of a file of the edition that runs
    /// (Offer.update), which takes the older one's place once no
    /// transcription has the model (Transcriber.model); or on the CPU, the
    /// Neural Engine's edition, the slim file and the encoder, which take
    /// the whole file's place once the Neural Engine has run a transcription
    /// (Offer.faster). Its download's size; once asked for, how that goes
    /// (going); one that stopped before, with Resume.
    private func more(_ o: Offer, _ dl: DownloadState?) -> Line? {
        let a = Downloads.shared.asked(o.name)
        let update = a.map { $0.kind == .update } ?? (o.update > 0)
        let bytes = a?.bytes ?? (update ? o.update : o.faster)
        if let l = going(o.name, dl, bytes: bytes, updating: update) { return l }
        guard o.update > 0 || o.faster > 0 else { return nil }
        let get = { Downloads.shared.ask(o) }
        if o.partial > 0 {
            return Line(
                text: L("manage_paused", sizeText(o.partial), sizeText(bytes)),
                button: (L("download_resume"), get))
        }
        if update {
            return Line(
                text: L("manage_update_row", sizeText(bytes)),
                button: (L("manage_update_get"), get))
        }
        return Line(
            text: L("manage_faster_row_ios", deviceKind, sizeText(bytes)),
            button: (L("manage_get"), get))
    }

    /// How a download Manage models asked for goes, on its row (app.js,
    /// offerLine): under way, "Updating · 82 of 118 MB"; held for a network
    /// (Downloads.online); paused; stopped, "Stopped at 10 of 2,186 MB"; or
    /// waiting its turn. Its Stop, Resume or Try again where it is the job's
    /// only one: a job of two or more has them once, on the bar
    /// (updatesBar). nil where it is none of these.
    private func going(_ name: String, _ dl: DownloadState?, bytes: Int64, updating: Bool)
        -> Line?
    {
        let d = Downloads.shared
        guard let dl else { return d.asked(name).map { waiting($0.bytes) } }
        let single = d.job.count < 2
        let got = min(dl.got, bytes)
        switch dl.step {
        case .failed:
            return Line(
                text: L("download_stopped_at", megabytes(got), megabytes(bytes)),
                button: single ? (L("download_try_again"), { d.retry() }) : nil)
        case .paused:
            return Line(
                text: L("manage_paused", sizeText(got), sizeText(bytes)),
                button: single ? (L("download_resume"), { d.retry() }) : nil)
        default:
            let text =
                !d.online
                ? L("download_waiting")
                : L(
                    updating ? "manage_updating_row" : "manage_downloading",
                    sizeNumber(got, unitOf: bytes), sizeText(bytes))
            return Line(
                text: text, button: single ? (L("stop"), { d.cancel() }) : nil, quiet: true)
        }
    }

    private func waiting(_ bytes: Int64) -> Line {
        Line(text: L("manage_waiting_row", sizeText(bytes)))
    }

    /// Over the list (PKT-69; app.js, updatesBar): Update all and what the
    /// newer files come to, where two or more models have them, the one
    /// downloading among them; while two or more asked for go one after
    /// another, their one figure, in the total's unit, the time left their
    /// bytes left at the rate of the one under way, with Stop, which ends
    /// them all; paused, with Resume; stopped, with Try again, which goes on
    /// with the one that stopped and then the rest. Update all stays while
    /// one update goes alone, and joins the rest to it: gone, the list rose
    /// 56 under a finger on its way to the next row's Update (Android's, on
    /// the S24).
    private func updatesBar() -> Line? {
        let d = Downloads.shared
        if d.job.count > 1, let s = d.state, d.asked(s.name) != nil {
            let (got, total) = d.jobSizes
            let sizes = (sizeText(got, unitOf: total), sizeText(total, unitOf: total))
            switch s.step {
            case .failed:
                return Line(
                    text: L("manage_updates_stopped", sizes.0, sizes.1),
                    button: (L("download_try_again"), { d.retry() }))
            case .paused:
                return Line(
                    text: L("manage_paused", sizes.0, sizes.1),
                    button: (L("download_resume"), { d.retry() }))
            default:
                let left = s.speed > 0 && d.online ? timeLeft(Double(total - got) / s.speed) : ""
                let n = d.job.count
                return Line(
                    text: left.isEmpty
                        ? L("manage_updating_all", count: n, then: sizes.0, sizes.1)
                        : L("manage_updating_all_left", count: n, then: sizes.0, sizes.1, left),
                    button: (L("stop"), { d.cancel() }), quiet: true)
            }
        }
        let ups = Models.shared.offers.filter { $0.update > 0 }
        guard ups.count > 1 else { return nil }
        let size = sizeText(ups.reduce(Int64(0)) { $0 + (d.asked($1.name)?.bytes ?? $1.update) })
        return Line(
            text: L("manage_updates_all", count: ups.count, then: size),
            button: (L("manage_update_all"), { d.updateAll() }))
    }
}

/// Update all, or the job's one figure, over the list (app.css, .pk-upall):
/// its words beside its button, on the sheet's ground in a hairline of
/// sunk, the words 16 in and the button 8, 12 over and under.
private struct UpdatesBar: View {
    let line: Line

    var body: some View {
        HStack(spacing: 12) {
            Text(line.text).pk(PkType.ui).foregroundStyle(Pk.ink)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
            if let b = line.button {
                PkButton(text: b.label, kind: line.quiet ? .plain : .primary, action: b.run)
                    .fixedSize()
            }
        }
        .padding(.leading, 16)
        .padding(.trailing, 8)
        .padding(.vertical, 12)
        .background(Pk.ground)
        .overlay(
            RoundedRectangle(cornerRadius: Radius.radiusUi).strokeBorder(Pk.sunk, lineWidth: 1)
        )
        .accessibilityElement(children: .contain)
    }
}

/// Add a model, inside Manage models (its back returns there): setup's
/// list, ranked by the core for the person's languages, of the models not
/// on the device, as choices, the recommended one chosen where it isn't
/// here yet, with How do I select a model? under them (RankHelp); Download,
/// which returns to Manage models, where the new model shows how its
/// download goes and is then the one in use, the one before it staying;
/// and a model file of one's own. The models already here are Manage
/// models' list, the page before this one, as Android's AddModel says; with
/// every model here, one line says so.
private struct AddModel: View {
    let done: () -> Void
    @State private var choice: String?
    @State private var editing = false
    @State private var helping = false
    @State private var picking = false
    @Environment(\.horizontalSizeClass) private var size

    var body: some View {
        let m = Models.shared
        let list = m.ranked()
        let away = list.filter { m.offer($0.name)?.have == false }
        // those that take one of the person's languages: none where every
        // model that does is here already, which a line says, Download
        // waiting for a change of languages
        let missing = away.filter(\.takes)
        // chosen to begin with: one that would take a language's recordings
        // from the model in use, else the recommended one, else the first
        let pick =
            missing.first { $0.name == choice }
            ?? missing.first { r in
                r.beside != nil && m.besides.contains { $0.name == r.name }
            } ?? missing.first { $0.recommended } ?? missing.first
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                if away.isEmpty {
                    // every model this build offers here already: a line
                    // says so, and the way to a file of one's own under it
                    Text(L("add_all_here_ios", deviceKind))
                        .pk(PkType.small)
                        .foregroundStyle(Pk.inkMuted)
                        .fixedSize(horizontal: false, vertical: true)
                    LinkButton(text: L("models_open_file")) { picking = true }
                        // its target's 8 over and under its words outside
                        // the stack, 16 under the line
                        .padding(.horizontal, -4)
                        .padding(.vertical, -Space.space2)
                        .padding(.top, Space.space3)
                } else {
                    choices(
                        missing, pick: pick, paired: list.contains { $0.beside != nil })
                }
            }
            .padding(.horizontal, sheetEdge(size))
            .padding(.vertical, Space.space3)
        }
        .scrollBounceBehavior(.basedOnSize)
        .background(Pk.ground)
        .navigationTitle(L("add_title"))
        .navigationBarTitleDisplayMode(.inline)
        .sheet(isPresented: $editing) { LanguagesSheet() }
        .sheet(isPresented: $helping) { RankHelp() }
        // a choice lasts until the languages change, as Android's does
        // (rememberSaveable(langs)): one made for Russian stayed chosen,
        // and Download on, under the line saying every model for the new
        // languages was here
        .onChange(of: m.languages) { choice = nil }
        // a .pkf has no type of its own to ask for (Root's)
        .fileImporter(isPresented: $picking, allowedContentTypes: [.item]) { r in
            if case .success(let url) = r {
                Models.shared.open(url) { said, ok in AppState.shared.say(said, err: !ok) }
                done()
            }
        }
    }

    /// The models to add, their Download and the way to a file of one's own.
    @ViewBuilder
    private func choices(_ missing: [Ranked], pick: Ranked?, paired: Bool) -> some View {
        let m = Models.shared
        // the languages line a part of its own, 24 over the cards; the cards
        // 8 apart (space-2), the button 24 under the link and its own link
        // 16 under it (space-3)
        LanguagesLine(text: L("add_ranked", languageList(m.languages))) {
            editing = true
        }
        // the cards' own note, 16 over them, the languages' part's 24 over it
        if missing.isEmpty {
            Text(L("add_have_langs_ios", languageList(m.languages), deviceKind))
                .pk(PkType.small)
                .foregroundStyle(Pk.inkMuted)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.bottom, Space.space3)
        }
        VStack(spacing: Space.space2) {
            ForEach(missing) { r in
                if let o = m.offer(r.name) {
                    ModelChoice(
                        o: o, on: r.name == pick?.name, details: true,
                        tap: { choice = r.name }
                    ) { RankLine(r: r, paired: paired) }
                }
            }
        }
        // 16 under the cards, its target's 8 outside the stack
        RankHelpLink { helping = true }.padding(.top, Space.space3)
        // Download, waiting for a choice where none is made (none)
        let o = pick.flatMap { m.offer($0.name) }
        PkButton(
            text: o.map {
                $0.partial > 0
                    ? L("setup_download_rest", sizeText($0.bytes - $0.partial))
                    : L("setup_download", sizeText($0.bytes))
            } ?? L("manage_get"),
            kind: .primary, large: true, stretch: true, leading: .download
        ) {
            if let o {
                Downloads.shared.start(o)
                done()
            }
        }
        .disabled(o == nil || Downloads.shared.running)
        .padding(.top, Space.space4)
        LinkButton(text: L("models_open_file")) { picking = true }
            // its target's 8 over and under its words outside the stack, as
            // Android's LinkButton: 16 under the button
            .padding(.horizontal, -4)
            .padding(.vertical, -Space.space2)
            .frame(maxWidth: .infinity)
            .padding(.top, Space.space3)
    }
}

/// What the models take and the room left, each in the size the cards
/// give (sizeText): "581 MB used · 23.6 GB free".
private func used(_ total: Int64, _ free: Int64) -> String {
    L("manage_used", sizeText(total)) + dot + L("manage_free", sizeText(free))
}
