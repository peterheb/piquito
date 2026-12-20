import SwiftUI

/// About (ui/index.html, #about; Android's About): the mascot, and under or
/// beside it Piquito's name, what it is, its version and the engine's code
/// for this processor, its copyright and links, and the credits: the
/// models, whose makers and licenses open over About as Privacy does, and
/// everything else, whose licenses do. As the desktop's, the mascot is over the words in
/// a portrait window or one under 600 wide, the words as tall as they are
/// and the mascot the rest, 160 at the least; and beside them otherwise
/// (app.css, .pk-about). The mascot is the desktop's garden, its budgie
/// answering taps as the desktop's does clicks (Mascot).
struct About: View {
    enum Sheet: String, Identifiable {
        case privacy, models, notices
        var id: String { rawValue }
    }

    @State private var sheet: Sheet?
    /// the way back past the window's controls, where they are (Clearance)
    @State private var clear = Clearance()
    @State private var tall: CGFloat = 0
    @Environment(\.dynamicTypeSize) private var type

    var body: some View {
        GeometryReader { g in
            let narrow = g.size.width < 600
            let stacked = narrow || g.size.height >= g.size.width
            let wide = g.size.width >= 880
            // the credits beside their names while there is room for both,
            // under them where the widest name doesn't fit its column
            let words = Credits(twoColumns: (stacked || wide) && Credit<EmptyView>.namesFit(type)) {
                sheet = $0
            }
            ZStack(alignment: .topLeading) {
                if stacked {
                    // a phone scrolls the two together where the words fill it
                    ScrollView {
                        VStack(spacing: 0) {
                            Stage().frame(height: max(g.size.height - tall, 160))
                            words
                                // a phone's 16, as every screen's (the layout audit, 2026-11-01)
                                .padding(
                                    narrow
                                        ? EdgeInsets(top: 24, leading: 16, bottom: 28, trailing: 16)
                                        : EdgeInsets(top: 28, leading: 40, bottom: 32, trailing: 40)
                                )
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .onGeometryChange(for: CGFloat.self) {
                                    $0.size.height
                                } action: {
                                    tall = $0
                                }
                        }
                    }
                    .scrollBounceBehavior(.basedOnSize)
                } else {
                    HStack(spacing: 0) {
                        Stage().frame(width: g.size.width * 1.08 / 2.08)
                        // in the middle while they fit, else scrolled from their top
                        ScrollView {
                            words
                                .padding(
                                    wide
                                        ? EdgeInsets(top: 32, leading: 40, bottom: 32, trailing: 40)
                                        : EdgeInsets(top: 28, leading: 16, bottom: 28, trailing: 16)
                                )
                                .frame(
                                    maxWidth: .infinity, minHeight: g.size.height,
                                    alignment: .leading)
                        }
                        .scrollBounceBehavior(.basedOnSize)
                    }
                }
                // where the work screen's way back is, past the window's
                // controls where they are (Clearance)
                IconButton(icon: .back, label: L("back"), kind: .ghost) {
                    AppState.shared.about = false
                }
                .padding(.leading, 2 + clear.leading)
                .padding(.top, 11)
                .frame(maxWidth: .infinity, alignment: .topLeading)
                .windowControls($clear)
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(L("about_open"))
        #if DEBUG
            // -sheet privacy, models or notices, with -show about (Root.debugArguments)
            .onAppear {
                let args = CommandLine.arguments
                if let i = args.firstIndex(of: "-sheet"), i + 1 < args.count {
                    sheet = Sheet(rawValue: args[i + 1])
                }
            }
        #endif
        .sheet(item: $sheet) { s in
            // on an iPad, Privacy a form's size and the licenses a page's
            // (app.css, .pk-notices: 600 wide, and 760 by 760)
            switch s {
            case .privacy:
                SheetFrame(title: L("privacy_title")) { Privacy() }.presentationSizing(.form)
            case .models:
                SheetFrame(title: L("models_title")) { ModelCredits() }.presentationSizing(.form)
            case .notices:
                SheetFrame(title: L("notices_title")) { Licenses() }.presentationSizing(.page)
            }
        }
    }
}

/// The mascot on the surface, as large as its place lets it be.
private struct Stage: View {
    var body: some View { Mascot() }
}

/// About's words, at most the desktop's measure wide (.pk-about-in): 34 em
/// of its 14.
private struct Credits: View {
    let twoColumns: Bool
    let open: (About.Sheet) -> Void
    @Environment(\.dynamicTypeSize) private var type

    /// How far a link's place to a finger reaches above and below its small
    /// words, for 44 tall in all (HIG's least): Apple's accessibility audit
    /// found About's links 15 tall. Less as the text grows, so that the
    /// links over one another at the larger sizes don't reach into each
    /// other.
    private var reach: CGFloat {
        max(0, (44 - PkType.small.scaled(type) * PkType.small.lineHeight) / 2)
    }

    /// Documentation, Privacy, GitHub and Discord
    @ViewBuilder private var links: some View {
        let small = PkType.small
        Link(destination: URL(string: "https://piquito.net/guide")!) {
            linked(L("about_docs"), "https://piquito.net/guide", inert: true).pk(small)
                .contentShape(Reach(by: reach))
        }
        Button {
            open(.privacy)
        } label: {
            Text(L("about_privacy")).pk(small).underline().foregroundStyle(Pk.link)
                .contentShape(Reach(by: reach))
        }
        .buttonStyle(.plain)
        Link(destination: URL(string: "https://github.com/peterheb/piquito")!) {
            linked("GitHub", "https://github.com/peterheb/piquito", inert: true).pk(small)
                .contentShape(Reach(by: reach))
        }
        Link(destination: URL(string: "https://discord.gg/FuusfrrDSW")!) {
            linked("Discord", "https://discord.gg/FuusfrrDSW", inert: true).pk(small)
                .contentShape(Reach(by: reach))
        }
    }

    var body: some View {
        let small = PkType.small
        VStack(alignment: .leading, spacing: 12) {
            Wordmark(size: 56).padding(.bottom, 8)
            let tagline = PkStyle(face: PkType.body.face, size: 15, lineHeight: 1.5, tracking: 0)
            linked(
                markdown: L("about_tagline"), style: tagline, size: tagline.scaled(type),
                whole: true
            )
            .pk(tagline)
            .foregroundStyle(Pk.ink)
            VStack(alignment: .leading, spacing: 0) {
                // the engine's code for this processor, without its words (Android's),
                // and ", ANE" where the core runs a model's encoder on the Neural Engine
                // here, as Android names its NPU (PKT-39)
                let ane = Models.shared.offers.contains { $0.entry.runs?.neuralEngine == true }
                Text(
                    L(
                        "about_version", version,
                        Core.backend.components(separatedBy: " (")[0] + (ane ? ", ANE" : ""))
                )
                .pk(small)
                .foregroundStyle(Pk.inkMuted)
                // the line its license's link, the whole of it, as tall as the
                // links: its link alone was its words' 15
                Link(
                    destination: URL(
                        string: "https://github.com/peterheb/piquito/blob/main/LICENSE")!
                ) {
                    linked(markdown: L("about_copyright"), inert: true).pk(small)
                        .foregroundStyle(Pk.inkMuted)
                        .multilineTextAlignment(.leading)
                        .contentShape(Reach(by: reach))
                }
                // on a line, or one over the next where they don't fit, each
                // word whole: at AX2 on the iPhone SE the line broke
                // "Documentat" / "ion" (the layout audit, 2026-11-01)
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: 20) { links }
                    VStack(alignment: .leading, spacing: 8) { links }
                }
                .padding(.top, 6)
            }
            VStack(alignment: .leading, spacing: twoColumns ? 10 : 12) {
                Credit(name: L("about_models_name"), twoColumns: twoColumns) {
                    VStack(alignment: .leading, spacing: 0) {
                        Text(L("about_models_text")).pk(small).foregroundStyle(Pk.inkMuted)
                        Button {
                            open(.models)
                        } label: {
                            Text(L("about_models_open")).pk(small).underline().foregroundStyle(
                                Pk.link
                            )
                            .contentShape(Reach(by: reach))
                        }
                        .buttonStyle(.plain)
                    }
                }
                Credit(name: L("about_else"), twoColumns: twoColumns) {
                    VStack(alignment: .leading, spacing: 0) {
                        Text(L("about_else_list_ios")).pk(small).foregroundStyle(Pk.inkMuted)
                        Button {
                            open(.notices)
                        } label: {
                            Text(L("about_licenses")).pk(small).underline().foregroundStyle(Pk.link)
                                .contentShape(Reach(by: reach))
                        }
                        .buttonStyle(.plain)
                    }
                }
            }
            .padding(.top, 20)
        }
        .frame(maxWidth: 476, alignment: .leading)
    }

