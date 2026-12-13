import SwiftUI

/// Manage models' choice, by language (the desktop's modelsHtml, ui/app.js;
/// the 1.0 mocks' PhoneModels; Android's the same): the person's languages
/// as chips, one shown at a time on a phone, and More languages for the
/// rest; under the chip, the models that transcribe it as choices, the
/// most accurate first as Transcribe again ranks them, the first two shown
/// (or down to the chosen one) and the rest behind one row. The choice is
/// the model for that language: for the first, the model in use; for
/// another, what Transcribe again starts on for a transcript in it
/// (Models.choose). A model not here is downloaded when chosen, in its
/// card, and is the language's once it lands (Models.pick). Under them the
/// family's other size.
struct ByLanguage: View {
    @State private var lang: String?
    @State private var more: Set<String> = []
    @State private var editing = false

    var body: some View {
        let m = Models.shared
        let langs = m.languages
        let shown = lang.flatMap { langs.contains($0) ? $0 : nil } ?? langs.first ?? "en"
        let all = m.models(for: shown)
        let on = m.used(for: shown)
        let at = all.firstIndex { $0.name == on } ?? 0
        let rows = more.contains(shown) ? all : Array(all.prefix(max(2, at + 1)))
        let left = all.count - rows.count
        VStack(alignment: .leading, spacing: 8) {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    ForEach(langs, id: \.self) { l in
                        chip(languageName(l), on: l == shown) { lang = l }
                    }
                    chip(L("models_more_langs"), on: false, plain: true) { editing = true }
                }
            }
            .scrollClipDisabled()
            VStack(spacing: 8) {
                ForEach(rows) { o in
                    ModelCard(o: o, lang: shown, on: o.name == on)
                }
            }
            .padding(.top, 4)
            .accessibilityElement(children: .contain)
            .accessibilityLabel(languageName(shown))
            if left > 0 {
                Button {
                    more.insert(shown)
                } label: {
                    HStack {
                        Text(L("models_more", left, languageName(shown)))
                        Spacer()
                        Image(systemName: "chevron.down").font(.system(size: 14, weight: .semibold))
                    }
                    .font(PkType.ui.font(15))
                    .foregroundStyle(Pk.ink)
                    .padding(.vertical, 12)
                    .padding(.horizontal, 4)
                    .frame(minHeight: 44)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
            if let o = all.first(where: { $0.name == on }), let note = m.otherSize(o, shown) {
                notes(note)
            }
        }
        .sheet(isPresented: $editing) { LanguagesSheet() }
    }

    private func notes(_ s: String) -> some View {
        Text(s)
            .pk(PkType.small)
            .foregroundStyle(Pk.inkMuted)
            .fixedSize(horizontal: false, vertical: true)
            .padding(.horizontal, 4)
    }

