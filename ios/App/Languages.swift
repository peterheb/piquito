import Foundation

/// The person's languages (the desktop's myLangs, ui/app.js; Android's the
/// same), the first the one they speak most, kept in the defaults as
/// "languages": what the core recommends a model for and ranks the models
/// by (editions.rs, recommend and ranked).
extension Models {
    /// Every language a catalog model here or offered transcribes.
    var offered: Set<String> { Set(offers.flatMap(\.entry.languages)) }

    /// The person's languages, the catalog's alone: the ones they set, else
    /// the system's preferred languages it has, else English.
    var languages: [String] {
        let have = offered
        let set = (UserDefaults.standard.stringArray(forKey: "languages") ?? []).filter {
            have.contains($0)
        }
        if !set.isEmpty { return set }
        var out: [String] = []
        for id in Locale.preferredLanguages {
            if let c = Locale(identifier: id).language.languageCode?.identifier,
                have.contains(c), !out.contains(c)
            {
                out.append(c)
            }
        }
        return out.isEmpty ? ["en"] : out
    }

    func setLanguages(_ l: [String]) {
        guard !l.isEmpty else { return }
        UserDefaults.standard.set(l, forKey: "languages")
        refresh()  // the kept offer checked for them (keepOffer)
    }

    /// The catalog ranked for langs, the person's languages by default
    /// (Core.ranked): the recommended model first. A view that lists it is
    /// drawn again when the speed probe's answer lands (speeds).
    func ranked(_ langs: [String]? = nil) -> [Ranked] {
        _ = speeds
        return Core.ranked(langs ?? languages)
    }

    /// The model the core recommends for the person's languages.
    var recommended: Ranked? { ranked().first { $0.recommended } }
}

/// Gigabytes to one place, in the screen's numbers.
private func gigabytes(_ bytes: Int64) -> String {
    (Double(bytes) / 1e9).formatted(
        .number.precision(.fractionLength(1)).locale(AppLanguage.shared.locale))
}

/// A size as the cards give it: MB, or GB to one place from a gigabyte.
func sizeText(_ bytes: Int64) -> String {
    if bytes >= 1_000_000_000 {
        return L("setup_size_gb", gigabytes(bytes))
    }
    return L("setup_size", mb(bytes))
}

/// A size in the unit total's has, so that two read alike: "0.4 GB of
/// 3.3 GB", not "382 MB of 3.3 GB" (app.js, inUnitOf).
func sizeText(_ bytes: Int64, unitOf total: Int64) -> String {
    total >= 1_000_000_000
        ? L("setup_size_gb", sizeNumber(bytes, unitOf: total))
        : L("setup_size", sizeNumber(bytes, unitOf: total))
}

/// The same without its unit, for words that give the unit once, after
/// the total: "Updating · 82 of 118 MB", "0.4 of 1.8 GB" (Android's
/// numberInUnitOf).
func sizeNumber(_ bytes: Int64, unitOf total: Int64) -> String {
    total >= 1_000_000_000
        ? gigabytes(bytes)
        : megabytes(bytes)
}

/// Language names as a list in the screen's words: "English and Spanish".
func languageList(_ codes: [String]) -> String {
    listed(codes.map(languageName))
}

/// Names as a list with no "and" in it, for one a count follows: "English,
/// Chinese", with what the language puts between the first two of three
/// (app.js, listShort).
func listShort(_ names: [String]) -> String {
    let three = listed(["1", "2", "3"])
    guard let a = three.range(of: "1"),
        let b = three.range(of: "2", range: a.upperBound..<three.endIndex)
    else { return names.joined(separator: ", ") }
    return names.joined(separator: String(three[a.upperBound..<b.lowerBound]))
}

/// What goes between two sentences: a space, but in the languages written
/// without them.
var sentenceGap: String {
    ["ja", "zh", "th", "lo", "km", "my"].contains(String(AppLanguage.shared.tag.prefix(2)))
        ? "" : " "
}

/// Names as a list in the screen's words, models' as languageList's are:
/// by the app's language, which ListFormatter.localizedString knows only from
/// the start after it is chosen (AppLanguage).
func listed(_ names: [String]) -> String {
    let f = ListFormatter()
    f.locale = AppLanguage.shared.locale
    return f.string(from: names) ?? names.joined(separator: ", ")
}
