import SwiftUI

/// Transcribe again (the desktop's redo, ui/app.js; the 1.0 mocks'
/// PhoneAgain; Android's the same): the transcript's recording, or the
/// passage of a mark, heard again with another model, for that run alone,
/// the model in use staying as it was; the transcript shown kept as an
/// earlier version of the new one, which Earlier versions switches back to.
/// The models that transcribe the language, the most accurate first by what
/// each measured in it (models.json's measured), the one that made the
/// transcript not among them, and a model not here downloaded in the sheet
/// before it runs. The language is the transcript's words' (main.rs,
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

    /// A model's error rate in lang, where it was measured there.
    static func error(_ v: ModelView, _ lang: String) -> Double? {
        v.measured.first { $0.language == lang }?.rate
    }

    /// Accuracy as five dots, by how many more words in a hundred a model
    /// gets wrong than the most accurate model in the language: five within
    /// one, then 2.5, 5 and 10. By the difference and not the ratio (Peter,
    /// 2026-12-11: they're all pretty good in English): a ratio gave v2 four
    /// to the 2B's five for 1.92% to 1.68%, a word in four hundred, where now
    /// all four have five (app.js, dotsOf). 0, none drawn, for a model not
    /// measured in it.
    static func dots(_ v: ModelView, _ lang: String) -> Int {
        let all = Models.shared.offers.compactMap { error($0.entry, lang) }
        guard let e = error(v, lang), let least = all.min() else { return 0 }
        let more = (e - least) * 100
        return 5 - [1, 2.5, 5, 10].filter { more > $0 }.count
    }

    /// Whether v makes the fewest errors in lang of the catalog's models:
    /// "Most accurate", wherever the ranking puts it (models).
    static func best(_ v: ModelView, _ lang: String) -> Bool {
        guard let e = error(v, lang) else { return false }
        return !Models.shared.offers.contains { (error($0.entry, lang) ?? .infinity) < e }
    }

    /// The models offered for lang, not the one that made the transcript
    /// (app.js, redoModels): the most dots first, and among models with as
    /// many, one already here, then the smaller, then the fewer errors. Dots
    /// a point apart are as good as each other, and in 1.0 every choice leans
    /// toward the smaller model (Peter, 2026-12-11): ranked by errors alone,
    /// English opened on the 2B, a 2 GB download, over installed models with
    /// five dots too.
    static func models(_ lang: String, made: String) -> [Offer] {
        Models.shared.offers
            .filter { $0.entry.languages.contains(lang) && $0.name != made }
            .map { (o: $0, dots: dots($0.entry, lang)) }
            .sorted { a, b in
                if a.dots != b.dots { return a.dots > b.dots }
                if a.o.have != b.o.have { return a.o.have }
                if a.o.bytes != b.o.bytes { return a.o.bytes < b.o.bytes }
                return (error(a.o.entry, lang) ?? .infinity) < (error(b.o.entry, lang) ?? .infinity)
            }
            .map(\.o)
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
    @State private var tall: CGFloat = 480
    @Environment(\.horizontalSizeClass) private var size
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        let t = Transcriber.shared
        let made = t.transcript?.model ?? ""
        let models = Again.models(lang, made: made)
        // the person's model for the language (Manage models), else the first
        let chosen =
            models.first { $0.name == pick }
            ?? models.first { $0.name == Models.shared.chosen(for: lang) } ?? models.first
        // the choice among those shown, however many Show more would leave out
        let at = chosen.flatMap { c in models.firstIndex { $0.name == c.name } } ?? 0
        let shown = more ? models : Array(models.prefix(max(2, at + 1)))
        let d = Downloads.shared
        let dl = waiting ? d.state.flatMap { $0.name == chosen?.name ? $0 : nil } : nil
        let going = dl != nil || busy
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                HStack(spacing: 12) {
                    Text(L("redo_title"))
                        .font(PkType.bodyStrong.font(20))
                        .foregroundStyle(Pk.ink)
                        .accessibilityAddTraits(.isHeader)
                    Spacer(minLength: 0)
                    languageMenu.disabled(going)
                }
                if open.mark != nil {
                    scope.disabled(going)
                }
                VStack(spacing: 6) {
                    if models.isEmpty {
                        Text(L("redo_none", languageName(lang)))
                            .pk(PkType.small)
                            .foregroundStyle(Pk.inkMuted)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    ForEach(shown, id: \.id) { m in
                        row(m, best: Again.best(m.entry, lang), on: m.name == chosen?.name)
                            .disabled(going)
                    }
                    if models.count > shown.count && !going {
                        PkButton(text: L("redo_more", models.count - shown.count), kind: .ghost) {
                            more = true
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
                .accessibilityElement(children: .contain)
                .accessibilityLabel(L("redo_models"))
                Text(
                    L("redo_made", Models.shared.labelOf(made)) + " "
                        + L(open.mark != nil && !whole ? "redo_kept_passage" : "redo_kept")
                )
                .pk(PkType.small)
                .foregroundStyle(Pk.inkMuted)
                .fixedSize(horizontal: false, vertical: true)
                foot(chosen, dl: dl)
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
        .presentationDetents([.height(tall), .large])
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
        .onChange(of: chosen?.have == true) { _, have in
            if have && waiting {
                waiting = false
                if let chosen { go(chosen) }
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

    /// A model as a choice: its name, the most accurate in the language and
    /// whether it is here or what its download takes, and its dots.
    private func row(_ m: Offer, best: Bool, on: Bool) -> some View {
        let size =
            m.have
            ? L("redo_installed")
            : L("redo_download_size", sizeText(m.bytes - m.partial))
        let sub = (best ? [L("redo_best", languageName(lang))] : []) + [size]
        let n = Again.dots(m.entry, lang)
        return Button {
            pick = m.name
        } label: {
            HStack(spacing: 12) {
                Circle()
                    .strokeBorder(Pk.ink, lineWidth: on ? 6 : 2)
                    .frame(width: 20, height: 20)
                VStack(alignment: .leading, spacing: 4) {
                    Text(label(m.key)).font(PkType.bodyStrong.font(17)).foregroundStyle(Pk.ink)
                    Text(sub.joined(separator: dot))
                        .font(PkType.small.font(14))
                        .foregroundStyle(Pk.inkMuted)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                Dots(n: n)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 12)
            .frame(minHeight: 44)
            .background {
                if on {
                    RoundedRectangle(cornerRadius: Radius.radiusUi)
                        .fill(Pk.surface)
                        .overlay(
                            RoundedRectangle(cornerRadius: Radius.radiusUi)
                                .stroke(Pk.ink, lineWidth: 2))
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
            VStack(alignment: .leading, spacing: 10) {
                Text(
                    dl.step == .failed
                        ? words(dl.problem?.key, host: "models.pktito.net")
                        : L("manage_downloading", mb(dl.got), mb(dl.total))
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

/// Five dots of accuracy (Again.dots), none drawn for a model not measured.
struct Dots: View {
    let n: Int

    var body: some View {
        HStack(spacing: 3) {
            if n > 0 {
                ForEach(1...5, id: \.self) { i in
                    Circle().fill(i <= n ? Pk.ink : Pk.ink.opacity(0.25)).frame(width: 8, height: 8)
                }
            }
        }
        .accessibilityElement()
        .accessibilityLabel(n > 0 ? L("redo_accuracy", n) : "")
        .accessibilityHidden(n == 0)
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
    @State private var tall: CGFloat = 320
    @State private var problem: String?
    @Environment(\.horizontalSizeClass) private var size
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        let t = Transcriber.shared
        let order = t.earlier.indices.sorted { t.earlier[$0].finished > t.earlier[$1].finished }
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                Text(L("versions_title"))
                    .pk(PkType.ui)
                    .foregroundStyle(Pk.ink)
                    .accessibilityAddTraits(.isHeader)
                    .padding(.bottom, 12)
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
                Rectangle().fill(Pk.sunk).frame(height: 1)
                if let problem {
                    Text(problem).pk(PkType.small).foregroundStyle(Pk.err).padding(.top, 12)
                }
                HStack {
                    Spacer()
                    PkButton(text: L("sheet_close"), minWidth: 80) { dismiss() }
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
        .presentationDetents([.height(tall), .large])
        .presentationDragIndicator(.visible)
        .background(Pk.ground)
    }

    private func version(_ name: String, _ lines: [String], on: Bool, act: @escaping () -> Void)
        -> some View
    {
        VStack(spacing: 0) {
            Rectangle().fill(Pk.sunk).frame(height: 1)
            Button(action: act) {
                HStack(spacing: 12) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(name).pk(PkType.ui).foregroundStyle(Pk.ink)
                        Text(lines.joined(separator: dot))
                            .pk(PkType.small)
                            .foregroundStyle(Pk.inkMuted)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    if on { PkIcon.check.frame(width: 18, height: 18).foregroundStyle(Pk.ink) }
                }
                .padding(.vertical, 12)
                .frame(minHeight: 44)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            // the one shown is in ink, its check saying so, as a menu's choice
            .allowsHitTesting(!on)
            .accessibilityAddTraits(on ? .isSelected : [])
        }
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