    /// A language as a chip: the one shown in ink, the others sunk; More
    /// languages bare.
    private func chip(_ text: String, on: Bool, plain: Bool = false, _ act: @escaping () -> Void)
        -> some View
    {
        Button(action: act) {
            Text(text)
                .font(PkType.ui.font(15))
                .foregroundStyle(on ? Pk.ground : Pk.ink)
                .padding(.horizontal, plain ? 12 : 16)
                .frame(minHeight: 36)
                .background(Capsule().fill(on ? Pk.ink : plain ? Color.clear : Pk.sunk))
                .frame(minHeight: 44)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// A model as a choice for a language: its radio, its name, its accuracy
/// there as dots and whether it is here or what it takes, with how many
/// languages it has; while it downloads for the language, how far, with
/// Cancel, and Try again where it stopped.
private struct ModelCard: View {
    let o: Offer
    let lang: String
    let on: Bool

    var body: some View {
        let m = Models.shared
        let d = Downloads.shared.state
        let mine = d?.name == o.name && m.picking?.name == o.name ? d : nil
        let busy = d != nil && mine == nil
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 12) {
                Circle()
                    .strokeBorder(on ? Pk.ink : Pk.inkMuted, lineWidth: on ? 6 : 2)
                    .frame(width: 22, height: 22)
                Text(label(o.key)).font(PkType.bodyStrong.font(17)).foregroundStyle(Pk.ink)
                Spacer(minLength: 0)
            }
            HStack(spacing: 10) {
                Dots(n: Again.dots(o.entry, lang))
                Text(sub(mine))
                    .font(PkType.small.font(14))
                    .foregroundStyle(Pk.inkMuted)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .padding(.leading, 34)
            if let mine {
                if mine.step != .failed {
                    GeometryReader { g in
                        ZStack(alignment: .leading) {
                            Capsule().fill(Pk.sunk)
                            Capsule().fill(Pk.ink)
                                .frame(width: g.size.width * fraction(mine))
                        }
                    }
                    .frame(height: 4)
                    .padding(.leading, 34)
                }
                HStack(spacing: 12) {
                    Spacer()
                    PkButton(text: L("download_cancel")) { Downloads.shared.cancel() }
                    if mine.step == .failed {
                        PkButton(text: L("download_try_again"), kind: .primary) {
                            Downloads.shared.retry()
                        }
                    }
                }
            }
        }
        .padding(.leading, 16)
        .padding(.trailing, 16)
        .padding(.vertical, 14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Pk.surface, in: RoundedRectangle(cornerRadius: Radius.radiusUi))
        .overlay {
            if on { RoundedRectangle(cornerRadius: Radius.radiusUi).stroke(Pk.ink, lineWidth: 2) }
        }
        .contentShape(Rectangle())
        .onTapGesture {
            guard !on, !busy, mine == nil else { return }
            if o.have { m.choose(o.name, for: lang) } else { m.pick(o, for: lang) }
        }
        .opacity(busy && !on ? 0.5 : 1)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(on ? [.isButton, .isSelected] : [.isButton])
    }

    private func fraction(_ d: DownloadState) -> CGFloat {
        d.total > 0 ? min(1, CGFloat(d.got) / CGFloat(d.total)) : 0
    }

    private func sub(_ d: DownloadState?) -> String {
        if let d {
            switch d.step {
            case .failed:
                return L("download_progress_paused", mb(d.got), mb(d.total))
            case .checking:
                return L("download_checking")
            default:
                if d.step == .downloading && !Downloads.shared.online {
                    return L("download_waiting")
                }
                return L("models_downloading", Int(100 * fraction(d)))
            }
        }
        return [o.have ? L("redo_installed") : sizeText(o.bytes - o.partial), languagesOf(o)]
            .joined(separator: dot)
    }
}

/// The person's languages to add or take away (Change on first run, More
/// languages in Manage models): every language a model transcribes, the
/// person's first and checked, in the order they were added, then the rest
/// by name; one at least.
struct LanguagesSheet: View {
    @Environment(\.dismiss) private var dismiss
    @Environment(\.horizontalSizeClass) private var size

    var body: some View {
        let m = Models.shared
        let mine = m.languages
        NavigationStack {
            // the person's first, in their order, then the rest by name
            List(mine + Again.languages.filter { !mine.contains($0) }, id: \.self) { l in
                let on = mine.contains(l)
                Button {
                    if on {
                        if mine.count > 1 { m.setLanguages(mine.filter { $0 != l }) }
                    } else {
                        m.setLanguages(mine + [l])
                    }
                } label: {
                    HStack {
                        Text(languageName(l)).foregroundStyle(Pk.ink)
                        Spacer()
                        if on { Image(systemName: "checkmark").foregroundStyle(Pk.ink) }
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .disabled(on && mine.count == 1)
                .accessibilityAddTraits(on ? .isSelected : [])
            }
            .listStyle(.plain)
            .navigationTitle(L("models_langs_title"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button(L("sheet_close")) { dismiss() }
                }
            }
        }
        .presentationDetents([.medium, .large])
    }
}
