import Foundation
import PiquitoCore

/// What Piquito's core says went wrong, in its own words (English), and
/// where it has one, its catalog key and what said so, for the app's own
/// words (Words.swift, words).
struct CoreError: LocalizedError {
    let errorDescription: String?
    var key: String?
    var detail = ""
    init(_ message: String, key: String? = nil, detail: String = "") {
        errorDescription = message
        self.key = key
        self.detail = detail
    }
}

/// The core's answer to one call (src-tauri/src/ios.rs): its JSON decoded as
/// T, or the core's error. The string is the core's to have been given and
/// the caller's to free, here.
private func take<T: Decodable>(_ s: UnsafeMutablePointer<CChar>?, as: T.Type) throws -> T {
    guard let s else { throw CoreError("Piquito's core gave no answer") }
    defer { pkapp_free_string(s) }
    let data = Data(bytes: s, count: strlen(s))
    if let failed = try? JSONDecoder().decode(Failed.self, from: data) {
        throw CoreError(failed.error, key: failed.key, detail: failed.detail ?? "")
    }
    return try JSONDecoder().decode(T.self, from: data)
}

private struct Failed: Decodable {
    let error: String
    let key: String?
    let detail: String?
}
private struct Nothing: Decodable {}

/// A word of a transcript, its times in seconds; glued where no space goes
/// between it and the word before, as in Japanese and Chinese, and left out
/// of the JSON elsewhere (transcribe.rs, Word).
struct Word: Codable, Hashable {
    let start: Double
    let end: Double
    let text: String
    let glued: Bool?
}

/// A sentence, or 20 s of one (transcribe.rs), with its words; with
/// speakers, whose it is, numbered from 1 by first word (Speakers), left
/// out of the JSON without them.
struct Segment: Codable, Hashable {
    let start: Double
    let end: Double
    let text: String
    let words: [Word]
    var speaker: Int? = nil

    /// The same sentence, said by speaker.
    func by(_ speaker: Int?) -> Segment {
        Segment(start: start, end: end, text: text, words: words, speaker: speaker)
    }
}

/// A stretch of one speaker's speech, in seconds, for the speaker bar:
/// they overlap where two talk (transcribe.rs, Stretch).
struct Stretch: Codable, Hashable {
    let start: Double
    let end: Double
    let speaker: Int
}

/// A passage where the model likely failed (transcribe.rs, Mark): in
/// seconds of the recording, the speech in it the model wrote no word for,
/// and what showed it ("gap", "sparse", "loop"), for the transcript's "No
/// words for 1:12 of speech" and its Try another model.
struct Unheard: Codable, Hashable {
    let start: Double
    let end: Double
    let unheard: Double
    let kinds: [String]

    /// Its line's words, as the desktop's (app.js, passageHtml): a gap by the
    /// speech unheard, the others by the passage's length.
    var words: String {
        if kinds.contains("gap") { return L("mark_gap", clock(unheard)) }
        return L(kinds.contains("sparse") ? "mark_sparse" : "mark_loop", clock(end - start))
    }
}

/// What a transcription gives: the core's Transcript, which format() takes
/// back as it is. With speakers, the names given in place of Speaker n,
/// speaker n's at n - 1 ("" keeps Speaker n), each speaker's stretches for
/// the bar, and the diarizer that found them, each left out of the JSON
/// without them, as ios.rs's are, and hidden where its own switch hid them.
/// And the passages where the model likely failed, and the language of its
/// words, which Transcribe again starts on (ios.rs, Transcript); and what
/// made it, for its JSON (format.rs, Made), kept as the core wrote it.
struct Transcript: Codable {
    let duration: Double
    /// false where stop() ended it before the end
    let complete: Bool
    let model: String
    var segments: [Segment]
    var names: [String] = []
    var stretches: [Stretch] = []
    var diarizer = ""
    /// its speakers hidden by the Speakers switch on it (recent.rs, hidden)
    var hidden = false
    var marks: [Unheard] = []
    var language = ""
    var made: JSONValue? = nil
}

