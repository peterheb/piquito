import SwiftUI

/// A model as setup, Add a model and Transcribe again show it (the 1.0
/// review's card; Android's ModelChoice): its radio where it is one of
/// several, its name and its size (or that it is here), who made it and its
/// id, then one line of what it does for the person (its dots in each of
/// their languages, or the languages it covers, given by the caller), and
/// its details where they are open. The chosen one on the ground in an ink
/// ring, the others on surface; one that is here, in Add a model, on no
/// ground in a thin ring, its radio faint, not a choice.
struct ModelChoice<Line: View>: View {
    let o: Offer
    var on = false
    var radio = true
    var here = false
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
                    ChoiceRadio(on: on).opacity(here ? 0.35 : 1)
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
                .fill(here ? Color.clear : on ? Pk.ground : Pk.surface)
        }
        .overlay {
            if on && !here {
                RoundedRectangle(cornerRadius: Radius.radiusUi).strokeBorder(Pk.ink, lineWidth: 2)
            } else if here {
                RoundedRectangle(cornerRadius: Radius.radiusUi).strokeBorder(Pk.sunk, lineWidth: 1)
            }
        }
        .contentShape(Rectangle())
        .onTapGesture {
            if let tap { tap() } else if details { shown.toggle() }
        }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(
            here ? [] : on && radio ? [.isButton, .isSelected] : tap != nil ? [.isButton] : []
        )
        .accessibilityAction { if let tap { tap() } }
    }

    private var name: some View {
        Text(label(o.key)).font(PkType.figure.font(17)).tracking(-0.17).foregroundStyle(Pk.ink)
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

/// A model's dots in each of the person's languages, each named, and the
/// ones it lacks together, five empty dots before "Lacks Chinese"; the
/// Recommended tag at the end, and Slow on this iPhone where it is.
struct LanguageDots: View {
    let r: Ranked
    var tag = true

    var body: some View {
        RowFlow(spacing: 12, lines: 4) {
            ForEach(r.dots.filter { $0.n != nil }, id: \.language) { d in
                HStack(spacing: 5) {
                    if let n = d.n, n > 0 { Dots(n: n) }
                    Text(languageLabel(d.language))
                }
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(
                    (d.n ?? 0) > 0
                        ? L("models_accuracy_in", languageLabel(d.language), d.n ?? 0)
                        : languageLabel(d.language))
            }
            if !r.lacks.isEmpty {
                HStack(spacing: 5) {
                    Dots(n: 0, empty: true)
                    Text(L("models_lacks", languageList(r.lacks)))
                }
                .accessibilityElement(children: .combine)
            }
            if r.slow {
                Text(L("models_slow_ios", deviceKind))
            }
            if tag && r.recommended {
                Text(L("models_recommended"))
                    .font(PkType.ui.font(13))
                    .foregroundStyle(Pk.ink)
                    .padding(.horizontal, 9)
                    .padding(.vertical, 1)
                    .background(Pk.sunk, in: Capsule())
            }
        }
    }
}

/// Five dots of accuracy, filled n (editions.rs, dots); five empty for a
/// language a model lacks.
struct Dots: View {
    let n: Int
    var empty = false

    var body: some View {
        HStack(spacing: 3) {
            if n > 0 || empty {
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

/// What a model is, under its card once it is open, or under its row in
/// Manage models: every language it transcribes, when it came out, its
/// license and its page.
struct ModelDetails: View {
    let o: Offer
    @Environment(\.openURL) private var openURL

    var body: some View {
        let credit = Core.credits().first { $0.name == o.name }
        VStack(alignment: .leading, spacing: 0) {
            Rectangle().fill(Pk.sunk).frame(height: 1).padding(.bottom, Space.space2)
            Grid(
                alignment: .leadingFirstTextBaseline, horizontalSpacing: Space.space2,
                verticalSpacing: Space.space1
            ) {
                row(
                    L("details_languages"),
                    ListFormatter.localizedString(
                        byJoining: o.entry.languages.map(languageName).sorted()))
                if !o.entry.released.isEmpty {
                    row(L("details_released"), released(o.entry.released))
                }
                if let credit {
                    row(L("details_license"), credit.license)
                    if let url = URL(string: credit.source) {
                        GridRow {
                            Text(L("details_source")).font(PkType.ui.font(13)).foregroundStyle(
                                Pk.ink)
                            Button {
                                openURL(url)
                            } label: {
                                HStack(spacing: 4) {
                                    Text(url.host() ?? credit.source).underline()
                                    PkIcon.external.frame(width: 12, height: 12)
                                }
                                .font(PkType.small.font(13))
                                .foregroundStyle(Pk.ink)
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
            }
        }
    }

    private func row(_ k: String, _ v: String) -> some View {
        GridRow {
            Text(k).font(PkType.ui.font(13)).foregroundStyle(Pk.ink)
            Text(v).font(PkType.small.font(13)).foregroundStyle(Pk.inkMuted)
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    /// "2026-12-07" as the person's calendar says a day, "December 7, 2026";
    /// a month alone as a month.
    private func released(_ s: String) -> String {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.dateFormat = "yyyy-MM-dd"
        if let d = f.date(from: s) { return d.formatted(date: .long, time: .omitted) }
        f.dateFormat = "yyyy-MM"
        if let d = f.date(from: s) { return d.formatted(.dateTime.month(.wide).year()) }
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
