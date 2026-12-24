import SwiftUI

/// A model as setup, Add a model and Transcribe again show it (the 1.0
/// review's card; Android's ModelChoice): its radio where it is one of
/// several, its name and its size (or that it is here), who made it and its
/// id, then one line of what it does for the person (its dots in each of
/// their languages, or the languages it covers, given by the caller), and
/// its details where they are open. The chosen one on the ground in an ink
/// ring, the others on surface.
struct ModelChoice<Line: View>: View {
    let o: Offer
    var on = false
    var radio = true
    /// what stands where the size does: the size, or that it is here
    var size: String?
    var open = false
    /// a Details link under it, which opens it (setup's one card)
    var details = false
    var tap: (() -> Void)?
    @ViewBuilder let line: Line
    @State private var shown = false

    var body: some View {
        let isOpen = open || shown
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .firstTextBaseline, spacing: 14) {
                if radio {
                    ChoiceRadio(on: on)
                        .alignmentGuide(.firstTextBaseline) { $0[VerticalAlignment.center] + 5 }
                }
                VStack(alignment: .leading, spacing: 0) {
                    ViewThatFits(in: .horizontal) {
                        HStack(alignment: .firstTextBaseline, spacing: 12) {
                            name.fixedSize()
                            Spacer(minLength: 0)
                            sizeView
                        }
                        VStack(alignment: .leading, spacing: 2) {
                            name
                            sizeView
                        }
                    }
                    // the card's lines 11 apart ink to ink, as the desktop's
                    // card's: the name's 4 and its descent, the byline's 6 and
                    // the lines over and under their letters; its details a
                    // group of their own 8 under them (space-2)
                    Text(byLine(o.entry))
                        .pk(PkType.small)
                        .foregroundStyle(Pk.inkMuted)
                        .fixedSize(horizontal: false, vertical: true)
                        .padding(.top, Space.space1)
                    line
                        .font(PkType.small.font(14))
                        .foregroundStyle(Pk.inkMuted)
                        .padding(.top, 6)
                    if isOpen {
                        ModelDetails(o: o).padding(.top, Space.space2)
                    } else if details {
                        // its target's 8 above and below its words reaches into
                        // the card's padding, so the card's foot is as deep as
                        // its top
                        Button {
                            shown = true
                        } label: {
                            Text(L("setup_details"))
                                .font(PkType.small.font(13))
                                .underline()
                                .foregroundStyle(Pk.ink)
                                .padding(.vertical, Space.space2)
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .padding(.vertical, -Space.space2)
                        .frame(maxWidth: .infinity, alignment: .trailing)
                        .padding(.top, Space.space2)
                    }
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        // 16 round (space-3), and 2 more under the last line: the name's
        // line stands 2 over its letters, so the bands match, ink to edge
        .padding(.horizontal, Space.space3)
        .padding(.top, Space.space3)
        .padding(.bottom, Space.space3 + 2)
        .background {
            RoundedRectangle(cornerRadius: Radius.radiusUi)
                .fill(on ? Pk.ground : Pk.surface)
        }
        .overlay {
            if on {
                RoundedRectangle(cornerRadius: Radius.radiusUi).strokeBorder(Pk.ink, lineWidth: 2)
            }
        }
        .contentShape(Rectangle())
        .onTapGesture {
            if let tap { tap() } else if details { shown.toggle() }
        }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(
            on && radio ? [.isButton, .isSelected] : tap != nil ? [.isButton] : []
        )
        .accessibilityAction { if let tap { tap() } }
    }

    private var name: some View {
        Text(full(o)).font(PkType.figure.font(17)).tracking(-0.17).foregroundStyle(Pk.ink)
    }

    private var sizeView: some View {
        Text(size ?? (o.have ? L("models_downloaded") : sizeText(o.bytes)))
            .font(PkType.stamp.font(13)).foregroundStyle(Pk.inkMuted).lineLimit(1)
    }
}

/// Who made a model and its id, the id in the mono face: "by Cohere,
/// cohere-transcribe-2.0-nano".
func byLine(_ v: ModelView) -> AttributedString {
    var a = AttributedString(L("setup_by", v.by, v.name))
    if let r = a.range(of: v.name, options: .backwards) {
        a[r].font = PkType.stamp.font(12)
    }
    return a
}

/// What a model does in the person's languages, its card's line (app.js,
/// rankHtml; Android's RankLine): the ones it alone is offered for in words
/// ("The only model for Kazakh"), where a meter would compare it with
/// nothing; its accuracy meter in each of the others it is offered for,
/// named (only the name where it has no rate there); those it lacks
/// together ("Lacks Chinese"); its speed here in bolts, where it is offered
/// for one of them, since a model that transcribes none of them is no
/// choice for them however fast; and the Recommended tag at the end, with
/// why it is the one under the line where the line does not say it already.
///
/// Recommended too on a model of one language beside the recommended one
/// (Ranked.beside); of two together (paired) the line says no why, which
/// holds of one alone.
struct RankLine: View {
    let r: Ranked
    var tag = true
    var paired = false

    var body: some View {
        let tagged = tag && (r.recommended || r.beside != nil)
        let why = tagged && r.recommended && !paired ? whyLine(r, inList: true) : ""
        VStack(alignment: .leading, spacing: Space.space1) {
            RowFlow(spacing: 12, lines: 4) {
                if !r.only.isEmpty {
                    Text(L("models_only", languageList(r.only)))
                }
                ForEach(
                    r.dots.filter { $0.n != nil && !r.only.contains($0.language) }, id: \.language
                ) {
                    d in
                    HStack(spacing: 6) {
                        if let n = d.n, n > 0 { Meter(n: n) }
                        Text(languageLabel(d.language))
                    }
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel(
                        (d.n ?? 0) > 0
                            ? L("models_accuracy_in", languageName(d.language), d.n ?? 0)
                            : languageLabel(d.language))
                }
                if !r.lacks.isEmpty {
                    Text(L("models_lacks", languageList(r.lacks)))
                }
                if r.dots.contains(where: { $0.n != nil }) {
                    Bolts(n: r.bolts)
                }
                if tagged {
                    Text(L("models_recommended"))
                        .font(PkType.ui.font(13))
                        .foregroundStyle(Pk.ink)
                        .padding(.horizontal, 9)
                        .padding(.vertical, 1)
                        .background(Pk.sunk, in: Capsule())
                }
            }
            // the card's lines 4 apart (space-1), as the line under the byline
            if !why.isEmpty {
                Text(why).font(PkType.small.font(13)).fixedSize(horizontal: false, vertical: true)
            }
        }
    }
}

/// Why the recommended model is the one, in a sentence (app.js, whyLine):
/// that none covers all of the person's languages, where none does; else
/// the rule's reason (editions.rs, Why), said of the languages of theirs it
/// covers, or of this iPhone where its speed here decided it. In a list
/// (inList), nothing where the card's line says it already ("The only
/// model for Kazakh"). "" where the core gave no reason.
func whyLine(_ r: Ranked, inList: Bool) -> String {
    let codes = r.dots.filter { $0.n != nil }.map(\.language)
    let has = languageList(codes)
    if !r.lacks.isEmpty { return L("setup_why_most") }
    // with several languages each reason holds among the models that cover
    // them all (editions.rs, recommend), and the sentence says so: "The most
    // accurate model for Russian and English" read as the most accurate in
    // each, where GigaAM has 4 units in English and nano 5 (app.js, whyLine)
    let many = codes.count > 1
    switch r.why {
    case "only":
        // the card's line names the languages only it takes, so the
        // sentence adds nothing where those are all of them; with Kazakh
        // and English it says it covers both (app.js, whyLine)
        return inList && codes.allSatisfy(r.only.contains)
            ? "" : L(many ? "setup_why_only_many" : "setup_why_only", has)
    case "runs_well":
        return many
            ? L("setup_why_runs_well_many_ios", has, deviceKind)
            : L("setup_why_runs_well_ios", deviceKind)
    case "fastest":
        return many
            ? L("setup_why_fastest_many_ios", has, deviceKind)
            : L("setup_why_fastest_ios", deviceKind)
    case "accurate": return L(many ? "setup_why_accurate_many" : "setup_why_accurate", has)
    case "faster": return many ? L("setup_why_faster_many", has) : L("setup_why_faster")
    case "smaller": return many ? L("setup_why_smaller_many", has) : L("setup_why_smaller")
    default: return ""
    }
}

/// A meter's and the bolts' unlit parts (app.css, --unlit): ink-muted half
/// into the ground, so that each says how many of how many, on a card's
/// surface as on the ground.
private let unlit = Pk.inkMuted.mix(with: Pk.ground, by: 0.5)

/// Accuracy as five units, n lit (app.css, .pk-meter): blocks wider than
/// tall, the ▰ of a level meter, 3 apart so that five lit read as five,
/// not a dashed line; as large as the words beside it are, with the
/// person's text size. Silent: its row says it in words
/// (models_accuracy_in).
struct Meter: View {
    let n: Int
    @ScaledMetric(relativeTo: .subheadline) private var w: CGFloat = 9
    @ScaledMetric(relativeTo: .subheadline) private var h: CGFloat = 6
    @ScaledMetric(relativeTo: .subheadline) private var gap: CGFloat = 3

    var body: some View {
        HStack(spacing: gap) {
            ForEach(1...5, id: \.self) { i in
                RoundedRectangle(cornerRadius: h / 4)
                    .fill(i <= n ? Pk.ink : unlit)
                    .frame(width: w, height: h)
            }
        }
        .accessibilityHidden(true)
    }
}

/// Speed on this device as three bolts, n lit (app.css, .pk-bolts), as
/// large as the words beside them, read as "Speed: fast" where said; the
/// help sheet's drawing is silent.
struct Bolts: View {
    let n: Int
    var said = true
    @ScaledMetric(relativeTo: .subheadline) private var side: CGFloat = 14

    var body: some View {
        HStack(spacing: 0) {
            ForEach(1...3, id: \.self) { i in
                Bolt().fill(i <= n ? Pk.ink : unlit).frame(width: side, height: side)
            }
        }
        .accessibilityElement()
        .accessibilityLabel(
            said ? L(n >= 3 ? "models_speed_3" : n == 2 ? "models_speed_2" : "models_speed_1") : ""
        )
        .accessibilityHidden(!said)
    }
}

/// The desktop's bolt (ui/app.js, BOLT) on its 24-unit grid.
private struct Bolt: Shape {
    func path(in r: CGRect) -> Path {
        let k = min(r.width, r.height) / 24
        let points: [(CGFloat, CGFloat)] = [
            (13, 2), (3, 14), (12, 14), (11, 22), (21, 10), (12, 10),
        ]
        var p = Path()
        p.addLines(points.map { CGPoint(x: r.minX + $0.0 * k, y: r.minY + $0.1 * k) })
        p.closeSubpath()
        return p
    }
}

/// How do I select a model?, a link under a list of models, which opens
/// RankHelp: its target's 8 over and under its words outside the list, as
/// Android's LinkButton.
struct RankHelpLink: View {
    let action: () -> Void

    var body: some View {
        LinkButton(text: L("models_how"), action: action)
            .padding(.horizontal, -4)
            .padding(.vertical, -Space.space2)
            .accessibilityAddTraits(.isButton)
    }
}

/// How do I select a model? (app.js, openRankHelp): how the list is
/// ranked, accuracy and speed each beside its drawing so that the sheet
/// shows which is which, then what the recommendation is; the drawing over
/// its words where beside them would leave the words less than their floor,
/// as at the larger text sizes.
struct RankHelp: View {
    @Environment(\.dismiss) private var dismiss
    @Environment(\.horizontalSizeClass) private var size
    @ScaledMetric(relativeTo: .subheadline) private var column: CGFloat = 57
    @ScaledMetric(relativeTo: .subheadline) private var floor: CGFloat = 160
    @State private var width: CGFloat = 0

    var body: some View {
        let text = PkStyle(face: PkType.body.face, size: 14, lineHeight: 1.4, tracking: 0)
        let beside = width == 0 || width - column - 12 >= floor
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    Text(L("models_how_ranked")).pk(text).foregroundStyle(Pk.ink)
                    ForEach(
                        [("models_how_accuracy", true), ("models_how_speed", false)], id: \.0
                    ) { key, meter in
                        let words = linked(markdown: L(key)).pk(text).foregroundStyle(Pk.ink)
                            .fixedSize(horizontal: false, vertical: true)
                        let mark = Group {
                            if meter { Meter(n: 4) } else { Bolts(n: 2, said: false) }
                        }
                        Group {
                            if beside {
                                // the drawing on the first line's middle, in a
                                // column as wide as the meter, 12 from the words
                                HStack(alignment: .firstTextBaseline, spacing: 12) {
                                    mark.frame(width: column, alignment: .leading)
                                        .alignmentGuide(.firstTextBaseline) {
                                            $0[VerticalAlignment.center] + 5
                                        }
                                    words.frame(maxWidth: .infinity, alignment: .leading)
                                }
                            } else {
                                VStack(alignment: .leading, spacing: Space.space1) {
                                    mark
                                    words
                                }
                            }
                        }
                        .padding(.top, Space.space2)
                    }
                    Text(L("models_how_recommended")).pk(text).foregroundStyle(Pk.ink)
                        .fixedSize(horizontal: false, vertical: true)
                        .padding(.top, 12)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .onGeometryChange(for: CGFloat.self) {
                    $0.size.width
                } action: {
                    width = $0
                }
                .padding(.horizontal, sheetEdge(size))
                .padding(.vertical, Space.space3)
            }
            .scrollBounceBehavior(.basedOnSize)
            .background(Pk.ground)
            .sheetBar(L("models_how")) { dismiss() }
        }
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
        .background(Pk.ground)
    }
}

