import CryptoKit
import Foundation

/// A yes or no that threads share: a stop asked for, read by the work's thread.
final class Flag: @unchecked Sendable {
    private let lock = NSLock()
    private var on = false

    var isSet: Bool {
        lock.lock()
        defer { lock.unlock() }
        return on
    }

    func set(_ v: Bool) {
        lock.lock()
        on = v
        lock.unlock()
    }
}

/// A catalog model as it stands here (Android's Offer): the core's view of
/// it (ModelView), and the bytes a download of its offer that stopped kept,
/// URLSession's resume data and files that came but aren't checked yet.
/// A version as models.json and the bundle write it, "1.1.0", as numbers
/// that order as versions do; a pre-release, "1.1.0-rc.2", as its release
/// (model.rs, version). Nil for one that isn't.
func versionOf(_ v: String) -> (Int, Int, Int)? {
    let n = (v.split(separator: "-").first ?? "").split(separator: ".").map { Int($0) }
    guard n.count == 3, let a = n[0], let b = n[1], let c = n[2] else { return nil }
    return (a, b, c)
}

struct Offer: Identifiable {
    let entry: ModelView
    let partial: Int64

    var id: String { entry.name }
    var name: String { entry.name }
    var key: String { entry.key }
    /// whether something of it runs here
    var have: Bool { entry.runs != nil }

    private func of(_ kind: Get.Kind) -> Get? { entry.offer.flatMap { $0.kind == kind ? $0 : nil } }

    /// the bytes a first download fetches: the chosen edition's
    var bytes: Int64 { of(.download)?.bytes ?? entry.bytes }

    /// the Neural Engine's edition for a model here on the CPU (Manage
    /// models, Faster): the bytes of its files not here yet, the slim one and
    /// the encoder, which take the whole file's place once the Neural Engine
    /// has run a transcription (Core.ran); 0 where none is offered
    var faster: Int64 { of(.faster)?.bytes ?? 0 }

    /// the catalog's build of a file of the edition that runs, an older one
    /// here: its bytes; 0 where none is offered
    var update: Int64 { of(.update)?.bytes ?? 0 }
}

/// A model file of the person's own on its way in: its name, the bytes
/// copied of its size (0 where it isn't known), then its check.
struct Copy {
    let name: String
    let got: Int64
    let total: Int64
    var checking = false
}

/// The models (the desktop's model.rs; Android's Models.kt): the
/// catalog's, downloaded into Application Support/models in the edition the
/// core chooses for this device (Editions); a model file of the person's
/// own, copied into Application Support/own; and which one is in use, a
/// catalog model by name, or the own file instead, in the app's defaults.
/// The state is the screen's, changed on the main thread.
@MainActor @Observable
final class Models {
    static let shared = Models()

    private(set) var offers: [Offer] = []
    /// the catalog model in use, by name
    private(set) var model: String?
    /// that model is for every recording, chosen by itself where Automatic
    /// was offered in its place (the desktop's Settings::alone); false is
    /// Automatic, a recording that begins in a language another model here
    /// takes from it being that one's (takers): the defaults' alone
    private(set) var alone = false
    /// the person's own model file, in use instead when there is one
    private(set) var own: URL?
    /// whether there is a model to transcribe with (usable)
    private(set) var ready = false
    /// the speed probe's answers as of the last look (Core.speeds): a list
    /// ranked under an older count is ranked again (ranked reads it)
    private(set) var speeds: UInt64 = 0
    /// a file of the person's own on its way in
    var copying: Copy?
    /// a word for the screen's toast once a model is in use: "English model ready"
    var news: String?
    /// the same for what went wrong, with the toast's alert rather than its
    /// check: the Neural Engine refused the model, or Core ML runs it on the
    /// CPU (Transcriber.model)
    var warning: String?
    /// the model that took a retired one's place in the catalog, by name,
    /// while the retired one is in use and it is not here (retire): offered,
    /// on the start screen's line and in Manage models (its row), and
    /// its download, once asked for, Manage models', not the setup screen's
    /// (AppState.setup)
    private(set) var successor: String?
    /// the retired model in use, which transcribes until its successor is
    /// here: Manage models' row
    private(set) var retiredInUse: Offer?
    /// the retired models here, which transcribe until their successor is
    /// (usable)
    private var retired: [Offer] = []
    /// the defaults' model, which may be a retired one
    private var named: String?
    /// the offers said Not now to, by their keys (notices, notNow): the
    /// defaults' offers_seen
    private var seen: Set<String> = []
    /// A new model's offer (moreAccurate) by its key, kept from the run
    /// after an upgrade that first made it (announced) until Not now, the
    /// model's download or a refresh where it would not be made now
    /// (keepOffer): the defaults' pending_offer, as the
    /// desktop's prefs.pending_offer and Android's
    private var kept: String?
    /// the kept offer's model (accurate:NAME:LANGUAGES)
    private var keptName: String? {
        kept.flatMap { k in
            let parts = k.split(separator: ":", omittingEmptySubsequences: false)
            return parts.count == 3 && parts[0] == "accurate" ? String(parts[1]) : nil
        }
    }