extension Transcript {
    private enum Keys: String, CodingKey {
        case duration, complete, model, segments, names, stretches, diarizer, hidden, marks,
            language, made
    }

    init(from d: Decoder) throws {
        let c = try d.container(keyedBy: Keys.self)
        duration = try c.decode(Double.self, forKey: .duration)
        complete = try c.decode(Bool.self, forKey: .complete)
        model = try c.decode(String.self, forKey: .model)
        segments = try c.decode([Segment].self, forKey: .segments)
        names = try c.decodeIfPresent([String].self, forKey: .names) ?? []
        stretches = try c.decodeIfPresent([Stretch].self, forKey: .stretches) ?? []
        diarizer = try c.decodeIfPresent(String.self, forKey: .diarizer) ?? ""
        hidden = try c.decodeIfPresent(Bool.self, forKey: .hidden) ?? false
        marks = try c.decodeIfPresent([Unheard].self, forKey: .marks) ?? []
        language = try c.decodeIfPresent(String.self, forKey: .language) ?? ""
        made = try c.decodeIfPresent(JSONValue.self, forKey: .made)
    }

    func encode(to e: Encoder) throws {
        var c = e.container(keyedBy: Keys.self)
        try c.encode(duration, forKey: .duration)
        try c.encode(complete, forKey: .complete)
        try c.encode(model, forKey: .model)
        try c.encode(segments, forKey: .segments)
        if !names.isEmpty { try c.encode(names, forKey: .names) }
        if !stretches.isEmpty { try c.encode(stretches, forKey: .stretches) }
        if !diarizer.isEmpty { try c.encode(diarizer, forKey: .diarizer) }
        if hidden { try c.encode(hidden, forKey: .hidden) }
        if !marks.isEmpty { try c.encode(marks, forKey: .marks) }
        if !language.isEmpty { try c.encode(language, forKey: .language) }
        if let made { try c.encode(made, forKey: .made) }
    }
}

/// JSON the core writes and reads back, which Swift keeps as it came and
/// does not look into (Transcript's made).
enum JSONValue: Codable, Equatable {
    case null
    case bool(Bool)
    case number(Double)
    case string(String)
    case array([JSONValue])
    case object([String: JSONValue])

    init(from d: Decoder) throws {
        let c = try d.singleValueContainer()
        if c.decodeNil() {
            self = .null
        } else if let b = try? c.decode(Bool.self) {
            self = .bool(b)
        } else if let n = try? c.decode(Double.self) {
            self = .number(n)
        } else if let s = try? c.decode(String.self) {
            self = .string(s)
        } else if let a = try? c.decode([JSONValue].self) {
            self = .array(a)
        } else {
            self = .object(try c.decode([String: JSONValue].self))
        }
    }

    func encode(to e: Encoder) throws {
        var c = e.singleValueContainer()
        switch self {
        case .null: try c.encodeNil()
        case .bool(let b): try c.encode(b)
        case .number(let n): try c.encode(n)
        case .string(let s): try c.encode(s)
        case .array(let a): try c.encode(a)
        case .object(let o): try c.encode(o)
        }
    }

    /// An object's value at key; nil for anything else.
    subscript(key: String) -> JSONValue? {
        if case .object(let o) = self { return o[key] }
        return nil
    }

    var string: String? {
        if case .string(let s) = self { return s }
        return nil
    }
}

extension Transcript {
    /// Whether it was written clean, as its model was asked (format.rs,
    /// Asked's style, "clean"; null for the model's own, verbatim): a
    /// passage heard again is too, so that one transcript is one style
    /// (recent.rs, Transcript::clean).
    var clean: Bool { made?["asked"]?["style"]?.string == "clean" }
}