    private var version: String {
        Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? ""
    }
}

/// A credit, its name before it 105 wide, or above it where the words are
/// narrow (.pk-credits), or the widest name doesn't fit the 105 at the
/// person's text size.
private struct Credit<What: View>: View {
    let name: String
    let twoColumns: Bool
    @ViewBuilder let what: () -> What

    static var style: PkStyle {
        PkStyle(face: PkType.ui.face, size: 14, lineHeight: 1.45, tracking: 0)
    }

    /// whether each credit's name fits its column on one line
    @MainActor static func namesFit(_ type: DynamicTypeSize) -> Bool {
        let font = style.uiFont(style.scaled(type))
        return [L("about_models_name"), L("about_else")].allSatisfy {
            ($0 as NSString).size(withAttributes: [.font: font]).width <= 105
        }
    }

    var body: some View {
        let style = Credit.style
        if twoColumns {
            HStack(alignment: .top, spacing: 16) {
                Text(name).pk(style).foregroundStyle(Pk.ink).frame(width: 105, alignment: .leading)
                what().frame(maxWidth: .infinity, alignment: .leading)
            }
        } else {
            VStack(alignment: .leading, spacing: 2) {
                Text(name).pk(style).foregroundStyle(Pk.ink)
                what()
            }
        }
    }
}