    private let stopCopy = Flag()
    /// what refresh last told the log of the catalog
    private var told = ""

    private init() {
        ranBefore = Models.recordRun()
        refresh()
    }

    /// the app version that ran here before this run, read once and this
    /// one recorded in its place ("last_run"): nil on a first run, whose
    /// setup chooses its model; "0.0.0" where a model was chosen before
    /// 1.1.0, which recorded none. What a new model's announce goes by.
    private let ranBefore: String?

    nonisolated static let build =
        Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "0.0.0"

    private static func recordRun() -> String? {
        let d = UserDefaults.standard
        let before =
            d.string(forKey: "last_run")
            ?? (d.object(forKey: "model") != nil || d.object(forKey: "model_file") != nil
                ? "0.0.0" : nil)
        d.set(build, forKey: "last_run")
        return before
    }

    /// The languages a model is announced to on this run (models.json's
    /// announce, chosen by hand a release at a time): its own where it came
    /// in after the version that ran here before and no later than this
    /// build, else none, as the desktop's (model.rs, announced).
    func announced(_ o: ModelView) -> [String] {
        guard let since = versionOf(o.announce_since ?? ""),
            let before = ranBefore.flatMap(versionOf),
            let build = versionOf(Models.build), before < since, since <= build
        else { return [] }
        return o.announce ?? []
    }