enum Core {
    /// The engine's code for this processor, for About's version line.
    static var backend: String {
        guard let s = pkapp_backend() else { return "" }
        defer { pkapp_free_string(s) }
        return String(cString: s)
    }

    /// The models models.piquito.net serves, each as the core sees it in the
    /// models folder for this device (editions.rs, view): any thread.
    static func catalog() throws -> [ModelView] {
        try take(pkapp_catalog(Store.models.path, Editions.device), as: [ModelView].self)
    }

    /// The catalog for the person's languages, the first the one they speak
    /// most, in the order setup, Add a model and Transcribe again list it,
    /// the recommended model first (editions.rs, ranked): any thread.
    static func ranked(_ languages: [String]) -> [Ranked] {
        let json = (try? JSONEncoder().encode(languages)).map {
            String(decoding: $0, as: UTF8.self)
        }
        return
            (try? take(
                pkapp_ranked(Store.models.path, Editions.device, json ?? "[]"), as: [Ranked].self))
            ?? []
    }

    /// The catalog or retired model a file of the person's own is, byte for
    /// byte, by its size and SHA-256 (model.rs, known_copy): nil for none.
    static func copyOf(bytes: Int64, sha: String) -> Known? {
        (try? take(pkapp_copy_of(UInt64(max(bytes, 0)), sha), as: Known?.self)) ?? nil
    }

    /// The credit of each model the app can use, from the catalog (build.rs,
    /// credits), for About's Models.
    static func credits() -> [ModelCredit] {
        (try? take(pkapp_credits(), as: [ModelCredit].self)) ?? []
    }

    /// Once a launch, off the main thread: files from before 0.9.6 given
    /// their records, swaps cut short finished (editions.rs, adopt), then
    /// the speed probe's answer, read back or measured (probe.rs, measure).
    static func adopt() { pkapp_adopt(Store.models.path) }

    /// How many answers the speed probe has given in this run (probe.rs,
    /// generation), 0 before the first: any thread.
    static func speeds() -> UInt64 { pkapp_speeds() }

    /// name's file that URLSession brought, at got: checked against the
    /// catalog's SHA-256 and put where it lands, with its record
    /// (model.rs, land): in place, or beside the file it replaces until
    /// settle. One that doesn't check is deleted, and the problem says why.
    static func land(_ name: String, file: String, got: URL) throws -> URL {
        struct Landed: Decodable { let path: String }
        do {
            let l = try take(pkapp_land(Store.models.path, name, file, got.path), as: Landed.self)
            return URL(fileURLWithPath: l.path)
        } catch let e as CoreError {
            guard let key = e.key else { throw e }
            throw DownloadProblem(key: key, detail: e.detail)
        }
    }

    /// Whether name has a download that checked and waits to be put in place.
    static func pending(_ name: String) -> Bool { pkapp_pending(Store.models.path, name) }

    /// name's downloads that checked put in place over what they replace, a
    /// Core ML encoder unpacked over the one before: only while no engine
    /// holds name's files.
    static func settle(_ name: String) throws {
        _ = try take(pkapp_settle(Store.models.path, name), as: Nothing.self)
    }

    /// What replaces nothing put in place: a Core ML encoder unpacked where
    /// none is, right after its download, whatever is loaded.
    static func settleNew(_ name: String) throws {
        _ = try take(pkapp_settle_new(Store.models.path, name), as: Nothing.self)
    }

    /// The Neural Engine refused name's edition for why: its encoder deleted,
    /// and the refusal kept for this system and build where the encoder was
    /// the catalog's. Whether it was, so that the refusal holds.
    static func refuse(_ name: String, edition: String, why: String) throws -> Bool {
        struct Refused: Decodable { let refused: Bool }
        return try take(
            pkapp_refuse(Store.models.path, name, edition, Editions.device, why),
            as: Refused.self
        ).refused
    }

