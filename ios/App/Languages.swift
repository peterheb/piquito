import Foundation

/// The person's languages and the model for each (the desktop's myLangs,
/// usedFor and prefs.chosen, ui/app.js; Android's the same; the 1.0 mocks'
/// PhoneModels and PhoneFirstRun): the first language's model is the one
/// in use, which a new transcription runs; another's is what Transcribe
/// again starts on for a transcript in it. Kept in the defaults, "languages"
/// in order and "chosen" by language.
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
        refresh()
    }

    /// The models for a language, ranked as Transcribe again ranks them.
    func models(for lang: String) -> [Offer] { Again.models(lang, made: "") }

    /// What best_for starts the language on here, else the ranking's first.
    func best(for lang: String) -> Offer? {
        offers.first { $0.entry.best_in.contains(lang) } ?? models(for: lang).first
    }

    /// The model for a language: the first's is the one in use; another's
    /// the one chosen for it, else the one in use where it transcribes it
    /// (nothing more to download), else the measured pick.
    func used(for lang: String) -> String? {
        let covers = { (n: String?) in
            n.map { n in self.offers.contains { $0.name == n && $0.entry.languages.contains(lang) }
            }
                ?? false
        }
        if lang == languages.first, own == nil, covers(model) { return model }
        let chosen = (UserDefaults.standard.dictionary(forKey: "chosen") as? [String: String])?[
            lang]
        if covers(chosen) { return chosen }
        if own == nil, covers(model) { return model }
        return best(for: lang)?.name
    }

    /// What Transcribe again starts on for a transcript in lang, where the
    /// person chose a model for it.
    func chosen(for lang: String) -> String? {
        (UserDefaults.standard.dictionary(forKey: "chosen") as? [String: String])?[lang]
    }

    /// A model here made the language's: for the first, the model in use.
    func choose(_ name: String, for lang: String) {
        if lang == languages.first {
            use(name)
        } else {
            var c = (UserDefaults.standard.dictionary(forKey: "chosen") as? [String: String]) ?? [:]
            c[lang] = name
            UserDefaults.standard.set(c, forKey: "chosen")
            refresh()
        }
    }

    /// The other size of o's family that transcribes lang, half or twice
    /// its download and more (Parakeet v3 and Ultra are one size), for the
    /// line under it: larger and more accurate, or smaller and faster.
    func otherSize(_ o: Offer, _ lang: String) -> String? {
        guard
            let x = offers.first(where: {
                $0.name != o.name && !o.entry.family.isEmpty && $0.entry.family == o.entry.family
                    && $0.entry.languages.contains(lang)
                    && max($0.bytes, o.bytes) >= 2 * min($0.bytes, o.bytes)
            })
        else { return nil }
        return L(x.bytes > o.bytes ? "models_larger" : "models_smaller", label(x.key))
    }
}

/// A size as the cards give it: MB, or GB to one place from a gigabyte.
func sizeText(_ bytes: Int64) -> String {
    if bytes >= 1_000_000_000 {
        return L(
            "setup_size_gb",
            (Double(bytes) / 1e9).formatted(.number.precision(.fractionLength(1))))
    }
    return L("setup_size", mb(bytes))
}

/// Language names as a list in the screen's words: "English and Spanish".
func languageList(_ codes: [String]) -> String {
    ListFormatter.localizedString(byJoining: codes.map(languageName))
}

extension Models {
    /// The model chosen for a language in Manage models while it downloads,
    /// [name, language], made the language's once it lands (landed).
    var picking: (name: String, lang: String)? {
        guard let p = UserDefaults.standard.stringArray(forKey: "pick"), p.count == 2 else {
            return nil
        }
        return (p[0], p[1])
    }

    /// A model not here chosen for a language: its download, in its row.
    /// The first language's becomes the model in use when it lands, as any
    /// first download does (Downloads.run); another's is downloaded for
    /// itself alone and then made the language's.
    func pick(_ o: Offer, for lang: String) {
        UserDefaults.standard.set([o.name, lang], forKey: "pick")
        Downloads.shared.start(o, only: lang != languages.first)
    }

    /// A download ended (Downloads.run) or was cancelled: the language it
    /// was chosen for has it now, where it landed.
    func landed(_ name: String, ok: Bool) {
        guard let p = picking, p.name == name else { return }
        UserDefaults.standard.removeObject(forKey: "pick")
        if ok, offer(name)?.have == true, p.lang != languages.first { choose(name, for: p.lang) }
    }
}