/// The icon of a link that leaves the app, as an image a line of text can
/// hold: 12 tall, drawn once.
@MainActor private let externalIcon: Image = {
    let r = ImageRenderer(
        content: PkIcon.external.frame(width: 12, height: 12).foregroundStyle(.black))
    r.scale = 3
    return r.uiImage.map { Image(uiImage: $0).renderingMode(.template) }
        ?? Image(systemName: "arrow.up.right.square")
}()

/// One of the desktop's *_html strings (Localizable's Markdown, from
/// strings.xml by scripts/strings-ios.py), its links underlined in the
/// link's colour, each, as all of About's links leave the app for another
/// site or the mail app, with the icon of one that does after it, held to
/// its last word (app.js). Its italics in style's face slanted, as the
/// desktop's browser and Android slant a face with no italic of its own:
/// the apps carry none (Android's skew, 0.25).
@MainActor func linked(
    markdown: String, style: PkStyle? = nil, size: CGFloat = 0, whole: Bool = false,
    inert: Bool = false
) -> Text {
    let options = AttributedString.MarkdownParsingOptions(
        interpretedSyntax: .inlineOnlyPreservingWhitespace)
    guard var a = try? AttributedString(markdown: markdown, options: options) else {
        return Text(markdown)
    }
    if let style {
        let slant = CGAffineTransform(a: 1, b: 0, c: 0.25, d: 1, tx: 0, ty: 0)
        // at the size the text around it is (size), the person's text size's
        let s = size > 0 ? size : style.size
        let slanted = Font(
            UIFont(descriptor: style.uiFont(s).fontDescriptor.withMatrix(slant), size: s))
        let runs = a.runs[\.inlinePresentationIntent].filter { $0.0?.contains(.emphasized) == true }
            .map(\.1)
        for r in runs.reversed() {
            a[r].font = slanted
            // the italics one piece, which a line breaks before or after: the
            // tagline's (pronounced "pick-a-tito") broke at its space or its
            // hyphens (the desktop's layout audit, 2026-11-01)
            if whole {
                let kept = String(a[r].characters).replacingOccurrences(of: " ", with: "\u{00A0}")
                    .replacingOccurrences(of: "-", with: "\u{2011}")
                a.replaceSubrange(
                    r,
                    with: AttributedString(
                        kept, attributes: a[r].runs.first?.attributes ?? AttributeContainer()))
            }
        }
    }
    return linked(a, inert: inert)
}