    /// A transcription finished on name's edition with the model file at
    /// model: whether the whole .pkf went, the Neural Engine's edition
    /// having run from its own slim file (editions.rs, ran).
    static func ran(_ name: String, edition: String, model: URL) -> Bool {
        pkapp_ran(Store.models.path, name, edition, model.path)
    }

    /// Every file of name's editions, their records and replacements
    /// waiting, and its refusals.
    static func delete(_ name: String) { pkapp_delete(Store.models.path, name) }

    /// transcript as a file of the kind ext names: txt, md, srt, vtt, json;
    /// with speakers, each turn's name, where the switch shows them, and
    /// "Speaker 1" for one without a name in the app's language (the JSON's
    /// stay English: format.rs, name_of).
    static func format(
        _ transcript: Transcript, ext: String, name: String, times: Bool, speakers: Bool
    ) throws -> String {
        struct Text: Decodable { let text: String }
        let json = String(decoding: try JSONEncoder().encode(transcript), as: UTF8.self)
        let last = transcript.segments.compactMap(\.speaker).max() ?? 0
        let called = String(
            decoding: try JSONEncoder().encode((0...last).map { Speakers.nameOf([], $0) }),
            as: UTF8.self)
        return try take(pkapp_format(json, ext, name, times, speakers, called), as: Text.self).text
    }

    /// The speaker model this build offers, as the models folder has it;
    /// nil where it offers none (ios.rs, pkapp_diarizer).
    static func diarizer() throws -> Speakers.Offer? {
        struct Answer: Decodable { let offer: Speakers.Offer? }
        return try take(pkapp_diarizer(Store.models.path), as: Answer.self).offer
    }

    /// One of the speaker models' files, file, that URLSession brought, at
    /// got, checked and put in place, as land puts a model's.
    static func landDiarizer(file: String, got: URL) throws -> URL {
        struct Landed: Decodable { let path: String }
        do {
            let l = try take(
                pkapp_land_diarizer(Store.models.path, file, got.path), as: Landed.self)
            return URL(fileURLWithPath: l.path)
        } catch let e as CoreError {
            guard let key = e.key else { throw e }
            throw DownloadProblem(key: key, detail: e.detail)
        }
    }

    /// The speaker model's files deleted, or with part what a download of
    /// it kept. Nothing may have it loaded (Speakers.with).
    static func deleteDiarizer(part: Bool) throws {
        _ = try take(pkapp_delete_diarizer(Store.models.path, part), as: Nothing.self)
    }

    /// A kept transcript's speakers as transcript has them now, changed on
    /// the screen (recent.rs, replace), and the transcripts whose names a
    /// speaker named by hand changed (voices.rs, renamed_by_hand). Off the
    /// main thread.
    static func keepSpeakers(_ id: String, _ transcript: Transcript) throws -> [Voices.Renamed] {
        let json = String(decoding: try JSONEncoder().encode(transcript), as: UTF8.self)
        return try take(pkapp_keep_speakers(Recents.data.path, id, json), as: Changed.self).changed
    }

    private struct Changed: Decodable { let changed: [Voices.Renamed] }
    private struct Wav: Decodable { let path: String }

    /// Transcript id's speakers heard, after it is kept: the clips cut from
    /// its recording embedded and kept, and each speaker recognized
    /// (ios.rs, pkapp_hear). Its names then and the speakers whose names
    /// were recognized, or nil where no one was named. Seconds; off the main
    /// thread.
    static func hear(_ id: String) throws -> Voices.Renamed? {
        struct Heard: Decodable {
            let names: [String]?
            let proposed: [Int]?
        }
        let h = try take(pkapp_hear(Recents.data.path, Store.models.path, id), as: Heard.self)
        guard let names = h.names else { return nil }
        return Voices.Renamed(recent: id, names: names, proposed: h.proposed ?? [])
    }

    /// Saved speakers: whether the build recognizes them at all, whether
    /// recognizing is on, and the people (voices.rs, list).
    static func voices() throws -> Voices.Listed {
        try take(pkapp_voices(Recents.data.path), as: Voices.Listed.self)
    }

