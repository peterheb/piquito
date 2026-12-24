import SwiftUI

/// The start screen's top row: the wordmark, which opens About, and the
/// model in use, its menu.
private struct TopRow: View {
    /// under the window's controls, where they are over it, so that the
    /// wordmark keeps the column's edge (Clearance)
    @State private var clear = Clearance()

    var body: some View {
        // the model menu under the wordmark, at the end, where the two
        // don't fit on a line
        ViewThatFits(in: .horizontal) {
            HStack {
                WordmarkButton()
                Spacer()
                ModelMenu()
            }
            VStack(alignment: .trailing, spacing: 8) {
                WordmarkButton().frame(maxWidth: .infinity, alignment: .leading)
                ModelMenu()
            }
        }
        .padding(.top, clear.top)
        .windowControls($clear)
    }
}

/// Speakers, the switch beside where a file is chosen (Android's
/// TellApartRow), named as the desktop's and a transcript's: whether a new
/// transcription finds the speakers (Speakers.on), and what that costs under
/// it, where a phone has no tip to say it. In the zone as wide as its words
/// and switch, in the middle as Choose is; on the side, spread, its switch at
/// the column's edge as the list under it is laid out. Not there where the
/// build offers no speaker model; dimmed while that model downloads.
private struct TellApart: View {
    var spread = false

    var body: some View {
        if Speakers.shared.offer != nil {
            // in the zone as wide as its words where they fit on their lines,
            // else as wide as the zone, the words wrapping: kept to their
            // width at AX2 it pushed the screen past the phone's right edge
            // (the iOS sweep, 2026-12-07)
            if spread {
                row(hugs: false)
            } else {
                ViewThatFits(in: .horizontal) {
                    row(hugs: true)
                    row(hugs: false)
                }
            }
        }
    }

    private func row(hugs: Bool) -> some View {
        let spk = Speakers.shared
        let d = Downloads.shared
        return Toggle(
            isOn: Binding(get: { spk.on }, set: { AppState.shared.switchSpeakers($0) })
        ) {
            VStack(alignment: .leading, spacing: 2) {
                Text(L("speakers_switch"))
                    .font(PkType.ui.font)
                    .foregroundStyle(Pk.ink)
                Text(L("speakers_tell_apart_note"))
                    .font(PkType.small.font)
                    .foregroundStyle(Pk.inkMuted)
            }
            .fixedSize(horizontal: hugs, vertical: true)
            .frame(maxWidth: hugs ? nil : .infinity, alignment: .leading)
            // 16 to the switch, as Android's row has
            .padding(.trailing, 8)
        }
        .tint(Pk.plume)
        .fixedSize(horizontal: hugs, vertical: false)
        .disabled(d.speakers && d.state?.step != .failed)
    }
}

/// The drop zone (app.css, .pk-ready-drop): the prompt and Choose in a
/// dashed zone. A phone has nothing to drop, so the zone says what it is for.
struct Drop: View {
    var body: some View {
        VStack(spacing: 16) {
            Text(L("ready_lead"))
                .font(PkType.lead.font(22))
                .foregroundStyle(Pk.ink)
                .multilineTextAlignment(.center)
                // all its lines, the list under it giving way
                .fixedSize(horizontal: false, vertical: true)
            PkButton(text: L("choose"), kind: .primary, large: true) {
                AppState.shared.pick = .media
            }
            // apart from Choose, 28 to the 16 between the prompt and Choose: a
            // setting for the files to come, not part of choosing this one; at
            // 16 it read as crowding the button
            TellApart().padding(.top, 12)
        }
        .padding(.horizontal, 24)
        .padding(.vertical, 36)
        .frame(maxWidth: .infinity)
        .background(Pk.surface, in: RoundedRectangle(cornerRadius: Radius.radiusUi))
        .overlay {
            RoundedRectangle(cornerRadius: Radius.radiusUi)
                .strokeBorder(Pk.inkMuted, style: StrokeStyle(lineWidth: 2, dash: [6, 4]))
        }
    }
}

