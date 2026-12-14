import SwiftUI

/// Transcribe again (the desktop's redo, ui/app.js; the 1.0 mocks'
/// PhoneAgain; Android's the same): the transcript's recording, or the
/// passage of a mark, heard again with another model, for that run alone,
/// the model in use staying as it was; the transcript shown kept as an
/// earlier version of the new one, which Earlier versions switches back to.
/// The models that transcribe the language, in the core's order for it
/// (editions.rs, ranked), the one that made the transcript not among them,
/// starting on the first that is here, and a model not here downloaded in
/// the sheet before it runs. The language is the transcript's words' (main.rs,
/// language) and is told to a model that takes one only where the person
/// chose another: a model left to hear it hears each chunk's own, which a
/// recording that changes language needs (libpktito's docs/COHERE.md).
@MainActor
enum Again {
    /// The sheet, up from a mark (its passage first) or from the
    /// transcript's menu (the whole recording alone).
    struct Open: Identifiable {
        let id = UUID()
        let mark: Unheard?
    }

    /// The models for lang, in the core's order (Core.ranked), not the one
    /// that made the transcript, each with its offer.
    static func models(_ lang: String, made: String) -> [(r: Ranked, o: Offer)] {
        Models.shared.ranked([lang])
            .filter { $0.name != made && $0.dots.first?.n != nil }
            .compactMap { r in Models.shared.offer(r.name).map { (r, $0) } }
    }

    /// Every language a catalog model transcribes, by name.
    static var languages: [String] {
        Array(Set(Models.shared.offers.flatMap(\.entry.languages)))
            .sorted { languageName($0) < languageName($1) }
    }
}

/// A language's name in English, the screen's language (app.js, langName).
func languageName(_ code: String) -> String {
    Locale(identifier: "en").localizedString(forLanguageCode: code) ?? code
}