    static func voicesOn(_ on: Bool) throws -> [Voices.Renamed] {
        try take(pkapp_voices_on(Recents.data.path, on), as: Changed.self).changed
    }

    /// A saved person renamed; to another's name, the two made one.
    static func voiceRename(_ person: String, _ name: String) throws -> [Voices.Renamed] {
        try take(pkapp_voice_rename(Recents.data.path, person, name), as: Changed.self).changed
    }

    static func voiceForget(_ person: String) throws -> [Voices.Renamed] {
        try take(pkapp_voice_forget(Recents.data.path, person), as: Changed.self).changed
    }

    /// One voice of a person's several let go.
    static func voiceRemove(_ person: String, _ voice: String) throws {
        _ = try take(pkapp_voice_remove(Recents.data.path, person, voice), as: Nothing.self)
    }

    /// Every saved voice let go, the people and each transcript's clips.
    static func voicesDeleteAll() throws {
        _ = try take(pkapp_voices_delete_all(Recents.data.path), as: Nothing.self)
    }

    /// A saved voice's clip, to play.
    static func voiceWav(_ voice: String) throws -> URL {
        URL(fileURLWithPath: try take(pkapp_voice_wav(Recents.data.path, voice), as: Wav.self).path)
    }

    /// Transcript id's speakers with a clip to play, and those whose names
    /// were recognized.
    static func heard(_ id: String) -> (speakers: [Int], proposed: [Int]) {
        struct Heard: Decodable {
            let speakers: [Int]
            let proposed: [Int]
        }
        let h = try? take(pkapp_heard(Recents.data.path, id), as: Heard.self)
        return (h?.speakers ?? [], h?.proposed ?? [])
    }

    /// Whether hear will first make the saved voices again for this build's
    /// embedder, once (voices.rs, updating).
    static func voicesUpdating() -> Bool {
        struct Updating: Decodable { let updating: Bool }
        return (try? take(pkapp_voices_updating(Recents.data.path), as: Updating.self).updating)
            ?? false
    }

    /// Speaker n of transcript id as they were heard in it, to play.
    static func heardWav(_ id: String, _ n: Int) throws -> URL {
        URL(
            fileURLWithPath: try take(
                pkapp_heard_wav(Recents.data.path, id, UInt32(n)), as: Wav.self
            ).path)
    }

    /// Transcript id's earlier version n shown in its place, what it showed
    /// kept where n was (recent.rs, use_version). Off the main thread.
    static func useVersion(_ id: String, _ n: Int) throws -> RecentTranscript {
        try take(pkapp_use_version(Recents.data.path, id, UInt32(n)), as: RecentTranscript.self)
    }

    /// What a model file the core refused for why means, as the strings'
    /// key ("model_file.not_model").
    static func trouble(_ why: String) -> String {
        struct Key: Decodable { let key: String }
        return (try? take(pkapp_trouble(why), as: Key.self).key) ?? "model_file.cant_open"
    }
}

/// A model loaded, and its transcriber: one transcription at a time, on
/// the thread that calls transcribe.
final class Engine: @unchecked Sendable {
    let name: String
    /// false for a slim model file, whose encoder is only a Core ML one
    let hasEncoder: Bool
    let threads: Int
    private let handle: UInt64

    init(file: URL) throws {
        struct Loaded: Decodable {
            let handle: UInt64
            let name: String
            let encoder: Bool
            let threads: Int
        }
        let l = try file.withUnsafeFileSystemRepresentation {
            try take(pkapp_load($0), as: Loaded.self)
        }
        handle = l.handle
        name = l.name
        hasEncoder = l.encoder
        threads = l.threads
    }

    deinit { pkapp_free(handle) }