/// The start screen (ui/index.html, #ready; Android's Ready): the wordmark
/// and the model in use on the column's top edge, the zone, and the recent
/// list under it; while the list is empty the bird has its place
/// (EmptyBird), so that the zone is where it will be with transcripts: it
/// had sat in the window's middle with the top row and moved up when the
/// first transcript came, away from where the thumb had learned it.
/// Under the zone, what this build has for this device that is not here
/// (Models.notices; app.js, upgrade): the words, which wrap, then Manage
/// models…, where it is downloaded and stays offered, and Not now, which
/// holds until a later build offers something else. Nothing is downloaded
/// unasked.
private struct OfferLine: View {
    let text: String

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(text)
                .pk(PkType.small)
                .foregroundStyle(Pk.inkMuted)
                .fixedSize(horizontal: false, vertical: true)
            // side by side while both fit whole, and one over the other where
            // they don't: at AX3 on the iPhone 17e Manage models… broke over
            // two lines beside Not now (the text-size sweep, 2026-12-17)
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 4) { links }
                VStack(alignment: .leading, spacing: 0) { links }
            }
            .padding(.leading, -4)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    @ViewBuilder private var links: some View {
        LinkButton(text: L("models_manage")) {
            AppState.shared.manageAdding = Models.shared.noticeAdds
            AppState.shared.managing = true
        }
        .fixedSize()
        LinkButton(text: L("upgrade_not_now")) { Models.shared.notNow() }
            .fixedSize()
    }
}

struct Ready: View {
    /// the top row and the zone, as tall as their text size and language make them
    @State private var zone: CGFloat = 330