/// The sheet (the mock's PhoneAgain): its title and the language, a menu;
/// from a mark, This passage or Whole recording; the models as choices, each
/// with its accuracy and whether it is here or what its download takes;
/// what becomes of the transcript shown; and its button, which downloads the
/// model first where it isn't here. A passage is heard with the sheet up and
/// still, a few seconds' work; the whole recording runs as a transcription
/// does, the sheet gone.
struct AgainSheet: View {
    let open: Again.Open
    @State private var lang = ""
    /// the language the transcript's words were heard in, or the system's,
    /// or English: told to the model only where the person chose another
    @State private var guess = ""
    @State private var whole = false
    @State private var pick: String?
    @State private var more = false
    /// the model's download asked for, the run to follow it
    @State private var waiting = false
    @State private var busy = false
    @State private var problem: String?
    @Environment(\.horizontalSizeClass) private var size
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        let t = Transcriber.shared
        let made = t.transcript?.model ?? ""
        let models = Again.models(lang, made: made)
        // the person's pick, else the first here, by the core's order
        let chosen =
            models.first { $0.o.name == pick } ?? models.first { $0.o.have } ?? models.first
        // the choice among those shown, however many Show more would leave out
        let at = chosen.flatMap { c in models.firstIndex { $0.o.name == c.o.name } } ?? 0
        let shown = more ? models : Array(models.prefix(max(2, at + 1)))
        let d = Downloads.shared
        let dl = waiting ? d.state.flatMap { $0.name == chosen?.o.name ? $0 : nil } : nil
        let going = dl != nil || busy
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    HStack(alignment: .center, spacing: 12) {
                        Text(L("redo_language")).pk(PkType.small).foregroundStyle(Pk.inkMuted)
                        Spacer(minLength: 0)
                        languageMenu.disabled(going)
                    }
                    // the sheet's parts 24 apart (space-4): what to hear
                    // again, the models under their heading (8, space-2),
                    // the cards 8 apart and their link 16 under them
                    // (space-3), and the note with the button 16 under it
                    if open.mark != nil {
                        scope.disabled(going).padding(.top, Space.space3)
                    }
                    GroupLabel(text: L("redo_models")).padding(.top, Space.space4)
                    VStack(spacing: Space.space2) {
                        if models.isEmpty {
                            Text(L("redo_none", languageName(lang)))
                                .pk(PkType.small)
                                .foregroundStyle(Pk.inkMuted)
                                .frame(maxWidth: .infinity, alignment: .leading)
                        }
                        ForEach(shown, id: \.o.id) { m in
                            ModelChoice(
                                o: m.o, on: m.o.name == chosen?.o.name,
                                size: m.o.have ? L("models_here_ios", deviceKind) : nil,
                                tap: going ? nil : { pick = m.o.name }
                            ) {
                                LanguageDots(r: m.r, tag: false)
                            }
                        }
                    }
                    .padding(.top, Space.space2)
                    .accessibilityElement(children: .contain)
                    .accessibilityLabel(L("redo_models"))
                    if models.count > shown.count && !going {
                        LinkButton(text: L("redo_more", models.count - shown.count)) {
                            more = true
                        }
                        // its target's 8 over and under its words outside the
                        // stack, as Android's LinkButton: 16 under the cards
                        .padding(.horizontal, -4)
                        .padding(.vertical, -Space.space2)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(.top, Space.space3)
                    }
                    Text(
                        L(
                            open.mark != nil && !whole ? "redo_kept_now_passage" : "redo_kept_now",
                            Models.shared.labelOf(made))
                    )
                    .pk(PkType.small)
                    .font(PkType.small.font(14))
                    .foregroundStyle(Pk.inkMuted)
                    .fixedSize(horizontal: false, vertical: true)
                    // the link's line and the note's own make up the rest: 24
                    // ink to ink from the models' part
                    .padding(.top, 21)
                    foot(chosen?.o, dl: dl).padding(.top, Space.space3)
                }
                .padding(.horizontal, sheetEdge(size))
                .padding(.vertical, Space.space3)
            }
            .scrollBounceBehavior(.basedOnSize)
            .background(Pk.ground)
            .sheetBar(L("redo_title")) { dismiss() }
        }
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
        .interactiveDismissDisabled(busy)
        .background(Pk.ground)
        .onAppear {
            let langs = Again.languages
            let own = Locale.current.language.languageCode?.identifier ?? "en"
            let said = [t.language, own, "en"].first { langs.contains($0) } ?? langs.first ?? "en"
            lang = said
            guess = said
            whole = open.mark == nil
        }
        // the model here, its download done: the run follows
        .onChange(of: chosen?.o.have == true) { _, have in
            if have && waiting {
                waiting = false
                if let chosen { go(chosen.o) }
            }
        }
        // a download it started goes with it, and what it had (app.js, closeRedo)
        .onDisappear {
            if waiting, Downloads.shared.only != nil { Downloads.shared.cancel() }
        }
    }

    /// The language, a chip whose menu has every language a model here or
    /// in the catalog transcribes.
    private var languageMenu: some View {
        Menu {
            Picker(
                L("redo_language"),
                selection: Binding(
                    get: { lang },
                    set: {
                        lang = $0
                        more = false
                        pick = nil
                    })
            ) {
                ForEach(Again.languages, id: \.self) { Text(languageName($0)).tag($0) }
            }
        } label: {
            HStack(spacing: 6) {
                Text(languageName(lang)).font(PkType.ui.font(15)).lineLimit(1)
                PkIcon.down.frame(width: 14, height: 14)
            }
            .foregroundStyle(Pk.ink)
            .padding(.horizontal, 12)
            .frame(minHeight: 34)
            .background(Pk.sunk, in: Capsule())
            .contentShape(Rectangle().inset(by: -5))
        }
        .accessibilityLabel(L("redo_language"))
        .accessibilityValue(languageName(lang))
    }

    /// This passage or Whole recording, the two halves of one switch.
    private var scope: some View {
        HStack(spacing: 3) {
            half(L("redo_passage"), on: !whole) { whole = false }
            half(L("redo_whole"), on: whole) { whole = true }
        }
        .padding(3)
        .background(Pk.sunk, in: RoundedRectangle(cornerRadius: Radius.radiusUi))
        .accessibilityElement(children: .contain)
        .accessibilityLabel(L("redo_scope"))
    }

    private func half(_ text: String, on: Bool, _ act: @escaping () -> Void) -> some View {
        Button(action: act) {
            Text(text)
                .font(PkType.ui.font(15))
                .foregroundStyle(on ? Pk.ink : Pk.inkMuted)
                .multilineTextAlignment(.center)
                .frame(maxWidth: .infinity, minHeight: 38)
                .background {
                    if on {
                        RoundedRectangle(cornerRadius: Radius.radiusSm)
                            .fill(Pk.ground)
                            .overlay(
                                RoundedRectangle(cornerRadius: Radius.radiusSm)
                                    .stroke(Pk.inkMuted, lineWidth: 1))
                    }
                }
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    /// The button, or what it set going: the download, as far as it got,
    /// with Cancel, and Try again where it failed; the passage being heard;
    /// or what went wrong.
    @ViewBuilder private func foot(_ m: Offer?, dl: DownloadState?) -> some View {
        if busy {
            HStack(spacing: 10) {
                Spinner()
                Text(L("redo_hearing")).pk(PkType.small).foregroundStyle(Pk.inkMuted)
            }
            .frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
            .accessibilityElement(children: .combine)
        } else if let dl {
            VStack(alignment: .leading, spacing: Space.space3) {
                Text(
                    dl.step == .failed
                        ? words(dl.problem?.key, host: "models.pktito.net")
                        : L("manage_downloading", sizeText(dl.got), sizeText(dl.total))
                )
                .pk(PkType.small)
                .foregroundStyle(dl.step == .failed ? Pk.err : Pk.inkMuted)
                HStack(spacing: 8) {
                    PkButton(text: L("ask_cancel")) {
                        waiting = false
                        Downloads.shared.cancel()
                    }
                    if dl.step == .failed {
                        PkButton(text: L("download_try_again"), kind: .primary) {
                            Downloads.shared.retry()
                        }
                    }
                }
            }
        } else {
            VStack(alignment: .leading, spacing: Space.space3) {
                if let problem {
                    Text(problem).pk(PkType.small).foregroundStyle(Pk.err)
                        .fixedSize(horizontal: false, vertical: true)
                }
                PkButton(
                    text: L(m?.have == false ? "redo_download_go" : "redo_go"), kind: .primary,
                    large: true, stretch: true
                ) {
                    if let m { go(m) }
                }
                .disabled(m == nil || Downloads.shared.running)
            }
        }
    }

    /// The model here: the passage heard again, the sheet waiting, or the
    /// whole recording transcribed again, the sheet gone. Not here: its
    /// download first, in the sheet.
    private func go(_ m: Offer) {
        problem = nil
        if !m.have {
            waiting = true
            Downloads.shared.start(m, only: true)
            return
        }
        let language = lang != guess ? lang : ""
        let t = Transcriber.shared
        if let mark = open.mark, !whole {
            busy = true
            Task {
                do {
                    try await t.hearAgain(mark, model: m.name, language: language)
                    busy = false
                    dismiss()
                } catch {
                    busy = false
                    problem = error.localizedDescription
                }
            }
            return
        }
        dismiss()
        AppState.shared.transcribeAgain(with: m.name, language: language)
    }
}

/// A passage where the model likely failed, between the rows at its time
/// (app.js, passageHtml): how much speech it wrote nothing for, or how long
/// it wrote too few words or the same ones over and over, and another model
/// to try there. Not a row: the search counts sentences alone.
struct MarkRow: View {
    let mark: Unheard
    let base: Timebase
    /// the rows' text's inset in their ground (Work, SegRow.inset)
    let inset: CGFloat
    let seek: () -> Void
    let onTry: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(alignment: .firstTextBaseline, spacing: 0) {
                Button(action: seek) {
                    Text(hms(mark.start, base.duration))
                        .font(PkType.stamp.font(13))
                        .foregroundStyle(Pk.inkMuted)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(L("play_from", hms(mark.start, base.duration)))
                Text(dot + mark.words)
                    .font(PkType.ui.font(15))
                    .foregroundStyle(Pk.inkMuted)
                    .fixedSize(horizontal: false, vertical: true)
            }
            Button(action: onTry) {
                Text(L("mark_try"))
                    .font(PkType.ui.font(15))
                    .foregroundStyle(Pk.ink)
                    .frame(minHeight: 44, alignment: .leading)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.top, 10)
        .padding(.horizontal, inset)
        .overlay(alignment: .top) { Dashed() }
        .overlay(alignment: .bottom) { Dashed() }
        .padding(.vertical, 6)
    }

    private struct Dashed: View {
        var body: some View {
            GeometryReader { g in
                Path { p in
                    p.move(to: .zero)
                    p.addLine(to: CGPoint(x: g.size.width, y: 0))
                }
                .stroke(Pk.inkMuted, style: StrokeStyle(lineWidth: 1, dash: [4, 3]))
            }
            .frame(height: 1)
        }
    }
}

/// The transcript's versions (app.js, versionsMenu): the one shown, with
/// the passages another model heard again in it, and each earlier one, the
/// newest first, with when it was made; one picked is shown in its place,
/// the one shown kept where it was (recent.rs, use_version).
struct VersionsSheet: View {
    @State private var problem: String?
    @Environment(\.horizontalSizeClass) private var size
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        let t = Transcriber.shared
        let order = t.earlier.indices.sorted { t.earlier[$0].finished > t.earlier[$1].finished }
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: Space.space2) {
                    version(
                        Models.shared.labelOf(t.transcript?.model ?? ""),
                        [L("versions_now")] + t.passages.map(passageLine), on: true
                    ) {}
                    ForEach(order, id: \.self) { n in
                        let v = t.earlier[n]
                        version(
                            Models.shared.labelOf(v.model),
                            [made(v.finished)] + v.passages.map(passageLine), on: false
                        ) {
                            Task {
                                do {
                                    try await t.useVersion(n)
                                    dismiss()
                                } catch {
                                    problem = error.localizedDescription
                                }
                            }
                        }
                    }
                    if let problem {
                        Text(problem).pk(PkType.small).foregroundStyle(Pk.err)
                            .padding(.top, Space.space3 - Space.space2)
                    }
                }
                .padding(.horizontal, sheetEdge(size))
                .padding(.vertical, Space.space3)
            }
            .scrollBounceBehavior(.basedOnSize)
            .background(Pk.ground)
            .sheetBar(L("versions_title")) { dismiss() }
        }
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
        .background(Pk.ground)
    }

    /// A version as a choice, as Transcribe again's models are: its model,
    /// when it was made and what was heard again in it; the one shown chosen.
    private func version(_ name: String, _ lines: [String], on: Bool, act: @escaping () -> Void)
        -> some View
    {
        Button(action: act) {
            HStack(alignment: .firstTextBaseline, spacing: 14) {
                ChoiceRadio(on: on)
                    .alignmentGuide(.firstTextBaseline) { $0[VerticalAlignment.center] + 5 }
                VStack(alignment: .leading, spacing: Space.space1) {
                    Text(name).font(PkType.figure.font(17)).tracking(-0.17).foregroundStyle(Pk.ink)
                    Text(lines.joined(separator: dot))
                        .pk(PkType.small)
                        .foregroundStyle(Pk.inkMuted)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(Space.space3)
            .frame(minHeight: 44)
            .background(
                on ? Pk.ground : Pk.surface, in: RoundedRectangle(cornerRadius: Radius.radiusUi)
            )
            .overlay {
                if on {
                    RoundedRectangle(cornerRadius: Radius.radiusUi).strokeBorder(
                        Pk.ink, lineWidth: 2)
                }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        // the one shown is chosen; another picked is shown in its place
        .allowsHitTesting(!on)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    /// When a version was made: its day, month and time (app.js, madeWhen).
    private func made(_ secs: UInt64) -> String {
        Date(timeIntervalSince1970: Double(secs)).formatted(
            .dateTime.day().month(.abbreviated).hour().minute())
    }
}

/// A passage another model heard again in a version, said so (app.js,
/// heardAgain): "Cohere 2B for 3:24 to 4:36".
@MainActor func passageLine(_ p: Passage) -> String {
    L(
        "versions_passage", Models.shared.labelOf(p.model),
        L("versions_range", clock(p.start), clock(p.end)))
}
