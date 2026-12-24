import Foundation

/// A file models.piquito.net serves for a model (model.rs, Part), and where
/// an offer names it, its address.
struct Part: Decodable, Hashable {
    let file: String
    let bytes: Int64
    let sha256: String
    var url: URL?
}

/// One way to run a model (editions.rs, Edition): the CPU's, its whole .pkf,
/// or the Neural Engine's, the slim .pkf and the Core ML encoder.
struct EditionInfo: Decodable {
    struct Runtime: Decodable { let kind: String }
    let id: String
    let runtime: Runtime
    let model: Part
    let encoder: Part?
}

/// What runs a model here (editions.rs, Runs): its edition, the model file
/// the engine loads, and for the Neural Engine's the encoder beside it.
struct Runs: Decodable, Equatable {
    let edition: String
    let model: String
    let encoder: String?
    var neuralEngine: Bool { encoder != nil }
}

/// What Manage models and the setup screen offer for a model (editions.rs,
/// Offer): Download where nothing of it runs, Faster where the CPU's
/// edition runs and the Neural Engine's is chosen, Update where a file of
/// the edition that runs is an older build than the catalog's. Its files,
/// with their addresses, and their bytes. What a download of them that
/// stopped kept is URLSession's resume data here, which Downloads counts.
struct Get: Decodable {
    enum Kind: String, Decodable { case download, faster, update }
    let kind: Kind
    let bytes: Int64
    let parts: [Part]
}

/// A model of one language for the recordings in it (editions.rs, Beside):
/// here, it takes them from the model in use.
struct Beside: Decodable, Equatable {
    let language: String
    let name: String
    let here: Bool
}

/// A model the catalog lists, as the core sees it in the models folder for
/// this device (editions.rs, View; docs/EDITIONS.md), which decides for
/// every platform: the edition chosen, what runs, why the Neural Engine
/// refused the edition that fits best, and the offer.
struct ModelView: Decodable, Identifiable {
    let name: String
    /// the desktop's key for its words: "english", "multilingual"
    let key: String
    /// what it transcribes, as ISO 639-1 codes
    let languages: [String]
    /// where its error rate in each language is, for a model of several; "" for none
    let accuracy: String
    /// who made it, as the catalog names its maker: "Cohere", "NVIDIA"
    let by: String
    /// when it came out, "2026-12-07" (or a month alone), "" where not known
    let released: String
    /// it writes clean as well as verbatim, Cohere's models (model.rs,
    /// writes_clean): the model menu's and Transcribe again's Transcript
    /// choice is offered for it
    let clean: Bool
    /// the app version it came in and the languages the start screen names
    /// it to (models.json's announce): "" and none for a model without
    /// (Models.announced)
    let announce_since: String?
    let announce: [String]?
    let editions: [EditionInfo]
    /// the edition chosen for this device: "coreml", or "cpu" where the
    /// Neural Engine refused it here
    let chosen: String
    /// what runs, nil for nothing here that does
    let runs: Runs?
    /// why the Neural Engine refused the edition that fits best, on this
    /// system and build, with this encoder; nil where it didn't
    let refused: String?
    let offer: Get?
    /// the models of one language that take that language's recordings from
    /// this one where it is in use, here or to download (editions.rs, beside)
    let beside: [Beside]
    /// the bytes its files take here, where it runs; where nothing does,
    /// the chosen edition's, which its Download fetches
    let bytes: Int64
    /// for a model the catalog no longer offers that is here (model.rs,
    /// RETIRED), the one that took its place: v3, the multilingual model until 0.9.9,
    /// and Parakeet Ultra; nil for the catalog's own
    let retired_by: String?

    var id: String { name }

    /// the CPU's edition's file, the whole .pkf
    var whole: Part {
        (editions.first { $0.runtime.kind == "cpu" } ?? editions[0]).model
    }

    /// the Neural Engine's encoder, the catalog's
    var encoder: Part? {
        editions.first { $0.runtime.kind == "coreml" }?.encoder
    }

    /// every file of its editions, each once
    var files: [Part] {
        var out: [Part] = []
        for p in editions.flatMap({ [$0.model, $0.encoder].compactMap { $0 } })
        where !out.contains(where: { $0.file == p.file }) {
            out.append(p)
        }
        return out
    }
}

/// A model in the list the screens show for the person's languages, in
/// the core's order (editions.rs, Ranked): whether it is the recommended
/// one and why ("only", "runs_well", "fastest", "accurate", "faster",
/// "smaller"; nil for the others); the language of its own it is
/// recommended for beside that one (recommend_set), nil for the others; its
/// accuracy units in each language, 0
/// to 5, nil for one it lacks, 0 for one it has no rate in; the person's
/// languages it alone is offered for, which show no meter; its speed on
/// this device in bolts, 1 to 3; and its download here.
struct Ranked: Decodable, Identifiable {
    struct Dots: Decodable {
        let language: String
        let n: Int?

        init(from d: Decoder) throws {
            var c = try d.unkeyedContainer()
            language = try c.decode(String.self)
            n = try c.decodeIfPresent(Int.self)
        }
    }

    let name: String
    let recommended: Bool
    let why: String?
    let beside: String?
    let dots: [Dots]
    let only: [String]
    let bolts: Int
    let bytes: Int64

    var id: String { name }

    /// whether it transcribes one of them: setup's list and Add a model's
    /// leave out one that doesn't (Haas for an English speaker), which
    /// would only be passed over
    var takes: Bool { dots.contains { $0.n != nil } }

    /// the person's languages it doesn't transcribe
    var lacks: [String] { dots.filter { $0.n == nil }.map(\.language) }
}

/// The catalog or retired model a file copied in is (Core.copyOf): its
/// name, its key for its words, and the name of its whole .pkf in the
/// models folder, where a copy of it goes.
struct Known: Decodable {
    let name: String
    let key: String
    let file: String
}

/// Where the app keeps its models, which the core keeps by its rule
/// (editions.rs): Application Support/models.
enum Store {
    /// kept out of backups, since a model can be downloaded again, as
    /// Android keeps them in no_backup
    static let models: URL = {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[
            0]
        var dir = base.appendingPathComponent("models", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        var v = URLResourceValues()
        v.isExcludedFromBackup = true
        try? dir.setResourceValues(v)
        return dir
    }()

    static func file(_ name: String) -> URL { models.appendingPathComponent(name) }

    /// Where the SHA-256 a file was checked against is kept, beside it, as
    /// the core keeps it (model.rs, marker_of): its name with .sha256 after it
    static func marker(_ url: URL) -> URL {
        url.deletingLastPathComponent().appendingPathComponent(url.lastPathComponent + ".sha256")
    }
}