/// Words that are a link, as the Markdown's are; inert, the look of one
/// without it, for a Link round them that a finger finds more easily.
@MainActor func linked(_ text: String, _ url: String, inert: Bool = false) -> Text {
    var a = AttributedString(text)
    a.link = URL(string: url)
    return linked(a, inert: inert)
}

@MainActor private func linked(_ source: AttributedString, inert: Bool = false) -> Text {
    var a = source
    let links = a.runs[\.link].compactMap { $0.0 == nil ? nil : $0.1 }
    for r in links {
        a[r].underlineStyle = .single
        a[r].foregroundColor = Pk.link
        if inert { a[r].link = nil }
    }
    var out = Text(verbatim: "")
    var at = a.startIndex
    for r in links {
        // the word joiner keeps the icon on its word's line
        out =
            out + Text(AttributedString(a[at..<r.upperBound])) + Text(verbatim: "\u{2060}")
            + Text(externalIcon).foregroundStyle(Pk.link).baselineOffset(-1)
        at = r.upperBound
    }
    return out + Text(AttributedString(a[at..<a.endIndex]))
}

/// A sheet over About (app.css, .pk-notices): its title and the way to
/// close it on the surface, what it holds scrolling under them.
private struct SheetFrame<Content: View>: View {
    let title: String
    @ViewBuilder let content: () -> Content
    @Environment(\.dismiss) private var dismiss
    @Environment(\.horizontalSizeClass) private var size

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                Text(title).pk(PkType.ui).foregroundStyle(Pk.ink).accessibilityAddTraits(.isHeader)
                Spacer()
                IconButton(icon: .x, label: L("sheet_close"), kind: .ghost) { dismiss() }
            }
            // the text's edge, and the cross's ink on it, 15 into its 40 (at 12
            // it stood 3 in: 356.0 on the iPhone SE against the text's 359)
            .padding(.leading, sheetEdge(size))
            .padding(.trailing, sheetEdge(size) - 15)
            .padding(.vertical, 6)
            .background(Pk.surface)
            content()
        }
        .background(Pk.ground)
        .presentationDragIndicator(.hidden)
    }
}

private let sheetText = PkStyle(face: PkType.body.face, size: 14, lineHeight: 1.4, tracking: 0)

/// A sheet's edge: a phone's 16, as every screen's, and 24 on an iPad's
/// form sheet, as the desktop's sheets (the layout audit, 2026-11-01).
func sheetEdge(_ size: UserInterfaceSizeClass?) -> CGFloat { size == .compact ? 16 : 24 }

/// Privacy's words (ui/index.html, #privacy), as the apps have them.
private struct Privacy: View {
    @Environment(\.horizontalSizeClass) private var size
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                para(Text(L("privacy_intro")))
                h3(L("privacy_internet"))
                para(linked(markdown: L("privacy_download")))
                para(linked(markdown: L("privacy_stores_ios")))
                para(linked(markdown: L("privacy_links")))
                h3(L("privacy_files"))
                para(Text(L("privacy_files_text")))
                h3(L("privacy_choices"))
                VStack(alignment: .leading, spacing: 0) {
                    item(L("privacy_choice_file"))
                    item(L("privacy_choice_speakers"))
                    item(L("privacy_choice_uninstall_ios"))
                }
                .padding(.bottom, 6)
                h3(L("privacy_questions"))
                para(linked(markdown: L("privacy_ask")))
                Text(L("privacy_updated")).pk(PkType.small).foregroundStyle(Pk.inkMuted)
            }
            .textSelection(.enabled)
            .padding(.horizontal, sheetEdge(size))
            .padding(.top, 16)
            .padding(.bottom, 28)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private func para(_ t: Text) -> some View {
        t.pk(sheetText).foregroundStyle(Pk.ink).frame(maxWidth: 560, alignment: .leading).padding(
            .bottom, 12)
    }

    private func h3(_ s: String) -> some View {
        Text(s)
            .pk(PkStyle(face: PkType.figure.face, size: 17, lineHeight: 1.3, tracking: -0.005))
            .foregroundStyle(Pk.ink)
            .accessibilityAddTraits(.isHeader)
            .padding(.top, 16)
            .padding(.bottom, 6)
    }

    private func item(_ s: String) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 0) {
            Text(verbatim: "•").pk(sheetText).frame(width: 22, alignment: .trailing).padding(
                .trailing, 8)
            Text(s).pk(sheetText)
        }
        .foregroundStyle(Pk.ink)
        .frame(maxWidth: 560, alignment: .leading)
        .padding(.bottom, 6)
    }
}

