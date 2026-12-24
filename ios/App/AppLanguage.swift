import SwiftUI

/// The app in another of the languages it has words in, to look at a
/// translation without a change to the device's: Select language
/// (SelectLanguage), which Control-Option-Shift-L opens, on an iPad's keyboard
/// or a Simulator's Mac's, and, with no keyboard, an L drawn on About's garden
/// (Garden.drewL). Named nowhere, as it is for whoever works on the
/// translations; the desktop (app.js, openLanguages) and Android
/// (Languages.kt) have the same.
///
/// It is iOS's own language for the app, the one in Settings, Apps, Piquito,
/// Language: that setting is the app's AppleLanguages default, which this
/// writes. iOS reads it as an app starts, so until then the app's words are
/// looked up in the language here (bundle), and each screen that has any is
/// drawn again as it changes; what iOS itself draws, a menu's Copy or a file
/// picker, follows at the next start.
@Observable final class AppLanguage {
    static let shared = AppLanguage()

    /// Select language is up.
    var asking = false
    /// the one chosen, one of have, here or in Settings; nil for the device's
    private(set) var chosen: String?
    /// chosen in this run, which iOS's own choice of a translation, made as
    /// the app started, then no longer goes by
    private var changed = false

    static let pseudo = "en-XA"

    /// English, each translation, and in a debug build the pseudo-language
    /// (Pseudo).
    let have: [String] = {
        var l = ["en"] + Bundle.main.localizations.filter { $0 != "en" && $0 != "Base" }.sorted()
        #if DEBUG
            l.append(pseudo)
        #endif
        return l
    }()

    private init() {
        let app = Bundle.main.bundleIdentifier.flatMap {
            UserDefaults.standard.persistentDomain(forName: $0)
        }
        if let first = (app?["AppleLanguages"] as? [String])?.first {
            chosen = have.first { $0 == first } ?? match([first])
        }
        #if DEBUG
            if CommandLine.arguments.contains("-pseudo") { chosen = Self.pseudo }
        #endif
    }

    func choose(_ tag: String?) {
        if let tag {
            // the device's after it, for the rest of what goes by them: the
            // languages a new model is recommended for (Models.languages)
            let others = device.filter { $0 != tag }
            UserDefaults.standard.set([tag] + others, forKey: "AppleLanguages")
        } else {
            UserDefaults.standard.removeObject(forKey: "AppleLanguages")
        }
        changed = true
        chosen = tag
        trace("language: \(tag ?? "the device's, \(system)")")
    }

    /// The device's languages, its person's first choice first.
    private var device: [String] {
        CFPreferencesCopyValue(
            "AppleLanguages" as CFString, kCFPreferencesAnyApplication,
            kCFPreferencesCurrentUser, kCFPreferencesAnyHost) as? [String] ?? []
    }

    /// The translation iOS would choose for the device's languages, English
    /// where it has none of them.
    var system: String { match(device) ?? "en" }

    private func match(_ tags: [String]) -> String? {
        Bundle.preferredLocalizations(
            from: have.filter { $0 != Self.pseudo }, forPreferences: tags
        ).first
    }

    /// The app's language now.
    var tag: String {
        chosen ?? (changed ? system : Bundle.main.preferredLocalizations.first ?? "en")
    }

    /// Where the app's words are: its own choice's folder of the catalog, or
    /// iOS's choice.
    var bundle: Bundle {
        guard changed, let p = Bundle.main.path(forResource: tag, ofType: "lproj"),
            let b = Bundle(path: p)
        else { return .main }
        return b
    }

    /// What numbers, and a plural's form, go by: the device's region in the
    /// app's language, as Locale.current is from the next start.
    var locale: Locale {
        guard changed, tag != Self.pseudo else { return .current }
        var c = Locale.Components(locale: .current)
        c.languageComponents = Locale.Language.Components(identifier: tag)
        return Locale(components: c)
    }

    /// A language's own name for itself, on its own and so capitalized.
    static func own(_ tag: String) -> String {
        if tag == pseudo { return "Pseudo-language" }
        let l = Locale(identifier: tag)
        let n = l.localizedString(forIdentifier: tag) ?? tag
        return n.prefix(1).uppercased(with: l) + n.dropFirst()
    }
}

/// Select language. Its own few words are English in every language, so that
/// whoever is lost in one they can't read finds the way back.
struct SelectLanguage: View {
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        let a = AppLanguage.shared
        NavigationStack {
            List([nil] + a.have.map(Optional.some), id: \.self) { tag in
                Button {
                    dismiss()
                    a.choose(tag)
                } label: {
                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(verbatim: tag.map(AppLanguage.own) ?? "System")
                                .foregroundStyle(Pk.ink)
                            if tag == nil {
                                Text(verbatim: AppLanguage.own(a.system))
                                    .font(PkType.small.font).foregroundStyle(Pk.inkMuted)
                            }
                        }
                        Spacer()
                        if tag == a.chosen {
                            Image(systemName: "checkmark").foregroundStyle(Pk.ink)
                        }
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(tag == a.chosen ? .isSelected : [])
            }
            .listStyle(.plain)
            .navigationTitle(Text(verbatim: "Select language"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button {
                        dismiss()
                    } label: {
                        Text(verbatim: "Close")
                    }
                }
            }
        }
        .presentationDetents([.medium, .large])
    }
}
