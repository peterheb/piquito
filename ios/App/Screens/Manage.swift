import SwiftUI

/// One thing the app keeps, or one it offers, as a row of Manage models:
/// its id (its kind and its name, "have:", "part:", "own:", "retired:", or
/// the offers "faster:", "update:" and "better:"), its name, its size, the
/// line under it (its dots in the person's languages, or words), whether it
/// is a choice (a model here, the one in use chosen), the button an offer
/// or a download has in place of the menu, its Delete and the question
/// before it, and what it takes on the device, for the total.
private struct Row: Identifiable {
    let id: String
    let title: String
    var size = ""
    var ranked: Ranked?
    var note = ""
    var offer: Offer?
    var on = false
    var choose: (() -> Void)?
    var act: (label: String, run: () -> Void)?
    var delete: (title: String, text: String, run: () -> Void)?
    var deletable = true
    var bytes: Int64 = 0
    /// an offer for the model above it, indented under it
    var under = false
}

/// Manage models, from the model menu (the 1.0 review's design; the
/// desktop's and Android's the same inside, each platform's own frame):
/// the person's languages, with Change; the models on this device as
/// choices, the one chosen the one new transcriptions use, each with its
/// dots in those languages and a menu of its details and its Delete; under
/// a model, what the core offers for it (the Neural Engine's edition, a
/// newer build); a download under way with Stop, or one that stopped with
/// Delete; a model file of the person's own; Add a model…, the ranked list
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
                    HStack(alignment: .firstTextBaseline) {
                        Text(L("setup_your_langs", languageList(m.languages)))
                            // one line, its type's own height: a heading's band over the list
                            .font(PkType.small.font).foregroundStyle(Pk.inkMuted)
                        Spacer(minLength: 12)
                        // its target's 8 over and under its words outside the row
                        LinkButton(text: L("setup_change")) { editing = true }
                            .padding(.horizontal, -4)
                            .padding(.vertical, -Space.space2)
                    }
                    // the sheet's parts 24 apart (space-4), each heading 8
                    // over its list (space-2), rows joined 2 apart, a list's
                    // link and the total 16 under what they belong to
                    // (space-3)
                    GroupLabel(text: L("manage_here_ios", deviceKind)).padding(.top, Space.space4)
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
    /// the button its offer or download has.
    private func line(_ r: Row) -> some View {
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
                    LanguageDots(r: ranked, tag: false)
                        .font(PkType.small.font(14))
                        .foregroundStyle(Pk.inkMuted)
                } else if !r.note.isEmpty {
                    Text(r.note)
                        .pk(PkType.small)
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
        .padding(.leading, r.under ? 42 : 14)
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

    private func title(_ r: Row) -> some View {
        Text(r.title)
            .font(r.under ? PkType.ui.font(15) : PkType.figure.font(16))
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
        let ranked = m.ranked()
        var out: [Row] = []
        for r in ranked {
            guard let o = m.offer(r.name) else { continue }
            let name = label(o.key)
            let dl = d?.name == o.name ? d : nil
            // a retired model in use, which the catalog's list no longer
            // has: its row where its successor's would be, and under it the
            // successor offered, with Download, even after Not now on the
            // start screen's line (Android's Manage)
            if let old = m.retiredInUse, old.entry.retired_by == o.name {
                let inUse = m.own == nil && o.name == m.model
                let bytes = old.entry.bytes
                let q = ask(label(old.key), bytes, inUse: inUse, deleting: o.name)
                out.append(
                    Row(
                        id: "retired:" + old.name, title: label(old.key),
                        size: sizeText(bytes), note: old.name, offer: old, on: inUse,
                        delete: (q.0, q.1, { s.deleted(m.delete(old)) }),
                        deletable: !(t.running && (inUse || t.loadedName == old.name)),
                        bytes: bytes))
                if !o.have && dl == nil {
                    out.append(
                        Row(
                            id: "better:" + o.name, title: L("manage_better"),
                            note: L("manage_better_text", sizeText(o.bytes)),
                            act: (L("manage_get"), { Downloads.shared.start(o) }), under: true))
                }
            }
            if o.have {
                let inUse = m.own == nil && o.name == m.model
                let bytes = o.entry.bytes
                let q = ask(name, bytes, inUse: inUse, deleting: o.name)
                out.append(
                    Row(
                        id: "have:" + o.name, title: name, size: sizeText(bytes), ranked: r,
                        offer: o, on: inUse,
                        choose: {
                            Models.shared.use(o.name)
                            Transcriber.shared.prepare()
                            s.say(L("models_using", name))
                        },
                        delete: (q.0, q.1, { s.deleted(m.delete(o)) }),
                        deletable: !(t.running && (inUse || t.loadedName == o.name)),
                        bytes: bytes))
                if o.faster > 0 || o.update > 0 { out.append(more(o, name, dl)) }
            } else if let dl, dl.going {
                out.append(
                    Row(
                        id: "part:" + o.name, title: name, size: sizeText(o.bytes),
                        note: L("manage_downloading", sizeText(dl.got), sizeText(dl.total)),
                        act: (
                            L("stop"),
                            {
                                Downloads.shared.cancel()
                                s.deleted(nil)
                            }
                        ), bytes: dl.got))
            } else if dl != nil || o.partial > 0 {
                let got = dl?.got ?? o.partial
                out.append(
                    Row(
                        id: "part:" + o.name, title: name, size: sizeText(o.bytes),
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
                act: (
                    L("stop"),
                    {
                        Downloads.shared.cancel()
                        s.deleted(nil)
                    }
                ), bytes: dl.got)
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
        if o.some {
            // part of the set is here and an update of the app needs
            // more: Speakers is off until it comes, asked for here
            return Row(
                id: "more:" + o.name, title: title,
                note: L("manage_speakers_more", sizeText(o.bytes)),
                act: (L("manage_update_get"), { Downloads.shared.startSpeakers() }))
        }
        return nil
    }

    /// What Manage models offers for a model here (Offer.entry.offer): on the
    /// CPU, the Neural Engine's edition, the slim file and the encoder, which
    /// take the whole file's place once the Neural Engine has run a
    /// transcription (Offer.faster): Faster on this iPhone, or iPad; or the
    /// catalog's newer build of a file of the edition that runs
    /// (Offer.update), which takes the older one's place once no
    /// transcription has the model (Transcriber.model). Its download's
    /// megabytes, then how the download goes, with Stop, as the downloads
    /// under way above (Android's Manage, more).
    private func more(_ o: Offer, _ name: String, _ dl: DownloadState?) -> Row {
        let update = o.update > 0
        let title = update ? L("manage_update") : L("manage_faster_ios", deviceKind)
        let bytes = update ? o.update : o.faster
        let id = (update ? "update:" : "faster:") + o.name
        let get = { Downloads.shared.start(o) }
        if let dl, dl.going {
            return Row(
                id: id, title: title,
                note: L("manage_downloading", sizeText(dl.got), sizeText(dl.total)),
                act: (L("stop"), { Downloads.shared.cancel() }), under: true)
        }
        if let dl, dl.step == .failed {
            return Row(
                id: id, title: title, note: dl.problem?.errorDescription ?? "",
                act: (L("download_try_again"), get), under: true)
        }
        if dl != nil || o.partial > 0 {
            return Row(
                id: id, title: title,
                note: L("manage_paused", sizeText(dl?.got ?? o.partial), sizeText(bytes)),
                act: (L("download_resume"), get), under: true)
        }
        if update {
            return Row(
                id: id, title: title, note: L("manage_update_text", name, sizeText(bytes)),
                act: (L("manage_update_get"), get), under: true)
        }
        return Row(
            id: id, title: title, note: L("manage_faster_text_ios", name, sizeText(bytes)),
            act: (L("manage_get"), get), under: true)
    }
}

/// Add a model, inside Manage models (its back returns there): setup's
/// list, ranked by the core for the person's languages, the models not on
/// the device as choices, the recommended one chosen where it isn't here
/// yet, those that are under On this iPhone, not choices; Download, which
/// returns to Manage models, where the new model shows how its download
/// goes and is then the one in use, the one before it staying; and a model
/// file of one's own.
private struct AddModel: View {
    let done: () -> Void
    @State private var choice: String?
    @State private var editing = false
    @State private var picking = false
    @Environment(\.horizontalSizeClass) private var size

    var body: some View {
        let m = Models.shared
        let list = m.ranked()
        let missing = list.filter { m.offer($0.name)?.have == false }
        let here = list.filter { m.offer($0.name)?.have == true }
        let pick =
            missing.first { $0.name == choice } ?? missing.first { $0.recommended }
            ?? missing.first
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                HStack(alignment: .firstTextBaseline) {
                    Text(L("add_ranked", languageList(m.languages)))
                        // one line, its type's own height: a heading's band over the list
                        .font(PkType.small.font).foregroundStyle(Pk.inkMuted)
                    Spacer(minLength: 12)
                    // its target's 8 over and under its words outside the row
                    LinkButton(text: L("setup_change")) { editing = true }
                        .padding(.horizontal, -4)
                        .padding(.vertical, -Space.space2)
                }
                // as setup's list: the heading line 8 over the cards
                // (space-2), the cards 8 apart, the next heading 24 under
                // them (space-4), the button 24 under the cards and its
                // link 16 under it (space-3)
                VStack(spacing: Space.space2) {
                    ForEach(missing) { r in
                        if let o = m.offer(r.name) {
                            ModelChoice(
                                o: o, on: r.name == pick?.name, details: true,
                                tap: { choice = r.name }
                            ) { LanguageDots(r: r) }
                        }
                    }
                }
                .padding(.top, Space.space2)
                if !here.isEmpty {
                    GroupLabel(text: L("models_here_ios", deviceKind)).padding(.top, Space.space4)
                    VStack(spacing: Space.space2) {
                        ForEach(here) { r in
                            if let o = m.offer(r.name) {
                                ModelChoice(o: o, here: true) { LanguageDots(r: r) }
                            }
                        }
                    }
                    .padding(.top, Space.space2)
                }
                if let pick, let o = m.offer(pick.name) {
                    PkButton(
                        text: o.partial > 0
                            ? L("setup_download_rest", sizeText(o.bytes - o.partial))
                            : L("setup_download", sizeText(o.bytes)),
                        kind: .primary, large: true, stretch: true, leading: .download
                    ) {
                        Downloads.shared.start(o)
                        done()
                    }
                    .disabled(Downloads.shared.running)
                    .padding(.top, Space.space4)
                }
                LinkButton(text: L("models_open_file")) { picking = true }
                    // its target's 8 over and under its words outside the
                    // stack, as Android's LinkButton: 16 under the button
                    .padding(.horizontal, -4)
                    .padding(.vertical, -Space.space2)
                    .frame(maxWidth: .infinity)
                    .padding(.top, Space.space3)
            }
            .padding(.horizontal, sheetEdge(size))
            .padding(.vertical, Space.space3)
        }
        .scrollBounceBehavior(.basedOnSize)
        .background(Pk.ground)
        .navigationTitle(L("add_title"))
        .navigationBarTitleDisplayMode(.inline)
        .sheet(isPresented: $editing) { LanguagesSheet() }
        // a .pkf has no type of its own to ask for (Root's)
        .fileImporter(isPresented: $picking, allowedContentTypes: [.item]) { r in
            if case .success(let url) = r {
                Models.shared.open(url) { said, ok in AppState.shared.say(said, err: !ok) }
                done()
            }
        }
    }
}

/// What the models take and the room left, each in the size the cards
/// give (sizeText): "581 MB used · 23.6 GB free".
private func used(_ total: Int64, _ free: Int64) -> String {
    L("manage_used", sizeText(total)) + dot + L("manage_free", sizeText(free))
}