    var body: some View {
        let listed = !Recents.shared.shown.isEmpty
        GeometryReader { g in
            // where the window, less the top row and the zone, leaves the list
            // less than three rows and its heading, the column scrolls whole,
            // the list in it, rather than being squeezed into what is left
            // (Android's Ready: the zone's 330 and 150 under it)
            let short = g.size.height < zone + 40 + 150
            let column = VStack(spacing: 32) {
                // its whole height always, so that it is measured true and the
                // list is what gives way
                VStack(spacing: 24) {
                    TopRow()
                    VStack(alignment: .leading, spacing: 12) {
                        Drop()
                        if let offer = Models.shared.notice { OfferLine(text: offer) }
                    }
                }
                .fixedSize(horizontal: false, vertical: true)
                .onGeometryChange(for: CGFloat.self) {
                    $0.size.height
                } action: {
                    zone = $0
                }
                if listed {
                    RecentList(scrolls: !short)
                } else if !short {
                    // in the room the list would have, at most 72% of the
                    // column's width and 400 wide, as the desktop's; none
                    // where the column scrolls, with no room to give it
                    EmptyBird(widest: 400, share: 0.72)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
            .frame(maxWidth: 640)
            // a phone's 16, as every screen's, and its top row on the line the
            // work's header has, 11 down round its 40 (Header): at 20 the row
            // moved 9 between the two (the layout audit, 2026-11-01)
            .padding(.horizontal, g.size.width < 600 ? 16 : 40)
            .padding(.top, 11)
            .padding(.bottom, 16)
            if short {
                ScrollView { column.frame(maxWidth: .infinity) }
            } else {
                column.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            }
        }
    }
}

/// A window with room for the work beside it keeps the start screen's top
/// row and recent list in a column at its left, the side, as the desktop's
/// does: beside the zone, the bird in the list's place while the list is
/// empty (EmptyBird), or beside the transcript open, whose row it marks
/// (Android's Side). While a transcription runs, the rows wait for it, dimmed.
struct Side: View {
    var body: some View {
        let t = Transcriber.shared
        let open = t.step != .none
        HStack(spacing: 0) {
            VStack(alignment: .leading, spacing: 16) {
                // on the work's header's line, its 40 in the middle of the
                // header's 62, and Choose with the strip's top, 5 under it
                // (Header, Strip): the side's first row 9 lower read as out
                // of line with the header (Peter, the M1 iPad, 2026-11-01)
                TopRow()
                if open {
                    PkButton(text: L("choose"), stretch: true) { AppState.shared.pick = .media }
                        .disabled(t.running)
                    TellApart(spread: true)
                }
                if !Recents.shared.shown.isEmpty
                    || (open && !Recents.shared.shown.contains { $0.id == t.id })
                {
                    RecentList(scrolls: true, open: open ? t.id : nil, side: true)
                }
                // the bird in the Spacer's place, the column's height under
                // the top row its own, so that it is in the middle of it as
                // Android's and the desktop's are: beside the Spacer it had
                // half of it
                if !open && Recents.shared.shown.isEmpty {
                    EmptyBird().frame(maxWidth: .infinity, maxHeight: .infinity)
                } else {
                    Spacer(minLength: 0)
                }
            }
            .padding(.leading, 20)
            .padding(.trailing, 16)
            .padding(.top, 11)
            .padding(.bottom, 16)
            .frame(width: 300)
            .overlay(alignment: .trailing) { Rectangle().fill(Pk.sunk).frame(width: 1) }
            ZStack {
                if open {
                    Work()
                } else {
                    Drop().frame(maxWidth: 560).padding(.horizontal, 40)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }
}

/// The recent list (app.css, .pk-recent): its heading and Clear, which asks
/// first, then each transcript, newest first, opened by a tap; taken off
/// the list by a swipe or a long press's menu (app.js, renderReady). In the
/// side, the transcript open is marked, or heads the list where the list
/// doesn't have it.
private struct RecentList: View {
    let scrolls: Bool
    var open: String? = nil
    var side = false
    @State private var asking = false

    var body: some View {
        let items = Recents.shared.shown
        let t = Transcriber.shared
        let live = side && open != nil && !items.contains { $0.id == open }
        VStack(spacing: 4) {
            HStack {
                Text(L("recent_title")).pk(PkType.ui).foregroundStyle(Pk.ink)
                Spacer()
                if !items.isEmpty {
                    // 44 pt to the finger inside the button, its words where they
                    // were: padded outside it, the target stayed 32x14 (the iOS
                    // sweep, 2026-12-07)
                    Button {
                        asking = true
                    } label: {
                        Text(L("recent_clear"))
                            .padding(.horizontal, 8)
                            .padding(.vertical, 15)
                            .contentShape(Rectangle())
                    }
                    .font(PkType.ui.font(13))
                    .foregroundStyle(Pk.inkMuted)
                    .padding(.horizontal, -8)
                    .padding(.vertical, -15)
                    .accessibilityLabel(L("recent_clear_label"))
                    .disabled(t.running)
                }
            }
            .padding(.horizontal, 12)
            .padding(.bottom, 4)
            let rows = VStack(spacing: 2) {
                if live { LiveRow() }
                ForEach(items) { r in
                    RecentRow(r: r, current: r.id == open)
                        .disabled(t.running)
                        .opacity(t.running ? 0.45 : 1)
                }
            }
            if scrolls {
                ScrollView { rows }
            } else {
                rows
            }
        }
        .padding(.top, side ? 4 : 8)
        .alert(L("ask_clear_title"), isPresented: $asking) {
            Button(L("ask_clear"), role: .destructive) { Recents.shared.clear() }
            Button(L("ask_cancel"), role: .cancel) {}
        } message: {
            Text(L("ask_clear_text"))
        }
    }
}

/// When a transcript finished, as the desktop's list says it: Today,
/// Yesterday, else the date, its year if not this one's (app.js, when).
private func whenDone(_ secs: UInt64) -> String {
    let day = Date(timeIntervalSince1970: TimeInterval(secs))
    let cal = Calendar.current
    if cal.isDateInToday(day) { return L("date_today") }
    if cal.isDateInYesterday(day) { return L("date_yesterday") }
    let f = DateFormatter()
    f.locale = AppLanguage.shared.locale
    f.setLocalizedDateFormatFromTemplate(
        cal.isDate(day, equalTo: Date(), toGranularity: .year) ? "MMMd" : "yMMMd")
    return f.string(from: day)
}

/// A transcript of the list: its icon, its name, its length and when it
/// finished, on a line where the list is wide, else its length and date
/// under its name. The one open beside the side on the surface.
private struct RecentRow: View {
    let r: RecentItem
    let current: Bool
    /// what the name keeps beside its length and date before they go under
    /// it: 250 at the default text size, scaled as the text is, as Android's
    /// (Dp.withText); a phone's list then puts them under, as Files and Voice
    /// Memos do, where a 180 kept one line on the iPhone 17 and two on a
    /// Pixel 5 of nearly its width (the layout audit, 2026-11-01)
    @ScaledMetric(relativeTo: .subheadline) private var nameFloor: CGFloat = 250

    var body: some View {
        let length = hms(r.duration, r.duration)
        let date = whenDone(r.finished)
        Button {
            if !current { AppState.shared.openRecent(r.id) }
        } label: {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 10) {
                    PkIcon.file.frame(width: 16, height: 16)
                    Text(r.name).font(PkType.ui.font(14)).lineLimit(1).truncationMode(.middle)
                        .frame(minWidth: nameFloor, maxWidth: .infinity, alignment: .leading)
                    Text(length).font(PkType.stamp.font(13)).monospacedDigit().foregroundStyle(
                        Pk.inkMuted)
                    Text(date).pk(PkType.small).foregroundStyle(Pk.inkMuted).frame(
                        minWidth: 72, alignment: .trailing)
                }
                HStack(spacing: 10) {
                    PkIcon.file.frame(width: 16, height: 16)
                    VStack(alignment: .leading, spacing: 0) {
                        Text(r.name).font(PkType.ui.font(14)).lineLimit(1).truncationMode(.middle)
                        HStack(spacing: 0) {
                            Text(length).font(PkType.stamp.font(13)).monospacedDigit()
                            Text(dot + date).pk(PkType.small)
                        }
                        .foregroundStyle(Pk.inkMuted)
                    }
                    Spacer(minLength: 0)
                }
            }
            .foregroundStyle(Pk.ink)
            .padding(.horizontal, 12)
            .padding(.vertical, 10)
            .frame(minHeight: 48)
            .background(
                current ? Pk.surface : Color.clear,
                in: RoundedRectangle(cornerRadius: Radius.radiusUi)
            )
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        // its length in words: its texts together read "00:10,  · Dec 13",
        // digits and a dot (Apple's accessibility audit's tree, 2026-12-17)
        .accessibilityLabel(L("recent_row", r.name, spoken(r.duration), date))
        .accessibilityAddTraits(current ? .isSelected : [])
        .contextMenu {
            Button(role: .destructive) {
                forget()
            } label: {
                Text(L("recent_remove_item"))
                Text(L("recent_remove_note"))
            }
        }
        .accessibilityAction(named: L("recent_remove", r.name)) { forget() }
    }

    private func forget() {
        if current { AppState.shared.leave() }
        Recents.shared.part(r.id)
    }
}

/// The transcript open beside the side that the list doesn't have (app.js,
/// liveHtml): under way, stopped or failed; its name, and how far it has got.
private struct LiveRow: View {
    var body: some View {
        let t = Transcriber.shared
        let pct = percent(t.done)
        let (status, ink): (String, Color) = {
            switch t.step {
            // while Core ML compiles the model's encoder, that (Transcriber.preparing);
            // loading and preparing with their time from steady seconds (counted)
            case .loading:
                return (
                    t.counted(L(t.preparing ? "status_preparing" : "status_loading")), Pk.inkMuted
                )
            case .reading:
                return (
                    t.preparing ? t.counted(L("status_preparing")) : L("status_reading"),
                    Pk.inkMuted
                )
            case .transcribing: return (L("status_transcribing", pct), Pk.inkMuted)
            case .stopped: return (L("status_stopped_at", pct), Pk.inkMuted)
            case .done: return (L("status_done"), Pk.ok)
            default: return (L("status_failed"), Pk.err)
            }
        }()
        HStack(spacing: 10) {
            PkIcon.file.frame(width: 16, height: 16).foregroundStyle(Pk.ink)
            VStack(alignment: .leading, spacing: 0) {
                Text(t.name).font(PkType.ui.font(14)).foregroundStyle(Pk.ink).lineLimit(1)
                    .truncationMode(.middle)
                HStack(spacing: 4) {
                    if t.step == .done { PkIcon.check.frame(width: 14, height: 14) }
                    Text(status).pk(PkType.small).lineLimit(1)
                }
                .foregroundStyle(ink)
            }
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
        .frame(minHeight: 48)
        .background(Pk.surface, in: RoundedRectangle(cornerRadius: Radius.radiusUi))
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isSelected)
    }
}