    nonisolated static let ownDir: URL = {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[
            0]
        let dir = base.appendingPathComponent("own", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        var v = URLResourceValues()
        v.isExcludedFromBackup = true
        var d = dir
        try? d.setResourceValues(v)
        return dir
    }()

    func offer(_ name: String) -> Offer? { offers.first { $0.name == name } }

    /// A model's name as the screen gives it, the catalog's for one of its
    /// own or retired, else its file's without .pkf (app.js, nameOfModel):
    /// a file of the person's own by its name, whatever it holds.
    func labelOf(_ name: String) -> String {
        if let o = offer(name) ?? retired.first(where: { $0.name == name }) { return label(o) }
        let file = (name as NSString).lastPathComponent
        return (file as NSString).deletingPathExtension.isEmpty
            ? file : (file as NSString).deletingPathExtension
    }

    /// Once a launch, off the main thread: the core's records given to files
    /// from before 0.9.6 and swaps cut short finished (Core.adopt), 0.9.6's
    /// refusals forgotten (Editions.forgetOld); then the screen's state anew.
    func start() async {
        await Task.detached(priority: .userInitiated) {
            Editions.forgetOld()
            Core.adopt()
            // a first download cut short between its encoder's archive
            // coming and its unpacking: nothing of the model runs to settle
            // it at its load (Transcriber.model), so it is unpacked now
            for v in (try? Core.catalog()) ?? [] { try? Core.settleNew(v.name) }
        }.value
        refresh()
    }

    /// The speed probe's answers looked at again: where one has landed
    /// since (pkapp_adopt's, after the records; one read back for a list
    /// ranked before them), every view that lists models ranks them again.
    /// From refresh and when the app comes back (Root); never waits for the
    /// probe.
    func checkSpeeds() {
        let now = Core.speeds()
        if now != speeds { speeds = now }
    }

    /// The screen's state anew, from the core's view of the models folder
    /// and the defaults.
    func refresh() {
        checkSpeeds()
        let views = (try? Core.catalog()) ?? []
        let all = views.map { Offer(entry: $0, partial: Downloads.shared.kept($0)) }
        offers = all.filter { $0.entry.retired_by == nil }
        retired = all.filter { $0.entry.retired_by != nil }
        // the core's view in the log, each time it changes: what runs, what
        // is offered, a refusal
        let said = views.map {
            "\($0.name): chosen \($0.chosen), runs \($0.runs?.edition ?? "nothing"), offer "
                + "\($0.offer.map { "\($0.kind.rawValue) \($0.bytes)" } ?? "none")"
                + ($0.refused.map { ", refused: \($0)" } ?? "")
        }.joined(separator: "; ")
        if said != told { trace(said) }
        told = said
        let d = UserDefaults.standard
        named = d.string(forKey: "model")
        seen = Set(d.stringArray(forKey: "offers_seen") ?? [])
        kept = d.string(forKey: "pending_offer")
        successor = nil
        retiredInUse = nil
        if let old = retired.first(where: { $0.name == named }) { retire(old) }
        named = d.string(forKey: "model")
        // a retired model in use as its successor, whose place the screen names
        model = named.map { n in retired.first { $0.name == n }?.entry.retired_by ?? n }
        alone = d.bool(forKey: "alone")
        own = d.string(forKey: "model_file").map { URL(fileURLWithPath: $0) }
            .flatMap { FileManager.default.fileExists(atPath: $0.path) ? $0 : nil }
        ready = usable() != nil
        keepOffer()
    }

    /// The new model's offer kept until the person acts on it, as the other
    /// offers stay until Not now: from the run after an upgrade that first
    /// made it, by its key, rewritten as the languages change while it
    /// still fits (its words name them); let go once the model is here, a
    /// download of it begun or under way, and with Not now (notNow).
    /// Checked at every refresh, it is let go for good where it would not be
    /// made now (moreAccurate): the languages changed, by the person or,
    /// where they set none, by the system's (languages), or the
    /// recommendation or the model in use did, so it does not come back when
    /// they change back. Not where the catalog is not read or the ranking
    /// failed or came back empty (Core.ranked answers a failure with none),
    /// which says nothing of it. As the desktop's (app.js, keepOffer) and
    /// Android's (rankingKnown).
    private func keepOffer() {
        let d = UserDefaults.standard
        if let name = keptName, let o = offer(name),
            o.have || o.partial > 0 || Downloads.shared.state?.name == name || begun.contains(name)
        {
            kept = nil
            d.removeObject(forKey: "pending_offer")
            return
        }
        let ranking = ranked()
        if let n = notices(ranking: ranking).first(where: { $0.key.hasPrefix("accurate:") }) {
            if n.key != kept, !seen.contains(n.key) {
                kept = n.key
                d.set(n.key, forKey: "pending_offer")
            }
        } else if kept != nil, !offers.isEmpty, !ranking.isEmpty {
            kept = nil
            d.removeObject(forKey: "pending_offer")
        }
    }

    /// The models a download was begun of this run (downloadBegun): the new
    /// model's offer is not made again for one (moreAccurate), even where the
    /// download was cancelled before any of it was kept. A later launch, past
    /// the one it was announced on, has neither the announcement nor the
    /// record to make it from.
    private var begun: Set<String> = []

    /// A model's download begun (Downloads.start), from any screen that
    /// starts one: the offer kept for it let go at once, so a download
    /// cancelled before any of it is kept does not leave it to come back, and
    /// none made for it again this run (begun), as the desktop's (app.js,
    /// downloadModel) and Android's.
    func downloadBegun(_ name: String) {
        begun.insert(name)
        if keptName == name {
            kept = nil
            UserDefaults.standard.removeObject(forKey: "pending_offer")
        }
    }

    /// A retired model in use (old): it transcribes until its successor is
    /// here, which is offered and never downloaded unasked ("it began downloading the multilingual model immediately
    /// without asking -- rude!"; until then it came by itself on a network
    /// that isn't metered); then, while nothing transcribes, the successor
    /// is in use, the retired model's files go (Core.delete), and one line
    /// says so, as the desktop's and Android's do
    /// (model.rs, retire; Models.kt).
    private func retire(_ old: Offer) {
        guard let byName = old.entry.retired_by, let by = offer(byName) else { return }
        if !by.have {
            successor = by.name
            retiredInUse = old
            return
        }
        if Transcriber.shared.running { return }
        Transcriber.shared.letGo(old.name)
        UserDefaults.standard.set(by.name, forKey: "model")
        Core.delete(old.name)
        Downloads.shared.forget(old.name)
        trace("\(by.name) in \(old.name)'s place")
        news = L("models_replaced", label(by.key))
        retired.removeAll { $0.name == old.name }
    }

    /// What to transcribe with: the person's own file, else the catalog
    /// model in use, where it is here (model.rs, usable).
    enum Usable: Equatable {
        case own(URL)
        case catalog(String)
    }

    func usable() -> Usable? {
        if let own { return .own(own) }
        if let named, (offer(named) ?? retired.first { $0.name == named })?.have == true {
            return .catalog(named)
        }
        return nil
    }

    /// The models that take a language's recordings from the catalog model
    /// in use (editions.rs, beside: Haas, Japanese from nano), here or to
    /// download: a recording that begins in that language is transcribed by
    /// its own model once that is here. None beside a file of the person's
    /// own.
    var besides: [Beside] {
        own == nil ? model.flatMap { offer($0) }?.entry.beside ?? [] : []
    }

    /// Those of them here, a run's: none where the one in use is for every
    /// recording (alone). With any, the choice is Automatic.
    var takers: [Beside] { alone ? [] : besides.filter(\.here) }

    /// Automatic, the first choice in the model menu and in Manage models
    /// where models here divide the languages between them (app.js,
    /// automatic): the general one, that in use, else the catalog's first
    /// here, and those here that take a language's recordings from it; nil
    /// where none do. Each model is a choice of its own under it, for every
    /// recording.
    var automatic: (general: Offer, its: [Beside])? {
        for o in offers.filter({ $0.name == model }) + offers where o.have {
            let its = o.entry.beside.filter(\.here)
            if !its.isEmpty { return (o, its) }
        }
        return nil
    }

    /// Which model Automatic uses for which of the person's languages, a
    /// line under it in Manage models (app.js, automaticLine): "English:
    /// Cohere nano · Japanese: Haas". The general one's are the other
    /// languages where they are more than three, or none of theirs. Last,
    /// those none of its models has: "Lacks Russian".
    func automaticLine(_ a: (general: Offer, its: [Beside])) -> String {
        func line(_ codes: [String], _ label: String) -> String {
            let said = languageList(codes)
            return L(
                "models_auto_lang",
                said.prefix(1).uppercased(with: screenLocale) + said.dropFirst(),
                label)
        }
        let general = label(a.general.key)
        let own = a.its.map { line([$0.language], labelOf($0.name)) }
        let others = languages.filter { l in !a.its.contains { $0.language == l } }
        let rest = others.filter { a.general.entry.languages.contains($0) }
        let lacks = others.filter { !rest.contains($0) }
        let all =
            (1...3).contains(rest.count)
            ? [line(rest, general)] + own : own + [L("models_auto_rest", general)]
        return (all + (lacks.isEmpty ? [] : [L("models_lacks", languageList(lacks))]))
            .joined(separator: dot)
    }

    /// A model chosen in the model menu or in Manage models, or, with nil,
    /// Automatic, loaded ahead of its first recording and said in the toast
    /// (app.js, useModel): one chosen where Automatic is offered is for every
    /// recording.
    func choose(_ o: Offer?) {
        let auto = automatic
        if let o {
            use(o.name, alone: auto == nil ? nil : true)
        } else if let auto {
            use(auto.general.name, alone: false)
        }
        Transcriber.shared.prepare()
        AppState.shared.say(o.map { L("models_using", label($0.key)) } ?? L("models_auto_on"))
    }

    /// A model that takes a language's recordings from the one in use is
    /// here, downloaded for that: Automatic, where that one was for every
    /// recording.
    func together() {
        UserDefaults.standard.removeObject(forKey: "alone")
        refresh()
    }

    /// The catalog model of that name in use, which is here: with alone, for
    /// every recording, or with it false, as Automatic (Models.alone);
    /// without it, whichever of the two it was. The own file is let go and
    /// deleted, as the desktop's menu lets it go (choose_model): it was a
    /// copy, and it took as much room as a model.
    func use(_ name: String, alone: Bool? = nil) {
        if let alone { UserDefaults.standard.set(alone, forKey: "alone") }
        UserDefaults.standard.set(name, forKey: "model")
        UserDefaults.standard.removeObject(forKey: "model_file")
        for f
            in (try? FileManager.default.contentsOfDirectory(
                at: Models.ownDir, includingPropertiesForKeys: nil)) ?? []
        {
            try? FileManager.default.removeItem(at: f)
        }
        refresh()
    }

    /// The catalog model to use once the one in use goes: the one the
    /// person's own file stood in for where that is here, else any here.
    func next(model: String?, deleting: String?) -> Offer? {
        let here = offers.filter { $0.have && $0.name != deleting }
        return here.first { $0.name == model } ?? here.first
    }

    /// Manage models' delete of a catalog model, every edition's files with
    /// their records and replacements waiting, and its refusals (Core.delete),
    /// none while a transcription has it in its hands; its engine let go
    /// first, since the engine maps the file and a deleted file keeps its
    /// blocks while it is mapped (Android's Models.delete). What the toast
    /// says, if anything.
    func delete(_ o: Offer) -> String? {
        // a retired model in use is in use as its successor (refresh)
        let by = o.entry.retired_by
        let inUse = own == nil && (model == o.name || (by != nil && model == by))
        if Transcriber.shared.running && (inUse || Transcriber.shared.loadedName == o.name) {
            return L("manage_cant_delete")
        }
        if Downloads.shared.state?.name == o.name { Downloads.shared.cancel() }
        Transcriber.shared.letGo(o.name)
        Core.delete(o.name)
        Downloads.shared.forget(o.name)
        // the retired model gone, its successor is the setup screen's to download
        if let by { UserDefaults.standard.set(by, forKey: "model") }
        return taken(inUse ? next(model: model, deleting: o.name) : nil)
    }

    /// What this build has for this device that is not here, each never
    /// downloaded unasked and all told the same way (one
    /// policy where each had its own), as the desktop's (app.js, offers) and
    /// Android's (Models.notices): a retired model's successor, the Neural
    /// Engine's edition of a model that runs on the processor, the catalog's
    /// newer files for one, the model recommended for the person's languages
    /// where it is more accurate than the one in use (moreAccurate), and
    /// what an update of the app added to the speaker models where some of
    /// them are here. The build's catalog against the models folder: nothing
    /// is asked of the network to know. Each by its key, so that one said
    /// Not now to stays unsaid until it is another; add where Manage models
    /// offers it on Add a model. ranking: the core's for the person's
    /// languages, where the caller has it already (keepOffer).
    func notices(ranking: [Ranked]? = nil) -> [(key: String, text: String, add: Bool)] {
        var out: [(key: String, text: String, add: Bool)] = []
        if own == nil,
            let (r, first) = moreAccurate(ranking ?? ranked(), used: model),
            let o = offer(r.name)
        {
            let also = r.dots.filter { $0.language != first && $0.n != nil }.map(\.language)
            let text =
                also.isEmpty
                ? L("offers_accurate", label(o.key), languageName(first))
                : L(
                    "offers_accurate_also", label(o.key), languageName(first),
                    languageList(also))
            out.append(("accurate:\(r.name):\(languages.joined(separator: ","))", text, true))
        }
        for o in offers {
            let name = label(o.key)
            if o.name == successor, !o.have, o.partial == 0 {
                out.append(("better:\(o.name)", L("offers_better"), false))
            }
            if o.faster > 0 {
                out.append(
                    (
                        "faster:\(o.name):\(o.faster)", L("offers_faster_ios", deviceKind, name),
                        false
                    ))
            }
            if o.update > 0 {
                out.append(("update:\(o.name):\(o.update)", L("offers_update", name), false))
            }
        }
        if let s = Speakers.shared.offer, s.some, !s.have {
            out.append(("speakers:\(s.bytes)", L("offers_speakers"), false))
        }
        return out
    }

    /// A new model announced to the first of the person's languages on this
    /// run (announced) or kept since then (keepOffer), where it is the model
    /// the core recommends for their languages (ranked), not here, and has
    /// more accuracy units than the model in use in that one, the one they
    /// speak most: GigaAM for Russian where Ultra is in use (5 units to 4),
    /// as the desktop's (app.js, moreAccurate) and Android's; or a model of
    /// one of their languages alone, Haas for Japanese, wherever that is
    /// among them, where it takes that language's recordings from the one in
    /// use or it is their only language: in use in place of one that lacks
    /// it, it would leave the others to no model. With it the language it is
    /// for. A copy of a catalog model is that model here already (open);
    /// none in use (the setup screen's to choose) is offered nothing, and
    /// neither is a retired model, whose successor is offered as such (the
    /// ranking has no retired model to compare). A language the model in use
    /// does not take counts as no units there.
    func moreAccurate(_ ranked: [Ranked], used: String?) -> (Ranked, String)? {
        guard let used, let now = ranked.first(where: { $0.name == used }),
            let first = languages.first
        else { return nil }
        func fits(_ r: Ranked, _ language: String) -> Bool {
            guard let o = offer(r.name) else { return false }
            return r.name != used && r.name != successor && !begun.contains(r.name)
                && !o.have && o.partial == 0
                && (announced(o.entry).contains(language)
                    || (keptName == r.name && (o.entry.announce ?? []).contains(language)))
        }
        for r in ranked where r.takes {
            guard let only = offer(r.name)?.entry.languages, only.count == 1,
                languages.count == 1 || besides.contains(where: { $0.name == r.name }),
                fits(r, only[0])
            else { continue }
            return (r, only[0])
        }
        guard let rec = ranked.first(where: \.recommended), fits(rec, first) else { return nil }
        func units(_ r: Ranked) -> Int { r.dots.first { $0.language == first }?.n ?? 0 }
        return units(rec) > units(now) ? (rec, first) : nil
    }

    /// Manage models from the start screen's line: on Add a model, its
    /// choice the recommended model, where that is the one thing offered
    var noticeAdds: Bool {
        let all = notices()
        return all.count == 1 && all[0].add
    }

    /// The start screen's one line for them (OfferLine): what it is where
    /// there is one, how many where several; nil where each was said Not now
    /// to, and while a download goes.
    var notice: String? {
        let all = notices()
        if Downloads.shared.state != nil || all.allSatisfy({ seen.contains($0.key) }) { return nil }
        return all.count == 1 ? all[0].text : L("offers_several", count: all.count)
    }

    /// Not now: what is offered now is not said again; Manage models keeps
    /// offering it.
    func notNow() {
        seen.formUnion(notices().map(\.key))
        UserDefaults.standard.set(Array(seen).sorted(), forKey: "offers_seen")
        kept = nil
        UserDefaults.standard.removeObject(forKey: "pending_offer")
    }

    /// The person's own file deleted, the copy of it the app kept.
    func deleteOwn() -> String? {
        guard let own else { return nil }
        if Transcriber.shared.running { return L("manage_cant_delete") }
        Transcriber.shared.letGo(own.path)
        try? FileManager.default.removeItem(at: own)
        UserDefaults.standard.removeObject(forKey: "model_file")
        refresh()
        return taken(next(model: model, deleting: nil))
    }

    private func taken(_ then: Offer?) -> String? {
        // the model that was for every recording, if it was, is gone
        if let then { use(then.name, alone: false) } else { refresh() }
        return then.map { L("models_using", label($0.key)) }
    }

    /// The room left where the models are, as Settings counts it.
    func free() -> Int64 {
        let v = try? Store.models.resourceValues(forKeys: [
            .volumeAvailableCapacityForImportantUsageKey
        ])
        return v?.volumeAvailableCapacityForImportantUsage ?? 0
    }

    /// A model file the person chose, copied in and checked by the engine,
    /// off the main thread: then in use, and told says so (true), or says
    /// what is wrong with it (false), and it is gone again. A copy that is
    /// a catalog or retired model's .pkf, byte for byte, is that model's CPU
    /// edition.
    func open(_ url: URL, told: @escaping (String, Bool) -> Void) {
        let name =
            url.lastPathComponent.hasPrefix(".") || url.lastPathComponent.isEmpty
            ? "model.pkf" : url.lastPathComponent
        let size = (try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize).map(Int64.init) ?? 0
        stopCopy.set(false)
        copying = Copy(name: name, got: 0, total: size)
        let stop = stopCopy
        Task.detached(priority: .userInitiated) {
            let said = Models.copyIn(url, name: name, size: size, stop: stop)
            await MainActor.run {
                self.copying = nil
                self.refresh()
                if let said { told(said.0, said.1) }
            }
        }
    }

    func stopCopying() { stopCopy.set(true) }

    nonisolated private static func copyIn(
        _ url: URL, name: String, size: Int64, stop: Flag
    ) -> (String, Bool)? {
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        let part = Models.ownDir.appendingPathComponent(".copying")
        let fm = FileManager.default
        try? fm.removeItem(at: part)
        do {
            let free =
                (try? Models.ownDir.resourceValues(forKeys: [
                    .volumeAvailableCapacityForImportantUsageKey
                ]))?
                .volumeAvailableCapacityForImportantUsage ?? .max
            if size > 0 && size > free { return (L("download_disk_full"), false) }
            let sha = try copyHashing(url, to: part, name: name, size: size, stop: stop)
            guard let sha else {
                try? fm.removeItem(at: part)
                return nil
            }
            Task { @MainActor in
                Models.shared.copying = Copy(name: name, got: size, total: size, checking: true)
            }
            do {
                _ = try Engine(file: part)
            } catch {
                try? fm.removeItem(at: part)
                return (words(Core.trouble(error.localizedDescription)), false)
            }
            let bytes =
                (try? part.resourceValues(forKeys: [.fileSizeKey]).fileSize).map(Int64.init) ?? 0
            // a catalog or retired model's whole .pkf, byte for byte (v3's,
            // which the catalog retired for Ultra): that model's CPU edition,
            // where its download goes, with the record the core reads it by
            if let same = Core.copyOf(bytes: bytes, sha: sha) {
                let dst = Store.file(same.file)
                try? fm.removeItem(at: dst)
                try fm.moveItem(at: part, to: dst)
                try? (sha + "\n").write(to: Store.marker(dst), atomically: true, encoding: .utf8)
                Task { @MainActor in Models.shared.use(same.name) }
                return (L("models_using", label(same.key)), true)
            }
            for f
                in (try? fm.contentsOfDirectory(at: Models.ownDir, includingPropertiesForKeys: nil))
                ?? [] where f != part
            {
                try? fm.removeItem(at: f)
            }
            let file = Models.ownDir.appendingPathComponent(name)
            try fm.moveItem(at: part, to: file)
            UserDefaults.standard.set(file.path, forKey: "model_file")
            return (L("models_using_file", name), true)
        } catch {
            try? fm.removeItem(at: part)
            return (L("model_file_cant_open"), false)
        }
    }

    /// url's bytes into part, saying how far at most ten times a second:
    /// their SHA-256, or nil if the copy was stopped.
    nonisolated private static func copyHashing(
        _ url: URL, to part: URL, name: String, size: Int64,
        stop: Flag
    ) throws -> String? {
        FileManager.default.createFile(atPath: part.path, contents: nil)
        let input = try FileHandle(forReadingFrom: url)
        let output = try FileHandle(forWritingTo: part)
        defer {
            try? input.close()
            try? output.close()
        }
        var hash = SHA256()
        var got: Int64 = 0
        var shown = Date.distantPast
        while let chunk = try input.read(upToCount: 1 << 20), !chunk.isEmpty {
            if stop.isSet { return nil }
            try output.write(contentsOf: chunk)
            hash.update(data: chunk)
            got += Int64(chunk.count)
            if Date().timeIntervalSince(shown) >= 0.1 {
                shown = Date()
                let at = got
                Task { @MainActor in
                    if Models.shared.copying != nil {
                        Models.shared.copying = Copy(name: name, got: at, total: size)
                    }
                }
            }
        }
        try output.synchronize()
        return hash.finalize().map { String(format: "%02x", $0) }.joined()
    }
}