/// The models the app can use (Core.credits, from the catalog), under what
/// each does: its name, a link to its source; who it is by and its
/// license, a link to it; what Piquito changed of it; and the notice its
/// license asks to be kept.
private struct ModelCredits: View {
    @Environment(\.horizontalSizeClass) private var size
    // the speaker embedder (task embed) is one of the speaker models, listed
    // with the diarizer under Speakers, not under Other
    @State private var all = Core.credits().map { m in
        var m = m
        if m.task == "embed" { m.task = "diarize" }
        return m
    }

    /// the tasks in the order About lists them, then any the catalog adds
    private var tasks: [String] {
        let known = ["transcribe", "diarize", "vad"]
        var seen = Set(known)
        return known.filter { t in all.contains { $0.task == t } }
            + all.map(\.task).filter { seen.insert($0).inserted }
    }

    private func heading(_ task: String) -> String {
        ["transcribe", "diarize", "vad"].contains(task)
            ? L("models_task_" + task) : L("models_task_other")
    }

    var body: some View {
        let name = PkStyle(face: PkType.ui.face, size: 14, lineHeight: 1.45, tracking: 0)
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                Text(L("models_intro")).pk(PkType.small).foregroundStyle(Pk.inkMuted)
                    .frame(maxWidth: 560, alignment: .leading)
                ForEach(tasks, id: \.self) { task in
                    Text(heading(task))
                        .pk(
                            PkStyle(
                                face: PkType.figure.face, size: 17, lineHeight: 1.3,
                                tracking: -0.005)
                        )
                        .foregroundStyle(Pk.ink)
                        .accessibilityAddTraits(.isHeader)
                        .padding(.top, 24)
                    ForEach(all.filter { $0.task == task }) { m in
                        VStack(alignment: .leading, spacing: 0) {
                            linked(m.name, m.source).pk(name).foregroundStyle(Pk.ink)
                            linked(
                                markdown: L("models_by", m.by, "[\(m.license)](\(m.license_url))")
                            )
                            .pk(PkType.small).foregroundStyle(Pk.inkMuted)
                            if m.changes == "int8" {
                                Text(L("models_changes_int8")).pk(PkType.small).foregroundStyle(
                                    Pk.inkMuted)
                            }
                            if let notice = m.notice {
                                Text(verbatim: notice).pk(PkType.small).foregroundStyle(Pk.inkMuted)
                            }
                        }
                        .frame(maxWidth: 560, alignment: .leading)
                        .padding(.top, 10)
                    }
                }
            }
            .textSelection(.enabled)
            .padding(.horizontal, sheetEdge(size))
            .padding(.top, 16)
            .padding(.bottom, 28)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

/// A row of the licenses: what it is, its license, its copyright, its
/// texts' keys, and whether its name is code.
private struct Notice: Identifiable {
    let name: String
    let license: String
    let notice: String
    let keys: [String]
    let code: Bool
    var id: String { name }
}

/// notices.json, which ios/notices.py makes: the typefaces and icons, the
/// libraries, and the texts by key.
private struct Notices {
    let type: [Notice]
    let libraries: [Notice]
    let texts: [String: (title: String, text: String)]