/// What a model is, under its card once it is open, or under its row in
/// Manage models: every language it transcribes, when it came out, its
/// license and its page.
struct ModelDetails: View {
    let o: Offer
    @Environment(\.openURL) private var openURL
    /// the values' least width beside the labels (out-of-space rule 3's
    /// floor), and the room measured: the labels' widest, and the whole
    @ScaledMetric(relativeTo: .footnote) private var floor: CGFloat = 160
    @State private var labelWidth: CGFloat = 0
    @State private var width: CGFloat = 0

    var body: some View {
        let credit = Core.credits().first { $0.name == o.name }
        let rows: [(String, Value)] =
            [
                (
                    L("details_languages"),
                    .text(
                        listed(o.entry.languages.map(languageName).sorted()))
                )
            ]
            + (o.entry.released.isEmpty
                ? [] : [(L("details_released"), .text(released(o.entry.released)))])
            + (credit.map { c in
                [(L("details_license"), .text(c.license))]
                    + (URL(string: c.source).map { [(L("details_source"), .link($0, c.source))] }
                        ?? [])
            } ?? [])
        // the labels' column as wide as the widest label whole, the values
        // beside it while that leaves them their floor, else each label over
        // its value: at AX5 the column squeezed "Languages" to "Language/s"
        let beside = width == 0 || width - labelWidth - Space.space2 >= floor
        VStack(alignment: .leading, spacing: 0) {
            Rectangle().fill(Pk.sunk).frame(height: 1).padding(.bottom, Space.space2)
            if beside {
                // not a Grid: iOS 27's gave the values half the width, where the
                // languages wrapped early, and came out a row shorter than it
                // drew, the last row over the card's edge (the iPhone 16e)
                VStack(alignment: .leading, spacing: Space.space1) {
                    ForEach(rows, id: \.0) { k, v in
                        HStack(alignment: .firstTextBaseline, spacing: Space.space2) {
                            label(k).fixedSize()
                                .frame(
                                    width: labelWidth == 0 ? nil : labelWidth, alignment: .leading)
                            value(v).frame(maxWidth: .infinity, alignment: .leading)
                        }
                    }
                }
            } else {
                VStack(alignment: .leading, spacing: Space.space2) {
                    ForEach(rows, id: \.0) { k, v in
                        VStack(alignment: .leading, spacing: 0) {
                            label(k)
                            value(v)
                        }
                    }
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .onGeometryChange(for: CGFloat.self) {
            $0.size.width
        } action: {
            width = $0
        }
        .background {
            // each label at its whole width, unseen, for the column's
            VStack(alignment: .leading, spacing: 0) {
                ForEach(rows, id: \.0) { k, _ in label(k).fixedSize() }
            }
            .hidden()
            .onGeometryChange(for: CGFloat.self) {
                $0.size.width
            } action: {
                labelWidth = $0
            }
        }
    }

    enum Value {
        case text(String)
        case link(URL, String)
    }

    private func label(_ k: String) -> some View {
        Text(k).font(PkType.ui.font(13)).foregroundStyle(Pk.ink)
    }

    @ViewBuilder private func value(_ v: Value) -> some View {
        switch v {
        case .text(let t):
            Text(t).font(PkType.small.font(13)).foregroundStyle(Pk.inkMuted)
                .fixedSize(horizontal: false, vertical: true)
        case .link(let url, let source):
            Button {
                openURL(url)
            } label: {
                HStack(spacing: 4) {
                    Text(url.host() ?? source).underline()
                    PkIcon.external.frame(width: 12, height: 12)
                }
                .font(PkType.small.font(13))
                .foregroundStyle(Pk.ink)
            }
            .buttonStyle(.plain)
        }
    }

    /// "2026-12-07" as the person's calendar says a day, "December 7, 2026";
    /// a month alone as a month.
    private func released(_ s: String) -> String {
        let here = AppLanguage.shared.locale
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.dateFormat = "yyyy-MM-dd"
        if let d = f.date(from: s) {
            return d.formatted(Date.FormatStyle(date: .long, time: .omitted, locale: here))
        }
        f.dateFormat = "yyyy-MM"
        if let d = f.date(from: s) {
            return d.formatted(.dateTime.month(.wide).year().locale(here))
        }
        return s
    }
}

/// A radio button in ink, 16 across.
struct ChoiceRadio: View {
    let on: Bool

    var body: some View {
        ZStack {
            Circle().strokeBorder(on ? Pk.ink : Pk.inkMuted, lineWidth: 1.5)
            if on { Circle().fill(Pk.ink).frame(width: 8, height: 8) }
        }
        .frame(width: 16, height: 16)
    }
}

/// A group's label in a sheet or a list: 13/500, muted.
/// The person's languages and what changes them, as setup, Add a model and
/// Manage models begin, and Transcribe again's language and its menu: a
/// part of the screen of its own, 24 to whatever follows it, ink to ink
/// (space-4; its words have their own line's height, no more), here and
/// not in each screen, so that no screen's band drifts from the others'
/// (setup and Add a model had 8 under it, Manage models 24, in rc.3): 24.3
/// to setup's switch, 23.0 to Add a model's first card (its border 1
/// outside it), 24.7 to Manage models' group label, and from the chip 24.7
/// to Transcribe again's (rc4 shots, the iPhone 17e simulator).
struct LanguagesLine<Control: View>: View {
    let text: String
    /// a control as tall as a chip, its words on the control's middle
    var center = false
    /// what stands under it: 24, or 16 to a line that belongs with it,
    /// Transcribe again's Transcript under its language
    var below = Space.space4
    @ViewBuilder let control: Control

    var body: some View {
        HStack(alignment: center ? .center : .firstTextBaseline, spacing: 12) {
            Text(text).font(PkType.small.font).foregroundStyle(Pk.inkMuted)
                .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
            control
        }
        .padding(.bottom, below)
    }
}

extension LanguagesLine where Control == ChangeLink {
    init(text: String, change: @escaping () -> Void) {
        self.init(text: text) { ChangeLink(action: change) }
    }
}

/// Change, at the languages line's end: its target's 4 at the sides and 8
/// over and under its words outside the line, as Android's LinkButton
/// bleeds them, so the line is as tall as its words and its end on the
/// column's.
struct ChangeLink: View {
    let action: () -> Void

    var body: some View {
        LinkButton(text: L("setup_change"), action: action)
            .padding(.horizontal, -4)
            .padding(.vertical, -Space.space2)
    }
}

struct GroupLabel: View {
    let text: String

    var body: some View {
        Text(text).font(PkType.ui.font(13)).foregroundStyle(Pk.inkMuted)
            .fixedSize(horizontal: false, vertical: true)
            .accessibilityAddTraits(.isHeader)
    }
}

/// Its views in rows, as many as fit on each, 12 apart on a row and 4
/// between rows (the cards' line of dots; Who's Flow has one spacing).
struct RowFlow: SwiftUI.Layout {
    var spacing: CGFloat = 12
    var lines: CGFloat = 4

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let width = proposal.width ?? .infinity
        var x: CGFloat = 0
        var y: CGFloat = 0
        var row: CGFloat = 0
        var widest: CGFloat = 0
        for v in subviews {
            let s = v.sizeThatFits(ProposedViewSize(width: width, height: nil))
            if x > 0 && x + s.width > width {
                y += row + lines
                x = 0
                row = 0
            }
            x += s.width + spacing
            row = max(row, s.height)
            widest = max(widest, x - spacing)
        }
        return CGSize(width: proposal.width ?? widest, height: y + row)
    }

    func placeSubviews(
        in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()
    ) {
        var x: CGFloat = 0
        var y: CGFloat = 0
        var row: CGFloat = 0
        for v in subviews {
            let s = v.sizeThatFits(ProposedViewSize(width: bounds.width, height: nil))
            if x > 0 && x + s.width > bounds.width {
                y += row + lines
                x = 0
                row = 0
            }
            v.place(
                at: CGPoint(x: bounds.minX + x, y: bounds.minY + y),
                proposal: ProposedViewSize(s))
            x += s.width + spacing
            row = max(row, s.height)
        }
    }
}

/// A sheet's bar as iOS draws one (the 1.0 review's sheet frames): its
/// title inline, and the system's close button at its leading edge. The
/// rows inside are the same on every platform; the frame is each one's own.
struct SheetBar: ViewModifier {
    let title: String
    let close: () -> Void

    func body(content: Content) -> some View {
        content
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    if #available(iOS 26, *) {
                        Button(role: .close, action: close)
                    } else {
                        Button(action: close) {
                            Image(systemName: "xmark").font(.system(size: 14, weight: .semibold))
                        }
                        .accessibilityLabel(L("sheet_close"))
                    }
                }
            }
    }
}

extension View {
    func sheetBar(_ title: String, close: @escaping () -> Void) -> some View {
        modifier(SheetBar(title: title, close: close))
    }
}
