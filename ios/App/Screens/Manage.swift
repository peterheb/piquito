import SwiftUI

/// One thing the app keeps, or one it offers: what it is (its id: its kind
/// and its name, "have:", "part:", "own:", or the offers "faster:" and
/// "update:"), its words, what it takes, its button's, and the question
/// before the button does it (none for Stop and the offers).
private struct Kept: Identifiable {
    let id: String
    let title: String
    let note: String
    var inUse = false
    let bytes: Int64
    let act: String
    var enabled = true
    let ask: (title: String, text: String)?
    let onAct: () -> Void
}

/// Manage models, from the model menu, in the desktop's words (manage.*;
/// Android's Manage): what the app keeps on the device, which iOS shows
/// only as one number in Settings, and which only deleting the app would
/// free, the recent list with it. In the catalog's order, each model
/// downloaded, its name and size, the one in use said so in green; what a
/// download that stopped kept, which it would go on from; a download under
/// way, with Stop; under a model here, the Neural Engine's edition where it
/// runs on the CPU (Faster) or a newer build of its files (Update), as the
/// core offers them (Offer.entry.offer); and the copy of a model file of
/// the person's own; each deleted after a question that says what follows. Under them what they
/// take in all, and the room left. A sheet from the screen's foot on a
/// phone, in its middle on an iPad. While a transcription runs, the model
/// in use and the one it loaded, if another was chosen since, keep their
/// Delete dimmed: the second is mapped under the transcription
/// (Models.delete), the first will be the next one's. The toast is shown
/// here while this is up, over the screen's.
struct Manage: View {
    /// the row whose question is up, by its id
    @State private var asking: String?
    /// what the rows take, for the sheet to be as tall as they are
    @State private var tall: CGFloat = 320
    @Environment(\.horizontalSizeClass) private var size
    /// what a row's words keep beside its button before it goes under them
    /// (the header's floor): 160 at the default text size, about twenty
    /// characters, and as many at any other
    @ScaledMetric(relativeTo: .subheadline) private var floor: CGFloat = 160