    /// The encoder on the Neural Engine: the compiled Core ML model at
    /// encoder (NAME.mlmodelc), loaded and run once, which is where a device
    /// whose Neural Engine can't run it throws, with Core ML's reason; nil
    /// for the model's own encoder again. Whether that run took over twice
    /// the least it has on this device: Core ML put the encoder on the CPU,
    /// as an M1 iPad's did on 2026-12-15 until it restarted, saying nothing
    /// (transcribe::ane_slow).
    @discardableResult
    func useNeuralEngine(_ encoder: URL?) throws -> Bool {
        struct Pace: Decodable { let slow: Bool }
        if let encoder {
            return try encoder.withUnsafeFileSystemRepresentation {
                try take(pkapp_use_ane(handle, $0, Editions.device), as: Pace.self)
            }.slow
        }
        return try take(pkapp_use_ane(handle, nil, Editions.device), as: Pace.self).slow
    }

    /// What a transcription hears from the core as it goes, on its thread.
    final class Progress: @unchecked Sendable {
        /// with each chunk while the recording is read, its length as the
        /// track gives it and its loudness so far, and at the end its own: a
        /// video's frame rate (or 0) and audio::PEAKS slices of loudness
        var audio: (Double, Double, [UInt8]) -> Void = { _, _, _ in }
        /// the frame rate and the loudness audio was given, kept
        private(set) var fps = 0.0
        private(set) var peaks: [UInt8] = []

        fileprivate func heard(_ seconds: Double, _ fps: Double, _ peaks: [UInt8]) {
            self.fps = fps
            self.peaks = peaks
            audio(seconds, fps, peaks)
        }
        /// after each chunk: the fraction done, and the segments just done
        var update: (Double, [Segment]) -> Void = { _, _ in }
    }

    /// The recording at file read and transcribed, as Piquito transcribes
    /// one on every platform; with diar, who said what too, heard in the
    /// same pass, and their clips kept for Core.hear once the transcript is
    /// on the recent list. language, unless "", is told to a model that takes
    /// one (Transcribe again); "" has each chunk heard in its own. clean asks
    /// a model that writes both ways for a clean transcript (engine.rs,
    /// style_for). others, the languages another model here transcribes
    /// (Models.besides), comma-separated: a recording that begins in one of
    /// them throws Other as soon as that is known, nothing of it said.
    func transcribe(
        _ file: URL, name: String, diar: Diarizer?, language: String = "", others: String = "",
        clean: Bool = false, progress: Progress
    ) throws -> Transcript {
        let ctx = Unmanaged.passRetained(progress)
        defer { ctx.release() }
        let answer = file.withUnsafeFileSystemRepresentation { path in
            pkapp_transcribe(
                handle, diar?.handle ?? 0, path, name, diar == nil ? "" : Recents.data.path,
                language, others, clean, ctx.toOpaque(),
                { ctx, seconds, fps, peaks, n in
                    let p = Unmanaged<Progress>.fromOpaque(ctx!).takeUnretainedValue()
                    p.heard(
                        seconds, fps,
                        peaks.map { Array(UnsafeBufferPointer(start: $0, count: n)) } ?? [])
                },
                { ctx, done, segments in
                    let p = Unmanaged<Progress>.fromOpaque(ctx!).takeUnretainedValue()
                    let segs = segments.flatMap {
                        try? JSONDecoder().decode(
                            [Segment].self, from: Data(bytes: $0, count: strlen($0)))
                    }
                    p.update(done, segs ?? [])
                })
        }
        switch try take(answer, as: Ran.self) {
        case .transcript(let t): return t
        case .other(let language): throw Other(language: language)
        }
    }

    /// A recording in a language another model here transcribes.
    struct Other: Error { let language: String }

    /// What pkapp_transcribe answers: the transcript, or {"other"}.
    private enum Ran: Decodable {
        case transcript(Transcript)
        case other(String)

        private enum Key: CodingKey { case other }