    static func read() -> Notices {
        guard let url = Bundle.main.url(forResource: "notices", withExtension: "json"),
            let d = try? Data(contentsOf: url),
            let j = try? JSONSerialization.jsonObject(with: d) as? [String: Any]
        else {
            return Notices(type: [], libraries: [], texts: [:])
        }
        func rows(_ a: Any?, code: Bool?) -> [Notice] {
            (a as? [[Any]] ?? []).compactMap { r in
                guard r.count >= 4, let n = r[0] as? String, let l = r[1] as? String,
                    let x = r[2] as? String,
                    let k = r[3] as? [String]
                else { return nil }
                return Notice(
                    name: n, license: l, notice: x, keys: k,
                    code: code ?? (r.count > 4 ? r[4] as? Bool ?? false : false))
            }
        }
        let texts = (j["texts"] as? [String: [String: String]] ?? [:]).mapValues {
            ($0["title"] ?? "", $0["text"] ?? "")
        }
        return Notices(
            type: rows(j["type"], code: false), libraries: rows(j["libraries"], code: nil),
            texts: texts)
    }
}

/// The licenses (app.js, noticesHtml): the typefaces and icons, the
/// libraries, and the texts they are under, each once, in the order the
/// list first names them.
private struct Licenses: View {
    @Environment(\.horizontalSizeClass) private var size
    @State private var n = Notices.read()

    var body: some View {
        var seen = Set<String>()
        let keys = (n.type + n.libraries).flatMap(\.keys).filter { seen.insert($0).inserted }
        let h3 = PkStyle(face: PkType.ui.face, size: 14, lineHeight: 1.4, tracking: 0)
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                Text(L("notices_intro")).pk(PkType.small).foregroundStyle(Pk.inkMuted)
                Text(L("notices_type")).pk(h3).foregroundStyle(Pk.ink).padding(.top, 24).padding(
                    .bottom, 6)
                ForEach(n.type) { NoticeRow(x: $0) }
                Text(L("notices_libraries_ios")).pk(h3).foregroundStyle(Pk.ink).padding(.top, 24)
                    .padding(.bottom, 6)
                ForEach(n.libraries) { NoticeRow(x: $0) }
                Text(L("notices_texts")).pk(h3).foregroundStyle(Pk.ink).padding(.top, 24)
                ForEach(keys, id: \.self) { k in
                    let t = n.texts[k] ?? ("", "")
                    VStack(alignment: .leading, spacing: 0) {
                        Text(t.title)
                            .pk(
                                PkStyle(
                                    face: PkType.ui.face, size: 13, lineHeight: 1.4, tracking: 0)
                            )
                            .foregroundStyle(Pk.ink)
                            .padding(.top, 20)
                            .padding(.bottom, 6)
                        Text(t.text.trimmingCharacters(in: .whitespacesAndNewlines))
                            .pk(
                                PkStyle(
                                    face: PkType.code.face, size: 12, lineHeight: 1.5, tracking: 0)
                            )
                            .foregroundStyle(Pk.ink)
                            .textSelection(.enabled)
                            .padding(.horizontal, 14)
                            .padding(.vertical, 12)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .background(
                                Pk.surface, in: RoundedRectangle(cornerRadius: Radius.radiusUi))
                    }
                }
            }
            .padding(.horizontal, sheetEdge(size))
            .padding(.top, 16)
            .padding(.bottom, 28)
        }
    }
}

/// A row of the licenses (.pk-nlist li): its name, a crate's in mono, and
/// its license, and under them its copyright.
private struct NoticeRow: View {
    let x: Notice

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                Text(x.name)
                    .pk(
                        x.code
                            ? PkStyle(
                                face: PkType.code.face, size: 12.5, lineHeight: 1.55, tracking: 0)
                            : PkType.small
                    )
                    .foregroundStyle(Pk.ink)
                    .frame(maxWidth: .infinity, alignment: .leading)
                Text(x.license).pk(PkType.small).foregroundStyle(Pk.inkMuted)
            }
            Text(x.notice).pk(PkType.small).foregroundStyle(Pk.inkMuted)
        }
        .padding(.vertical, 3)
    }
}

/// A control's place to a finger: its box and by more above and below it,
/// where its words are shorter than a finger is wide (About's links).
private struct Reach: Shape {
    let by: CGFloat
    func path(in r: CGRect) -> Path { Path(r.insetBy(dx: 0, dy: -by)) }
}