    var body: some View {
        let s = AppState.shared
        let rows = kept()
        let total = rows.reduce(0) { $0 + $1.bytes }
        // a row gone while its question was up (a download that ended) takes
        // it with it, and so does one whose Delete a transcription begun
        // since has dimmed: that model is in the transcription's hands
        let k = rows.first { $0.id == asking && $0.enabled && $0.ask != nil }
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                Text(L("manage_title"))
                    .pk(PkType.ui)
                    .foregroundStyle(Pk.ink)
                    .accessibilityAddTraits(.isHeader)
                // the model for each language first (ByLanguage), then what
                // the device keeps
                ByLanguage().padding(.top, 16)
                Text(
                    L(
                        UIDevice.current.userInterfaceIdiom == .pad
                            ? "models_kept_tablet" : "models_kept_phone")
                )
                .pk(PkType.ui)
                .foregroundStyle(Pk.ink)
                .accessibilityAddTraits(.isHeader)
                .padding(.top, 24)
                VStack(spacing: 0) {
                    if rows.isEmpty {
                        Text(L("manage_none"))
                            .pk(PkType.small)
                            .foregroundStyle(Pk.inkMuted)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.vertical, 12)
                    }
                    ForEach(rows) { r in
                        Line()
                        fitting {
                            VStack(alignment: .leading, spacing: 0) {
                                Text(r.title).pk(PkType.ui).foregroundStyle(Pk.ink).lineLimit(1)
                                    .truncationMode(.middle)
                                note(r).pk(PkType.small).foregroundStyle(Pk.inkMuted)
                            }
                        } button: {
                            PkButton(
                                text: r.act, kind: r.ask != nil ? .delete : .plain, minWidth: 80
                            ) {
                                if r.ask != nil { asking = r.id } else { r.onAct() }
                            }
                            .disabled(!r.enabled)
                        }
                        .padding(.vertical, 12)
                    }
                    Line()
                }
                .padding(.top, 12)
                fitting {
                    Text(used(total, Models.shared.free()))
                        .pk(PkType.small)
                        .foregroundStyle(Pk.inkMuted)
                } button: {
                    PkButton(text: L("sheet_close"), minWidth: 80) { s.managing = false }
                }
                .padding(.top, 16)
            }
            .padding(.horizontal, sheetEdge(size))
            .padding(.top, 24)
            .padding(.bottom, 20)
            .onGeometryChange(for: CGFloat.self) {
                $0.size.height
            } action: {
                tall = $0
            }
        }
        .scrollBounceBehavior(.basedOnSize)
        .presentationDetents([.height(tall)])
        .background(Pk.ground)
        .overlay(alignment: .bottom) {
            if let toast = s.toast { Toast(text: toast, err: s.toastErr).padding(.bottom, 24) }
        }
        .alert(
            k?.ask?.title ?? "",
            isPresented: Binding(get: { k != nil }, set: { if !$0 { asking = nil } }),
            presenting: k
        ) { k in
            Button(L("manage_delete"), role: .destructive) {
                asking = nil
                k.onAct()
            }
            Button(L("ask_cancel"), role: .cancel) { asking = nil }
        } message: { k in
            Text(k.ask?.text ?? "")
        }
    }

    /// A row's words and its button side by side, the words wrapping beside
    /// it, or the button under them, at the end, where the words would keep
    /// less than their floor beside it.
    private func fitting<Words: View, Button: View>(
        @ViewBuilder _ words: () -> Words,
        @ViewBuilder button: () -> Button
    ) -> some View {
        let w = words()
        let b = button()
        return ViewThatFits(in: .horizontal) {
            HStack(spacing: 16) {
                w.frame(
                    minWidth: floor, idealWidth: floor, maxWidth: .infinity, alignment: .leading)
                b.fixedSize()
            }
            VStack(alignment: .trailing, spacing: 8) {
                w.frame(maxWidth: .infinity, alignment: .leading)
                b
            }
        }
    }

    /// A row's second line, and In use after it in green where it is the
    /// one in use, its two words on one line.
    private func note(_ r: Kept) -> Text {
        guard r.inUse else { return Text(r.note) }
        return Text(r.note + dot)
            + Text(L("manage_in_use").replacingOccurrences(of: " ", with: "\u{00A0}"))
            .foregroundStyle(Pk.ok)
    }

    private func kept() -> [Kept] {
        let s = AppState.shared
        let m = Models.shared
        let t = Transcriber.shared
        let d = Downloads.shared.state
        var out: [Kept] = []
        for o in m.offers {
            let name = label(o.key)
            let dl = d?.name == o.name ? d : nil
            // a retired model in use, which the catalog's list no longer
            // has: its row where its successor's would be, and under it the
            // successor offered, by its name, with Download, even after Not
            // now on the start screen's line (Android's Manage)
            if let old = m.retiredInUse, old.entry.retired_by == o.name {
                let inUse = m.own == nil && o.name == m.model
                let bytes = old.entry.bytes
                let text: String
                if !inUse {
                    text = L("manage_ask_text", mb(bytes))
                } else if let then = m.next(model: m.model, deleting: o.name) {
                    text = L("manage_ask_text_switch", mb(bytes), label(then.key))
                } else {
                    text = L("manage_ask_text_last", mb(bytes))
                }
                out.append(
                    Kept(
                        id: "have:" + old.name, title: name,
                        note: old.name + dot + L("manage_size", mb(bytes)),
                        inUse: inUse, bytes: bytes, act: L("manage_delete"),
                        enabled: !(t.running && (inUse || t.loadedName == old.name)),
                        ask: (L("manage_ask_title", name), text)
                    ) { s.deleted(m.delete(old)) })
                if !o.have && dl == nil {
                    out.append(
                        Kept(
                            id: "better:" + o.name, title: L("manage_better"),
                            note: L("manage_better_text", mb(o.bytes)), bytes: 0,
                            act: L("manage_get"), ask: nil
                        ) { Downloads.shared.start(o) })
                }
            }
            if o.have {
                let inUse = m.own == nil && o.name == m.model
                let bytes = o.entry.bytes
                let text: String
                if !inUse {
                    text = L("manage_ask_text", mb(bytes))
                } else if let then = m.next(model: m.model, deleting: o.name) {
                    text = L("manage_ask_text_switch", mb(bytes), label(then.key))
                } else {
                    text = L("manage_ask_text_last", mb(bytes))
                }
                out.append(
                    Kept(
                        id: "have:" + o.name, title: name,
                        note: o.name + dot + L("manage_size", mb(bytes)),
                        inUse: inUse, bytes: bytes, act: L("manage_delete"),
                        enabled: !(t.running && (inUse || t.loadedName == o.name)),
                        ask: (L("manage_ask_title", name), text)
                    ) { s.deleted(m.delete(o)) })
                if o.faster > 0 || o.update > 0 { out.append(more(o, name, dl)) }
            } else if let dl, dl.going {
                out.append(
                    Kept(
                        id: "part:" + o.name, title: name,
                        note: L("manage_downloading", mb(dl.got), mb(dl.total)),
                        bytes: dl.got, act: L("stop"), ask: nil
                    ) {
                        Downloads.shared.cancel()
                        s.deleted(nil)
                    })
            } else if dl != nil || o.partial > 0 {
                let got = dl?.got ?? o.partial
                out.append(
                    Kept(
                        id: "part:" + o.name, title: name,
                        note: L("manage_paused", mb(got), mb(o.bytes)),
                        bytes: got, act: L("manage_delete"),
                        ask: (L("manage_ask_part_title"), L("manage_ask_part_text", mb(got)))
                    ) {
                        if dl != nil {
                            Downloads.shared.cancel()
                        } else {
                            Downloads.shared.forget(o.name)
                            m.refresh()
                        }
                        s.deleted(nil)
                    })
            }
        }
        // the own file is the one in use whenever it is here (Models.use deletes it)
        if let own = m.own {
            let bytes = Int64((try? own.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0)
            let text =
                m.next(model: m.model, deleting: nil).map {
                    L("manage_ask_own_switch", mb(bytes), label($0.key))
                }
                ?? L("manage_ask_own_last", mb(bytes))
            out.append(
                Kept(
                    id: "own:" + own.lastPathComponent, title: own.lastPathComponent,
                    note: L("manage_size", mb(bytes)), inUse: true, bytes: bytes,
                    act: L("manage_delete"),
                    enabled: !t.running,
                    ask: (L("manage_ask_own_title", own.lastPathComponent), text)
                ) {
                    s.deleted(m.deleteOwn())
                })
        }
        // the speaker model, last, counted in the total with the models
        // (Peter, 2026-11-14): downloaded, coming, or what a download of it
        // kept, its Delete dimmed while a transcription with speakers or a
        // find has it (Speakers.with)
        if let o = Speakers.shared.offer {
            let title = L("manage_speakers")
            let dl = d?.name == o.name ? d : nil
            let held = Speakers.shared.finding || (t.running && t.diarizing)
            let kept = Downloads.shared.kept(o)
            if o.have {
                out.append(
                    Kept(
                        id: "have:" + o.name, title: title,
                        note: o.name + dot + L("manage_size", mb(o.bytes)), bytes: o.bytes,
                        act: L("manage_delete"), enabled: !held,
                        ask: (
                            L("manage_ask_speakers_title"),
                            L("manage_ask_speakers_text", mb(o.bytes))
                        )
                    ) { s.deleted(Speakers.shared.delete(part: false)) })
            } else if let dl, dl.going {
                out.append(
                    Kept(
                        id: "part:" + o.name, title: title,
                        note: L("manage_downloading", mb(dl.got), mb(dl.total)),
                        bytes: dl.got, act: L("stop"), ask: nil
                    ) {
                        Downloads.shared.cancel()
                        s.deleted(nil)
                    })
            } else if dl != nil || kept > 0 {
                let got = dl?.got ?? kept
                out.append(
                    Kept(
                        id: "part:" + o.name, title: title,
                        note: L("manage_paused", mb(got), mb(o.bytes)),
                        bytes: got, act: L("manage_delete"),
                        ask: (
                            L("manage_ask_part_title"), L("manage_ask_speakers_part_text", mb(got))
                        )
                    ) {
                        if dl != nil {
                            Downloads.shared.cancel()
                        } else {
                            s.deleted(Speakers.shared.delete(part: true))
                        }
                    })
            } else if o.some {
                // part of the set is here and an update of the app needs
                // more: Speakers is off until it comes, asked for here
                out.append(
                    Kept(
                        id: "more:" + o.name, title: title,
                        note: L("manage_speakers_more", mb(o.bytes)), bytes: 0,
                        act: L("manage_update_get"), ask: nil
                    ) { Downloads.shared.startSpeakers() })
            }
        }
        return out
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
    private func more(_ o: Offer, _ name: String, _ dl: DownloadState?) -> Kept {
        let update = o.update > 0
        let title = update ? L("manage_update") : L("manage_faster_ios", deviceKind)
        let bytes = update ? o.update : o.faster
        let id = (update ? "update:" : "faster:") + o.name
        let get = { Downloads.shared.start(o) }
        if let dl, dl.going {
            return Kept(
                id: id, title: title,
                note: L("manage_downloading", mb(dl.got), mb(dl.total)),
                bytes: 0, act: L("stop"), ask: nil
            ) { Downloads.shared.cancel() }
        }
        if let dl, dl.step == .failed {
            return Kept(
                id: id, title: title, note: dl.problem?.errorDescription ?? "", bytes: 0,
                act: L("download_try_again"), ask: nil, onAct: get)
        }
        if dl != nil || o.partial > 0 {
            return Kept(
                id: id, title: title,
                note: L("manage_paused", mb(dl?.got ?? o.partial), mb(bytes)),
                bytes: 0, act: L("download_resume"), ask: nil, onAct: get)
        }
        if update {
            return Kept(
                id: id, title: title, note: L("manage_update_text", name, mb(bytes)), bytes: 0,
                act: L("manage_update_get"), ask: nil, onAct: get)
        }
        return Kept(
            id: id, title: title,
            note: L("manage_faster_text_ios", name, mb(bytes)),
            bytes: 0, act: L("manage_get"), ask: nil, onAct: get)
    }
}

/// What the models take, in megabytes under a gigabyte and in gigabytes to
/// a hundredth from one (manage.used_mb, used_gb), and the room left.
private func used(_ total: Int64, _ free: Int64) -> String {
    let used =
        total < 1_000_000_000
        ? L("manage_used_mb", mb(total))
        : L("manage_used_gb", String(format: "%.2f", locale: .current, Double(total) / 1e9))
    let left =
        free < 1_000_000_000
        ? L("manage_free_mb", mb(free))
        : L("manage_free_gb", String(format: "%.1f", locale: .current, Double(free) / 1e9))
    return used + dot + left
}

/// Between the rows, the line a menu draws between its groups, across.
private struct Line: View {
    var body: some View {
        Rectangle().fill(Pk.sunk).frame(height: 1)
    }
}