        init(from d: Decoder) throws {
            if let l = try d.container(keyedBy: Key.self).decodeIfPresent(
                String.self, forKey: .other)
            {
                self = .other(l)
            } else {
                self = .transcript(try Transcript(from: d))
            }
        }
    }

    /// Transcribe again for a passage (recent.rs, hear_again): transcript id
    /// of the recent list, its words from start to end heard again with
    /// this model, told language unless "" (a model of several left to hear
    /// it hears the passage's own), from the recording at file; kept with
    /// the transcript before as an earlier version, and given as the list
    /// opens it. A recording that can't be read throws its key, as
    /// transcribe does.
    func hearAgain(_ file: URL, id: String, start: Double, end: Double, language: String) throws
        -> RecentTranscript
    {
        let answer = file.withUnsafeFileSystemRepresentation { path in
            pkapp_hear_again(handle, path, Recents.data.path, id, start, end, language)
        }
        return try take(answer, as: RecentTranscript.self)
    }

    /// The transcription running ends before its next chunk.
    static func stop() { pkapp_stop() }
    /// the transcription running goes on without its speakers from its next chunk
    static func quiet() { pkapp_quiet() }
}

/// The speaker model loaded, and a diarizer for it, for one transcription
/// or one find at a time (Speakers.with): loading its 100 MB takes a moment
/// beside a transcription's seconds, and the phone keeps none of it between
/// them.
final class Diarizer: @unchecked Sendable {
    fileprivate let handle: UInt64

    init(file: URL) throws {
        struct Loaded: Decodable { let handle: UInt64 }
        handle = try file.withUnsafeFileSystemRepresentation {
            try take(pkapp_load_diarizer($0, Editions.device), as: Loaded.self)
        }.handle
    }

    deinit { pkapp_free_diarizer(handle) }

    /// What a find hears as it goes, on its thread: the fraction of the
    /// recording heard, the bar's stretches ended since the last and those
    /// going; and true where the bar started over (a voice held late,
    /// transcribe.rs, SoFar): the stretches ended are then all of them.
    final class Heard: @unchecked Sendable {
        var done: (Double, [Stretch], [Stretch], Bool) -> Void = { _, _, _, _ in }
    }

    /// Who said what in transcript, a finished one, from its recording at
    /// file, without transcribing it again (transcribe.rs, find): the
    /// transcript with its speakers, kept on the recent list as id, with
    /// the names they were given by hand if they were found before, and
    /// their clips kept for Core.hear. Seconds where a transcription takes a
    /// minute.
    func find(_ file: URL, name: String, id: String, transcript: Transcript, heard: Heard) throws
        -> Transcript
    {
        struct Bar: Decodable {
            let closed: [Stretch]
            let open: [Stretch]
            let again: Bool?
        }
        let json = String(decoding: try JSONEncoder().encode(transcript), as: UTF8.self)
        let ctx = Unmanaged.passRetained(heard)
        defer { ctx.release() }
        let answer = file.withUnsafeFileSystemRepresentation { path in
            pkapp_find_speakers(handle, path, name, json, Recents.data.path, id, ctx.toOpaque()) {
                ctx, done, bar in
                let h = Unmanaged<Heard>.fromOpaque(ctx!).takeUnretainedValue()
                let b = bar.flatMap {
                    try? JSONDecoder().decode(Bar.self, from: Data(bytes: $0, count: strlen($0)))
                }
                h.done(done, b?.closed ?? [], b?.open ?? [], b?.again ?? false)
            }
        }
        return try take(answer, as: Transcript.self)
    }
}

/// A model's credit (models.json): its name, what it does (transcribe,
/// diarize, vad), who it is by, its license's short name and page, its
/// source's page, what Piquito changed of it (int8) and the notice its
/// license asks to be kept, where it has them.
struct ModelCredit: Decodable, Identifiable {
    let name: String
    var task: String
    let by: String
    let license: String
    let license_url: String
    let source: String
    let changes: String?
    let notice: String?
    var id: String { name }
}
