import SwiftUI

/// The person's languages to add or take away (Change on setup, in Manage
/// models and in Add a model): every language a model transcribes, the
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
                        Text(languageLabel(l)).foregroundStyle(Pk.ink)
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
